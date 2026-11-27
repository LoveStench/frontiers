//! `hunger`: why worlds go hungry (Stage 6b diagnosis). Runs seeds like
//! `sweep` and records for every world, after the first year: how often its
//! people were dying of hunger, which of food and water was short then, how
//! much of each traders delivered against what it needed, how many traders
//! held a fresh sighting of its market, and how far the nearest maker of
//! each is. Writes `out/hunger_worlds.csv` and prints a summary.

use std::fmt::Write as _;
use std::sync::Arc;

use sim_core::economy::world::daily;
use sim_core::time::{DAYS_PER_YEAR, HOURS_PER_DAY};
use sim_core::{GenConfig, Sim};
use sim_data::Content;

use crate::args::HistoryArgs;

/// The goods the people themselves need.
const STAPLES: [&str; 2] = ["food", "water"];
/// A sighting this many days old or newer counts as fresh.
const FRESH_DAYS: u32 = 30;
/// A world hungry this often (per mille of days) is chronic.
/// Worlds within this many hours count as the neighbourhood's supply.
const NEAR_HOURS: u32 = 24;
const CHRONIC_PERMILLE: u64 = 100;

/// One world of one seed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldRow {
    pub seed: u64,
    pub world: usize,
    pub system: u16,
    pub kind: String,
    pub people_start: u64,
    pub people_end: u64,
    pub days: u64,
    pub hungry_days: u64,
    /// Per staple: hungry days on which it was short.
    pub short_days: [u64; 2],
    /// Per staple: units traders sold here.
    pub delivered: [u64; 2],
    /// Per staple: units the world needed over the counted days.
    pub needed: [u64; 2],
    /// Per staple: the world makes it itself.
    pub makes: [bool; 2],
    /// Per staple: another world in the same system makes it.
    pub in_system: [bool; 2],
    /// Per staple: hours to the nearest other system with a maker.
    pub nearest_hours: [u32; 2],
    /// Sum over counted days of traders holding a fresh sighting.
    pub knowers: u64,
    /// Per staple, at the end: what worlds within `NEAR_HOURS` make as %
    /// of what they need (100 when they need none).
    pub near_supply_pct: [u64; 2],
}

impl WorldRow {
    #[must_use]
    pub fn hungry_permille(&self) -> u64 {
        (self.hungry_days * 1000)
            .checked_div(self.days)
            .unwrap_or(0)
    }

    /// Delivered as % of needed, for staple `k` (100 when nothing needed).
    #[must_use]
    pub fn delivered_pct(&self, k: usize) -> u64 {
        (self.delivered[k] * 100)
            .checked_div(self.needed[k])
            .unwrap_or(100)
    }

    /// Traders holding a fresh sighting, per day on average (x10).
    #[must_use]
    pub fn knowers_x10(&self) -> u64 {
        (self.knowers * 10).checked_div(self.days).unwrap_or(0)
    }
}

/// Runs the diagnosis and writes the table.
pub fn hunger(args: &HistoryArgs) -> Result<(), String> {
    let content = Arc::new(Content::embedded().map_err(|e| format!("{e:?}"))?);
    let staples = staple_indices(&content)?;
    let rows = run_all(args, &content, staples);
    std::fs::create_dir_all("out").map_err(|e| e.to_string())?;
    std::fs::write("out/hunger_worlds.csv", csv(&rows)).map_err(|e| e.to_string())?;
    print!("{}", summary(&rows));
    println!("table    out/hunger_worlds.csv");
    Ok(())
}

fn staple_indices(content: &Content) -> Result<[usize; 2], String> {
    let index = |name: &str| {
        content
            .economy
            .goods
            .keys()
            .position(|k| k == name)
            .ok_or_else(|| format!("no good named {name}"))
    };
    Ok([index(STAPLES[0])?, index(STAPLES[1])?])
}

fn run_all(args: &HistoryArgs, content: &Arc<Content>, staples: [usize; 2]) -> Vec<WorldRow> {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let seeds: Vec<u64> = (1..=args.seeds).collect();
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            let chunk: Vec<u64> = seeds.iter().copied().skip(t).step_by(threads).collect();
            let content = Arc::clone(content);
            let years = args.years;
            std::thread::spawn(move || {
                chunk
                    .into_iter()
                    .flat_map(|s| run_seed(s, years, &content, staples))
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let mut rows: Vec<WorldRow> = handles
        .into_iter()
        .flat_map(|h| h.join().unwrap_or_default())
        .collect();
    rows.sort_by_key(|r| (r.seed, r.world));
    rows
}

/// Runs one seed hour by hour and returns a row per world.
#[must_use]
pub fn run_seed(seed: u64, years: u64, content: &Content, staples: [usize; 2]) -> Vec<WorldRow> {
    let Ok(mut sim) = Sim::new(GenConfig::with_seed(seed), content) else {
        return Vec::new();
    };
    let mut rows = setup(&sim, seed, staples);
    let mut seen = vec![0u64; sim.galaxy().systems.len()];
    for day in 0..years * DAYS_PER_YEAR {
        let counted = day >= DAYS_PER_YEAR;
        for _ in 0..HOURS_PER_DAY {
            sim.step_hour();
            if counted {
                collect_sales(&sim, &mut seen, &mut rows, staples);
            }
        }
        if counted {
            sample_day(&sim, &mut rows, staples);
        }
    }
    for (row, w) in rows.iter_mut().zip(&sim.economy().worlds) {
        row.people_end = w.people;
    }
    near_supply(&sim, &mut rows, staples);
    rows
}

/// Each world's neighbourhood balance of each staple at today's people.
fn near_supply(sim: &Sim, rows: &mut [WorldRow], staples: [usize; 2]) {
    let e = sim.economy();
    let n = rows.len();
    let flow = |w: usize, g: usize| {
        let (r, people) = (e.rates_of(w), e.worlds[w].people);
        (daily(r.makes[g], people), daily(r.needs[g], people))
    };
    for w in 0..n {
        let near: Vec<usize> = (0..n)
            .filter(|&v| e.route_hours(rows[w].system, rows[v].system) <= NEAR_HOURS)
            .collect();
        for k in 0..2 {
            let (made, needed) = near.iter().fold((0, 0), |(m, d), &v| {
                let (a, b) = flow(v, staples[k]);
                (m + a, d + b)
            });
            rows[w].near_supply_pct[k] = (made * 100).checked_div(needed).unwrap_or(100);
        }
    }
}

/// What does not change: kind, makers nearby, starting people.
fn setup(sim: &Sim, seed: u64, staples: [usize; 2]) -> Vec<WorldRow> {
    let (g, e) = (sim.galaxy(), sim.economy());
    let makes = |w: usize, k: usize| e.rates_of(w).makes[staples[k]] > 0;
    (0..g.worlds.len())
        .map(|w| {
            let system = g.worlds[w].system;
            let mut row = WorldRow {
                seed,
                world: w,
                system,
                kind: g.world_types[usize::from(g.worlds[w].kind)].clone(),
                people_start: e.worlds[w].people,
                ..WorldRow::default()
            };
            for k in 0..2 {
                row.makes[k] = makes(w, k);
                let others = (0..g.worlds.len()).filter(|&v| v != w && makes(v, k));
                row.in_system[k] = others.clone().any(|v| g.worlds[v].system == system);
                row.nearest_hours[k] = others
                    .filter(|&v| g.worlds[v].system != system)
                    .map(|v| e.route_hours(system, g.worlds[v].system))
                    .min()
                    .unwrap_or(u32::MAX);
            }
            row
        })
        .collect()
}

/// Adds this hour's staple sales (from each system's recent trades).
fn collect_sales(sim: &Sim, seen: &mut [u64], rows: &mut [WorldRow], staples: [usize; 2]) {
    for (s, notes) in sim.economy().recent.iter().enumerate() {
        for n in notes.iter().filter(|n| n.hour > seen[s]) {
            let k = staples.iter().position(|&g| g == usize::from(n.good));
            if let (true, Some(k)) = (n.sold, k) {
                rows[usize::from(n.world)].delivered[k] += u64::from(n.qty);
            }
        }
        if let Some(last) = notes.last() {
            seen[s] = seen[s].max(last.hour);
        }
    }
}

/// Today's hunger, shortages, needs and fresh sightings.
fn sample_day(sim: &Sim, rows: &mut [WorldRow], staples: [usize; 2]) {
    let e = sim.economy();
    let hungry = e.hungry_worlds();
    let today = e.day;
    let mut knowers = vec![0u64; rows.len()];
    for t in &e.traders {
        for s in t.memory.iter().filter(|s| s.day + FRESH_DAYS >= today) {
            knowers[usize::from(s.world)] += 1;
        }
    }
    for (w, row) in rows.iter_mut().enumerate() {
        row.days += 1;
        row.knowers += knowers[w];
        for k in 0..2 {
            let g = staples[k];
            row.needed[k] += daily(e.rates_of(w).needs[g], e.worlds[w].people);
            if hungry[w] && e.shortages(w) & 1 << g != 0 {
                row.short_days[k] += 1;
            }
        }
        row.hungry_days += u64::from(hungry[w]);
    }
}

fn csv(rows: &[WorldRow]) -> String {
    let mut out = String::from(
        "seed,world,system,kind,people_start,people_end,hungry_permille,\
         food_short_days,water_short_days,food_delivered_pct,water_delivered_pct,\
         makes_food,makes_water,food_in_system,water_in_system,\
         food_nearest_hours,water_nearest_hours,fresh_knowers_x10,\
         food_near_supply_pct,water_near_supply_pct\n",
    );
    for r in rows {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.seed,
            r.world,
            r.system,
            r.kind,
            r.people_start,
            r.people_end,
            r.hungry_permille(),
            r.short_days[0],
            r.short_days[1],
            r.delivered_pct(0),
            r.delivered_pct(1),
            r.makes[0],
            r.makes[1],
            r.in_system[0],
            r.in_system[1],
            r.nearest_hours[0],
            r.nearest_hours[1],
            r.knowers_x10(),
            r.near_supply_pct[0],
            r.near_supply_pct[1],
        );
    }
    out
}

/// Counts and medians for the chronic worlds against the rest.
fn summary(rows: &[WorldRow]) -> String {
    let (chronic, fed): (Vec<&WorldRow>, Vec<&WorldRow>) = rows
        .iter()
        .partition(|r| r.hungry_permille() >= CHRONIC_PERMILLE);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "worlds   {} chronic (hungry >= {}%) of {}",
        chronic.len(),
        CHRONIC_PERMILLE / 10,
        rows.len()
    );
    for (name, set) in [("chronic", &chronic), ("others", &fed)] {
        let _ = writeln!(out, "{name:<8} {}", describe(set));
    }
    out
}

fn describe(set: &[&WorldRow]) -> String {
    let short = |k: usize| set.iter().filter(|r| r.short_days[k] > 0).count();
    let med = |f: &dyn Fn(&WorldRow) -> u64| {
        let mut v: Vec<u64> = set.iter().map(|r| f(r)).collect();
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0)
    };
    format!(
        "short of food {} / water {}; delivered median food {}% water {}%; \
         fresh knowers median {:.1}; nearest food maker median {} h, water {} h",
        short(0),
        short(1),
        med(&|r| r.delivered_pct(0)),
        med(&|r| r.delivered_pct(1)),
        med(&WorldRow::knowers_x10) as f64 / 10.0,
        med(&|r| u64::from(r.nearest_hours[0])),
        med(&|r| u64::from(r.nearest_hours[1])),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> WorldRow {
        WorldRow {
            days: 200,
            hungry_days: 50,
            delivered: [30, 0],
            needed: [60, 0],
            knowers: 25,
            ..WorldRow::default()
        }
    }

    #[test]
    fn hungry_permille_counts_days_hungry() {
        assert_eq!(row().hungry_permille(), 250);
    }

    #[test]
    fn hungry_permille_with_no_days_is_zero() {
        assert_eq!(WorldRow::default().hungry_permille(), 0);
    }

    #[test]
    fn delivered_pct_compares_with_need_and_is_full_when_nothing_needed() {
        assert_eq!(row().delivered_pct(0), 50);
        assert_eq!(row().delivered_pct(1), 100);
    }

    #[test]
    fn knowers_x10_averages_per_day() {
        assert_eq!(row().knowers_x10(), 1);
    }

    #[test]
    fn run_seed_returns_a_row_per_world_with_counted_days() {
        let content = Content::embedded().expect("content");
        let staples = staple_indices(&content).expect("staples");
        let rows = run_seed(1, 2, &content, staples);
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r.days == DAYS_PER_YEAR));
    }
}
