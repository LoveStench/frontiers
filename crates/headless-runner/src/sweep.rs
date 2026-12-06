//! `sweep`: runs many seeds for many years with no player and checks the
//! Stage 6 economy criteria (DESIGN.md §4): nothing breaks, galaxy trade
//! never falls below 30% of its peak, and shortages keep appearing on their
//! own; and (Stage 6b) people rarely go hungry: per seed and across seeds,
//! the share of world-days hungry and the worst world's share stay under
//! the limits below. Writes `out/sweep_years.csv` (one row per seed-year) and
//! `out/sweep_seeds.csv` (one row per seed) for `tools/analyse_sweep.py`.
//! Seeds run on several threads; each seed is deterministic on its own.
//! A run longer than `MID_YEARS` is also judged as it stood then, so one
//! 100-year sweep stands for the 50-year one too.

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use sim_core::lever::Lever;
use sim_core::time::{DAYS_PER_YEAR, HOURS_PER_DAY};
use sim_core::{GenConfig, Sim};
use sim_data::Content;

use crate::args::HistoryArgs;
use crate::sweep_churn::ChurnRow;
use crate::sweep_factions::{FactionRow, WarWatch};
use crate::sweep_hegemony::HegemonyTally;

pub const YEARS_CSV: &str = "out/sweep_years.csv";
pub const SEEDS_CSV: &str = "out/sweep_seeds.csv";

/// A longer run is also judged as it stood after this many years.
pub const MID_YEARS: u64 = 50;

/// Galaxy trade must stay above this % of its peak (§4 criterion 1).
pub const TRADE_FLOOR_PCT: u64 = 30;
/// Days ignored at the start while the first traders find their routes.
pub const WARMUP_DAYS: u64 = 30;
/// Days averaged when comparing trade with its peak (a month: single bulk
/// loads make weekly totals lumpy).
const SMOOTH_DAYS: usize = 30;

/// Hunger limits (Stage 6b), per mille of days after the first year. Each
/// seed: all worlds' hungry days, and the worst single world's.
pub const SEED_HUNGRY_MAX: u64 = 20;
pub const SEED_WORST_WORLD_MAX: u64 = 250;
/// Seeds `sweep_stopping` runs before deciding whether to go on.
const FIRST_BATCH: u64 = 32;

/// Across seeds: the median seed's figures.
pub const MEDIAN_HUNGRY_MAX: u64 = 5;
pub const MEDIAN_WORST_WORLD_MAX: u64 = 100;

/// One year of one seed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearRow {
    pub year: u64,
    pub trade_per_day: u64,
    pub shortage_worlds: u32,
    pub shortages_started: u64,
    pub people: u64,
}

/// One seed's run and verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedRun {
    pub seed: u64,
    pub years: Vec<YearRow>,
    /// Lowest 30-day trade after warm-up, as % of the highest 30-day trade
    /// reached before it (a slump, not slow early growth, is what counts).
    pub lowest_trade_pct: u64,
    /// Shortages that began after the first year.
    pub later_shortages: u64,
    /// After the first year: world-days whose people were dying of hunger,
    /// per mille of all world-days, and the worst single world's share.
    pub hungry_permille: u64,
    pub worst_world_hungry_permille: u64,
    /// Faction outcomes at the end (Stage 8b).
    pub factions: FactionRow,
    /// Hegemonies over the run (Stage 8d).
    pub hegemony: HegemonyTally,
    /// Wars, broken pacts and coalitions per decade (Stage 8d).
    pub churn: ChurnRow,
    /// The run as it stood after `MID_YEARS`, if it went on longer.
    pub mid: Option<Box<SeedRun>>,
    /// The sim's state hash at the end.
    pub end_hash: u64,
    pub millis: u128,
}

impl SeedRun {
    /// A run of `seed` before anything is recorded.
    #[must_use]
    pub fn empty(seed: u64) -> Self {
        Self {
            seed,
            years: Vec::new(),
            lowest_trade_pct: 100,
            later_shortages: 0,
            hungry_permille: 0,
            worst_world_hungry_permille: 0,
            factions: FactionRow::default(),
            hegemony: HegemonyTally::default(),
            churn: ChurnRow::default(),
            mid: None,
            end_hash: 0,
            millis: 0,
        }
    }

    /// Fills in the outcomes of the run as `sim` stands.
    fn conclude(&mut self, sim: &Sim, (daily, hungry): (&[u64], &[u64]), watch: &WarWatch) {
        let first = self.years.first().map_or(0, |y| y.shortages_started);
        let total = sim.economy().stats.shortages_started;
        self.later_shortages = total.saturating_sub(first);
        self.lowest_trade_pct = lowest_trade_pct(daily);
        let years = self.years.len() as u64;
        let counted = years.saturating_sub(1) * DAYS_PER_YEAR;
        (self.hungry_permille, self.worst_world_hungry_permille) = hunger_permille(hungry, counted);
        self.factions = FactionRow::of(sim, watch);
        self.hegemony = self.hegemony.finished().with_money(sim);
        self.churn = ChurnRow::of(sim, years);
        self.end_hash = sim.state_hash();
    }

    /// Which criteria the run breaks (empty when it passes).
    #[must_use]
    pub fn failures(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.lowest_trade_pct < TRADE_FLOOR_PCT {
            out.push(format!("trade fell to {}% of peak", self.lowest_trade_pct));
        }
        if self.later_shortages == 0 {
            out.push("no shortages after year 1".to_owned());
        }
        if self.years.iter().any(|y| y.people == 0) {
            out.push("population reached zero".to_owned());
        }
        if self.hungry_permille > SEED_HUNGRY_MAX {
            out.push(format!(
                "world-days hungry {} per mille (most {SEED_HUNGRY_MAX})",
                self.hungry_permille
            ));
        }
        if self.worst_world_hungry_permille > SEED_WORST_WORLD_MAX {
            out.push(format!(
                "a world hungry {} per mille of days (most {SEED_WORST_WORLD_MAX})",
                self.worst_world_hungry_permille
            ));
        }
        out.extend(self.factions.failures());
        out
    }
}

/// The across-seed criteria the runs break (empty when they pass).
#[must_use]
pub fn galaxy_failures(runs: &[SeedRun]) -> Vec<String> {
    let (hungry, worst) = hunger_medians(runs);
    let rows: Vec<FactionRow> = runs.iter().map(|r| r.factions).collect();
    let mut out = crate::sweep_factions::galaxy_failures(&rows);
    let tallies: Vec<HegemonyTally> = runs.iter().map(|r| r.hegemony).collect();
    out.extend(crate::sweep_hegemony::failures(&tallies));
    out.extend(churn_failures(runs));
    if hungry > MEDIAN_HUNGRY_MAX {
        out.push(format!(
            "median seed's world-days hungry {hungry} per mille (most {MEDIAN_HUNGRY_MAX})"
        ));
    }
    if worst > MEDIAN_WORST_WORLD_MAX {
        out.push(format!(
            "median seed's worst world hungry {worst} per mille (most {MEDIAN_WORST_WORLD_MAX})"
        ));
    }
    out
}

/// Medians and extremes of the faction outcomes, as one line.
fn factions_line(runs: &[SeedRun]) -> String {
    let show = |f: fn(&FactionRow) -> u64| spread(runs, f);
    format!(
        "factions (min/median/max) largest {}%, smallest {} worlds, independent {}%, changed hands {}, pacts signed {}, lapsed {}, broken {}, successions {}",
        show(|f| f.largest_pct),
        show(|f| f.smallest_worlds),
        show(|f| f.independent_pct),
        show(|f| f.changed_hands),
        show(|f| f.signed),
        show(|f| f.lapsed),
        show(|f| f.broken),
        show(|f| f.successions),
    ) + &format!(
        "\nwar      (min/median/max) wars {}, battles {}, ships lost {}, longest war {} days, war goods in war {}% of peace",
        show(|f| f.wars),
        show(|f| f.battles),
        show(|f| f.ships_lost),
        show(|f| u64::from(f.longest_war_days)),
        show(|f| f.war_price_pct),
    ) + &format!(
        "\npirates  (min/median/max) raids {}, per trade ship-year x10 {}, cells at end {}, ships at end {}, trade ships lost {}, clans alive x10 {}",
        show(|f| f.raids),
        show(|f| f.raid_rate_x10),
        show(|f| f.pirate_cells),
        show(|f| f.pirate_ships),
        show(|f| f.traders_lost),
        show(|f| f.clans_mean_x10),
    ) + &format!(
        "\nstanding (min/median/max) crew-faction pairs per mille: honoured or kin {}, welcome {}, unwelcome or worse {}; worlds turning a crew away {}",
        show(|f| f.standing.honoured_pm),
        show(|f| f.standing.welcome_pm),
        show(|f| f.standing.hostile_pm),
        show(|f| f.worlds_refusing),
    ) + &contracts_line(runs)
}

/// Medians and extremes of the contract counts, as one line.
fn contracts_line(runs: &[SeedRun]) -> String {
    let show = |f: fn(&FactionRow) -> u64| spread(runs, f);
    format!(
        "\ncontracts (min/median/max) posted {}, taken {}, done {}, failed {}, smugglers caught {}, crews rescued {}",
        show(|f| f.contracts.posted),
        show(|f| f.contracts.taken),
        show(|f| f.contracts.done),
        show(|f| f.contracts.failed),
        show(|f| f.contracts.caught),
        show(|f| f.contracts.rescued),
    ) + &format!(
        "
crews    (min/median/max) records {}, opinions per crew x10 {}, liked per mille {}, hostile per mille {}, deeds witnessed {}, pairs gossiped {}",
        show(|f| f.crews.records),
        show(|f| f.crews.opinions_x10),
        show(|f| f.crews.liked_pm),
        show(|f| f.crews.hostile_pm),
        show(|f| f.crews.witnessed),
        show(|f| f.crews.gossip),
    )
}

/// The min/median/max of a faction outcome over `runs`.
fn spread(runs: &[SeedRun], f: fn(&FactionRow) -> u64) -> String {
    let mut v: Vec<u64> = runs.iter().map(|r| f(&r.factions)).collect();
    v.sort_unstable();
    let at = |k: usize| v.get(k).copied().unwrap_or(0);
    format!(
        "{}/{}/{}",
        at(0),
        at(v.len() / 2),
        at(v.len().saturating_sub(1))
    )
}

/// The median seed's (world-days hungry, worst world) per mille.
fn hunger_medians(runs: &[SeedRun]) -> (u64, u64) {
    let median = |f: fn(&SeedRun) -> u64| {
        let mut v: Vec<u64> = runs.iter().map(f).collect();
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0)
    };
    (
        median(|r| r.hungry_permille),
        median(|r| r.worst_world_hungry_permille),
    )
}

/// Runs the sweep, writes the tables and fails if any seed breaks a criterion.
pub fn sweep(args: &HistoryArgs) -> Result<(), String> {
    let content = Arc::new(Content::embedded().map_err(|e| format!("{e:?}"))?);
    if let Some(id) = &args.lever {
        lever_of(&content, id)?;
        println!("lever    {}", lever_text(id));
    }
    let start = Instant::now();
    let runs = run_all(args, 1..=args.seeds, &content);
    judge(args, &runs, start)
}

/// As `sweep` with no lever, but stops after the first batch if a seed
/// there breaks a criterion of its own: the sweep fails whatever the rest do.
pub fn sweep_stopping(args: &HistoryArgs) -> Result<(), String> {
    let content = Arc::new(Content::embedded().map_err(|e| format!("{e:?}"))?);
    let start = Instant::now();
    let first = args.seeds.min(FIRST_BATCH);
    let mut runs = run_all(args, 1..=first, &content);
    if certain_failure(&runs) {
        println!("sweep    stopped after {first} seeds");
    } else {
        runs.extend(run_all(args, first + 1..=args.seeds, &content));
    }
    judge(args, &runs, start)
}

/// Whether a seed already breaks a criterion, at the end or midway.
fn certain_failure(runs: &[SeedRun]) -> bool {
    seed_failures(runs).is_some() || seed_failures(&mid_runs(runs)).is_some()
}

/// Writes the tables, reports the runs and gives the verdict.
fn judge(args: &HistoryArgs, runs: &[SeedRun], start: Instant) -> Result<(), String> {
    write_tables(runs)?;
    report(runs, start.elapsed().as_secs());
    println!("tables   {YEARS_CSV}, {SEEDS_CSV}");
    if args
        .lever
        .as_deref()
        .is_some_and(|l| l.starts_with("fall:"))
    {
        return fall_verdict(runs);
    }
    let mid = mid_runs(runs);
    if args.lever.is_some() || mid.is_empty() {
        return verdict(runs, args.lever.is_some());
    }
    println!("--- as it stood after {MID_YEARS} years");
    report(&mid, 0);
    both(verdict(&mid, false), verdict(runs, false))
}

/// The runs as they stood after `MID_YEARS` (none if they went no longer).
fn mid_runs(runs: &[SeedRun]) -> Vec<SeedRun> {
    runs.iter()
        .filter_map(|r| r.mid.as_deref().cloned())
        .collect()
}

/// Both verdicts as one, saying which failed.
fn both(mid: Result<(), String>, end: Result<(), String>) -> Result<(), String> {
    match (mid, end) {
        (Ok(()), end) => end,
        (Err(m), Ok(())) => Err(format!("after {MID_YEARS} years: {m}")),
        (Err(m), Err(e)) => Err(format!("after {MID_YEARS} years: {m}; at the end: {e}")),
    }
}

/// Runs `seeds`, each thread taking the next one as it finishes.
pub fn run_all(
    args: &HistoryArgs,
    seeds: std::ops::RangeInclusive<u64>,
    content: &Arc<Content>,
) -> Vec<SeedRun> {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let seeds = Arc::new(Mutex::new(seeds));
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let content = Arc::clone(content);
            let seeds = Arc::clone(&seeds);
            let years = args.years;
            let lever = args.lever.clone();
            std::thread::spawn(move || {
                std::iter::from_fn(|| seeds.lock().ok()?.next())
                    .map(|s| run_seed(s, years, &content, lever.as_deref()))
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let mut runs: Vec<SeedRun> = handles
        .into_iter()
        .flat_map(|h| h.join().unwrap_or_default())
        .collect();
    runs.sort_by_key(|r| r.seed);
    runs
}

/// The index of faction `id` (factions are in id order), or an error
/// naming the ones there are.
pub fn lever_faction(content: &Content, id: &str) -> Result<u8, String> {
    content
        .factions
        .keys()
        .position(|k| k == id)
        .and_then(|i| u8::try_from(i).ok())
        .ok_or_else(|| {
            let ids: Vec<&str> = content.factions.keys().map(String::as_str).collect();
            format!("no faction `{id}` (factions: {})", ids.join(", "))
        })
}

/// The lever an argument names (`fall:<faction>`, else the hegemon's id).
pub fn lever_of(content: &Content, text: &str) -> Result<Lever, String> {
    Ok(match text.strip_prefix("fall:") {
        Some(id) => Lever::Fall {
            faction: lever_faction(content, id)?,
        },
        None => Lever::Hegemon {
            faction: lever_faction(content, text)?,
        },
    })
}

/// What a lever does, in words.
#[must_use]
pub fn lever_text(text: &str) -> String {
    match text.strip_prefix("fall:") {
        Some(id) => format!("{id} starts with no world (dev-only test lever)"),
        None => format!("{text} starts as the hegemon (dev-only test lever)"),
    }
}

/// Under the fall lever, a seed's faction must meet a fate in at least
/// this % of seeds (it may win a world back first).
pub const FALL_FATES_MIN_PCT: u64 = 90;

/// Whether the fall lever's runs pass: enough of them saw a fate.
pub fn fall_verdict(runs: &[SeedRun]) -> Result<(), String> {
    let met = runs.iter().filter(|r| r.hegemony.fates > 0).count() as u64;
    match (met * 100).checked_div(runs.len() as u64) {
        Some(pct) if pct < FALL_FATES_MIN_PCT => Err(format!(
            "a faction met its fate in {pct}% of seeds (least {FALL_FATES_MIN_PCT}%)"
        )),
        _ => Ok(()),
    }
}

/// Runs one seed day by day, recording each day's trade; `lever` names a
/// faction a dev-only test lever makes the hegemon at the start.
#[must_use]
pub fn run_seed(seed: u64, years: u64, content: &Content, lever: Option<&str>) -> SeedRun {
    run_judged_at(MID_YEARS, (seed, years), content, lever)
}

/// As `run_seed`, also keeping the run as it stood after `mid` years.
fn run_judged_at(
    mid: u64,
    (seed, years): (u64, u64),
    content: &Content,
    lever: Option<&str>,
) -> SeedRun {
    let start = Instant::now();
    let mut run = SeedRun::empty(seed);
    let Some(mut sim) = start_sim(seed, content, lever) else {
        return run;
    };
    let mut daily: Vec<u64> = Vec::new();
    let mut hungry_days = vec![0u64; sim.galaxy().worlds.len()];
    let mut watch = WarWatch::new(content);
    for year in 0..years {
        let row = run_year(
            &mut sim,
            year,
            (&mut daily, &mut hungry_days),
            (&mut watch, &mut run.hegemony),
        );
        run.years.push(row);
        if year + 1 == mid && years > mid {
            let mut then = run.clone();
            then.conclude(&sim, (&daily, &hungry_days), &watch);
            run.mid = Some(Box::new(then));
        }
    }
    run.conclude(&sim, (&daily, &hungry_days), &watch);
    run.millis = start.elapsed().as_millis();
    run
}

/// A new run of `seed`, with the lever applied if one is named.
fn start_sim(seed: u64, content: &Content, lever: Option<&str>) -> Option<Sim> {
    let mut sim = Sim::new(GenConfig::with_seed(seed), content).ok()?;
    if let Some(id) = lever {
        sim.apply_lever(lever_of(content, id).ok()?, content).ok()?;
    }
    Some(sim)
}

/// One year day by day: records each day's trade and, after the first
/// year, which worlds went hungry.
fn run_year(
    sim: &mut Sim,
    year: u64,
    (daily, hungry_days): (&mut Vec<u64>, &mut [u64]),
    (watch, hegemony): (&mut WarWatch, &mut HegemonyTally),
) -> YearRow {
    let mut traded = 0;
    for _ in 0..DAYS_PER_YEAR {
        sim.step_hours(HOURS_PER_DAY);
        watch.daily(sim);
        hegemony.daily(sim);
        let day = sim.economy().stats.traded_yesterday;
        traded += day;
        daily.push(day);
        if year > 0 {
            count_hungry(hungry_days, &sim.economy().hungry_worlds());
        }
    }
    let s = &sim.economy().stats;
    YearRow {
        year: year + 1,
        trade_per_day: traded / DAYS_PER_YEAR,
        shortage_worlds: s.shortage_worlds,
        shortages_started: s.shortages_started,
        people: s.people,
    }
}

fn count_hungry(days: &mut [u64], hungry: &[bool]) {
    for (d, h) in days.iter_mut().zip(hungry) {
        *d += u64::from(*h);
    }
}

/// (all worlds' hungry days, the worst world's) per mille of `counted`
/// days each.
#[must_use]
pub fn hunger_permille(hungry_days: &[u64], counted: u64) -> (u64, u64) {
    if counted == 0 || hungry_days.is_empty() {
        return (0, 0);
    }
    let total: u64 = hungry_days.iter().sum();
    let worst = hungry_days.iter().copied().max().unwrap_or(0);
    let world_days = counted * hungry_days.len() as u64;
    (total * 1000 / world_days, worst * 1000 / counted)
}

/// The lowest 30-day trade after warm-up, as % of the highest 30-day trade
/// reached up to then.
#[must_use]
pub fn lowest_trade_pct(daily: &[u64]) -> u64 {
    let skip = usize::try_from(WARMUP_DAYS).unwrap_or(0);
    let mut peak = 0u64;
    let mut lowest: Option<u64> = None;
    for sum in daily
        .windows(SMOOTH_DAYS)
        .skip(skip)
        .map(|w| w.iter().sum::<u64>())
    {
        peak = peak.max(sum);
        if let Some(pct) = (sum * 100).checked_div(peak) {
            lowest = Some(lowest.map_or(pct, |l| l.min(pct)));
        }
    }
    lowest.unwrap_or(0)
}

/// The header of the seeds table, one line.
const SEEDS_HEADER: &str = "seed,pass,lowest_trade_pct,later_shortages,hungry_permille,worst_world_hungry_permille,\
     largest_faction_pct,smallest_faction_worlds,independent_pct,changed_hands,pacts_signed,\
     pacts_lapsed,pacts_broken,successions,wars,battles,ships_lost,longest_war_days,\
     war_price_pct,raids,raid_rate_x10,pirate_cells,pirate_ships,pirate_gap_days,traders_lost,clans_mean_x10,\
     standing_honoured_pm,standing_welcome_pm,standing_hostile_pm,worlds_refusing,\
     contracts_posted,contracts_taken,contracts_done,contracts_failed,contracts_caught,contracts_rescued,\
     crew_records,crew_opinions_x10,crew_liked_pm,crew_hostile_pm,crews_witnessed,crews_gossip,\
     hegemonies,hegemony_on_time,hegemony_overdue,longest_hegemony_days,top_hegemony_score,\
     favours_spent,richest_treasury,fates,churn_mean_x10,churn_quietest,churn_busiest,millis,failures\n";

fn write_tables(runs: &[SeedRun]) -> Result<(), String> {
    let mut years =
        String::from("seed,year,trade_per_day,shortage_worlds,shortages_started,people\n");
    let mut seeds = String::from(SEEDS_HEADER);
    for r in runs {
        for y in &r.years {
            let _ = writeln!(
                years,
                "{},{},{},{},{},{}",
                r.seed, y.year, y.trade_per_day, y.shortage_worlds, y.shortages_started, y.people
            );
        }
        let failures = r.failures();
        let _ = writeln!(
            seeds,
            "{},{},{},{},{},{},{},{},{},{},\"{}\"",
            r.seed,
            failures.is_empty(),
            r.lowest_trade_pct,
            r.later_shortages,
            r.hungry_permille,
            r.worst_world_hungry_permille,
            r.factions.csv_fields(),
            r.hegemony.csv_fields(),
            r.churn.csv_fields(),
            r.millis,
            failures.join("; ")
        );
    }
    std::fs::create_dir_all("out").map_err(|e| e.to_string())?;
    std::fs::write(YEARS_CSV, years).map_err(|e| e.to_string())?;
    std::fs::write(SEEDS_CSV, seeds).map_err(|e| e.to_string())
}

/// Hunger across seeds, as one line.
fn hunger_line(runs: &[SeedRun]) -> String {
    let mut hungry: Vec<u64> = runs.iter().map(|r| r.hungry_permille).collect();
    let mut worst: Vec<u64> = runs.iter().map(|r| r.worst_world_hungry_permille).collect();
    hungry.sort_unstable();
    worst.sort_unstable();
    let mid = |v: &[u64]| v.get(v.len() / 2).copied().unwrap_or(0);
    let top = |v: &[u64]| v.last().copied().unwrap_or(0);
    format!(
        "hunger   world-days hungry: median {} per mille, worst seed {}; worst world: median {}, worst {}",
        mid(&hungry),
        top(&hungry),
        mid(&worst),
        top(&worst)
    )
}

fn report(runs: &[SeedRun], seconds: u64) {
    let failing = runs.iter().filter(|r| !r.failures().is_empty()).count();
    let lowest = runs.iter().map(|r| r.lowest_trade_pct).min().unwrap_or(0);
    println!(
        "sweep    {} seeds, {} pass, {seconds} s",
        runs.len(),
        runs.len() - failing
    );
    println!(
        "trade    lowest 30-day trade after warm-up: {lowest}% of peak (floor {TRADE_FLOOR_PCT}%)"
    );
    println!("{}", hunger_line(runs));
    println!("{}", factions_line(runs));
    let tallies: Vec<HegemonyTally> = runs.iter().map(|r| r.hegemony).collect();
    println!("{}", crate::sweep_hegemony::line(&tallies));
    println!("{}", crate::sweep_hegemony::money_line(&tallies));
    let churn: Vec<ChurnRow> = runs.iter().map(|r| r.churn.clone()).collect();
    println!("{}", crate::sweep_churn::line(&churn));
}

/// Whether the runs pass. A levered run is judged only on hegemony: the
/// lever must make a hegemon in most seeds, and criterion 3 must hold (the
/// lever breaks the other limits on purpose).
pub fn verdict(runs: &[SeedRun], levered: bool) -> Result<(), String> {
    let tallies: Vec<HegemonyTally> = runs.iter().map(|r| r.hegemony).collect();
    if levered {
        let mut out = crate::sweep_hegemony::failures(&tallies);
        out.extend(crate::sweep_hegemony::lever_failures(&tallies));
        out.extend(churn_failures(runs));
        return if out.is_empty() {
            Ok(())
        } else {
            Err(out.join("; "))
        };
    }
    let mut out = galaxy_failures(runs);
    out.extend(seed_failures(runs));
    if out.is_empty() {
        Ok(())
    } else {
        Err(out.join("; "))
    }
}

/// Criterion 4: churn inside the band in enough seeds.
fn churn_failures(runs: &[SeedRun]) -> Vec<String> {
    let rows: Vec<ChurnRow> = runs.iter().map(|r| r.churn.clone()).collect();
    crate::sweep_churn::failures(&rows)
}

/// The seeds that break a criterion of their own, as one line (none if
/// every seed passes).
fn seed_failures(runs: &[SeedRun]) -> Option<String> {
    let failing: Vec<&SeedRun> = runs.iter().filter(|r| !r.failures().is_empty()).collect();
    let r = failing.first()?;
    Some(format!(
        "{} seeds break a criterion (first: seed {}: {})",
        failing.len(),
        r.seed,
        r.failures().join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_header_is_one_line_of_plain_names() {
        let body = SEEDS_HEADER.strip_suffix('\n').unwrap_or("");
        assert!(!body.is_empty());
        assert!(
            body.split(',').all(|c| !c.is_empty()
                && c.chars()
                    .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')),
            "{body}"
        );
    }

    #[test]
    fn lowest_trade_pct_steady_trade_is_100() {
        assert_eq!(lowest_trade_pct(&[50; 60]), 100);
    }

    #[test]
    fn lowest_trade_pct_slump_after_warmup_is_seen() {
        let mut days = vec![100; 200];
        for d in &mut days[100..130] {
            *d = 10;
        }
        assert_eq!(lowest_trade_pct(&days), 10);
    }

    #[test]
    fn lowest_trade_pct_growth_is_not_a_slump() {
        let days: Vec<u64> = (0..120).map(|d| 10 + d).collect();
        assert_eq!(lowest_trade_pct(&days), 100);
    }

    #[test]
    fn lowest_trade_pct_no_trade_is_zero() {
        assert_eq!(lowest_trade_pct(&[0; 60]), 0);
        assert_eq!(lowest_trade_pct(&[]), 0);
    }

    #[test]
    fn hunger_permille_counts_all_worlds_and_the_worst() {
        assert_eq!(hunger_permille(&[0, 10, 30], 100), (133, 300));
    }

    #[test]
    fn hunger_permille_nothing_counted_is_zero() {
        assert_eq!(hunger_permille(&[5, 5], 0), (0, 0));
        assert_eq!(hunger_permille(&[], 10), (0, 0));
    }

    #[test]
    fn failures_name_each_broken_criterion() {
        let run = SeedRun {
            seed: 1,
            years: vec![YearRow {
                year: 1,
                trade_per_day: 0,
                shortage_worlds: 0,
                shortages_started: 0,
                people: 0,
            }],
            lowest_trade_pct: 12,
            later_shortages: 0,
            hungry_permille: 0,
            worst_world_hungry_permille: 0,
            factions: healthy(),
            hegemony: HegemonyTally::default(),
            churn: ChurnRow::default(),
            mid: None,
            end_hash: 0,
            millis: 0,
        };
        assert_eq!(run.failures().len(), 3);
    }

    #[test]
    fn certain_failure_healthy_runs_go_on() {
        assert!(!certain_failure(&[fed(0, 0), fed(0, 0)]));
    }

    #[test]
    fn certain_failure_one_bad_seed_is_enough() {
        let bad = fed(SEED_HUNGRY_MAX + 1, 0);
        assert!(certain_failure(&[fed(0, 0), bad]));
    }

    #[test]
    fn certain_failure_sees_a_seed_bad_midway() {
        let mut run = fed(0, 0);
        run.mid = Some(Box::new(fed(SEED_HUNGRY_MAX + 1, 0)));
        assert!(certain_failure(&[run]));
    }

    #[test]
    fn both_names_the_verdict_that_failed() {
        assert_eq!(both(Ok(()), Ok(())), Ok(()));
        assert_eq!(both(Ok(()), Err("x".into())), Err("x".into()));
        let mid = both(Err("x".into()), Ok(()));
        assert_eq!(mid, Err("after 50 years: x".into()));
        let all = both(Err("x".into()), Err("y".into()));
        assert_eq!(all, Err("after 50 years: x; at the end: y".into()));
    }

    #[test]
    fn run_seed_mid_matches_a_run_that_stops_there() {
        let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let long = run_judged_at(1, (1, 2), &content, None);
        let mut short = run_seed(1, 1, &content, None);
        short.millis = 0;
        assert_eq!(long.mid.as_deref(), Some(&short));
    }

    #[test]
    fn verdict_levered_judges_only_hegemony() {
        let mut broken = fed(SEED_HUNGRY_MAX + 1, 0);
        broken.hegemony.began = 1;
        broken.hegemony.on_time = 1;
        assert!(!broken.failures().is_empty());
        assert_eq!(verdict(&[broken.clone()], true), Ok(()));
        assert!(verdict(&[broken], false).is_err());
    }

    #[test]
    fn verdict_seed_and_galaxy_failures_are_both_reported() {
        let mut broken = fed(SEED_HUNGRY_MAX + 1, 0);
        broken.hegemony.began = 1;
        broken.hegemony.overdue = 1;
        let err = verdict(&[broken], false).unwrap_err();
        assert!(
            err.contains("seed 1") && err.contains("hegemonies"),
            "{err}"
        );
    }

    #[test]
    fn verdict_reports_churn_out_of_band() {
        let mut quiet = fed(0, 0);
        quiet.churn = ChurnRow { decades: vec![0] };
        let err = verdict(&[quiet], false).unwrap_err();
        assert!(err.contains("churn"), "{err}");
    }

    #[test]
    fn verdict_levered_without_a_hegemon_fails() {
        assert!(verdict(&[fed(0, 0)], true).is_err());
    }

    #[test]
    fn lever_faction_finds_ids_in_order() {
        let c = Content::embedded().expect("content");
        let ids: Vec<&String> = c.factions.keys().collect();
        assert_eq!(lever_faction(&c, ids[1]), Ok(1));
    }

    #[test]
    fn lever_faction_unknown_id_names_the_factions() {
        let c = Content::embedded().expect("content");
        let err = lever_faction(&c, "nobody").unwrap_err();
        assert!(
            err.contains("no faction `nobody`") && err.contains("cromdar"),
            "{err}"
        );
    }

    /// A passing run with the given hunger figures.
    fn fed(hungry: u64, worst: u64) -> SeedRun {
        SeedRun {
            seed: 1,
            years: Vec::new(),
            lowest_trade_pct: 100,
            later_shortages: 1,
            hungry_permille: hungry,
            worst_world_hungry_permille: worst,
            factions: healthy(),
            hegemony: HegemonyTally::default(),
            churn: ChurnRow { decades: vec![2] },
            mid: None,
            end_hash: 0,
            millis: 0,
        }
    }

    /// Faction outcomes that pass every criterion.
    fn healthy() -> FactionRow {
        FactionRow {
            largest_pct: 40,
            smallest_worlds: 10,
            independent_pct: 20,
            signed: 2,
            pirate_cells: 3,
            ..FactionRow::default()
        }
    }

    #[test]
    fn failures_hunger_at_the_limits_passes() {
        assert!(
            fed(SEED_HUNGRY_MAX, SEED_WORST_WORLD_MAX)
                .failures()
                .is_empty()
        );
    }

    #[test]
    fn failures_hunger_over_the_limits_fails_each() {
        assert_eq!(fed(SEED_HUNGRY_MAX + 1, 0).failures().len(), 1);
        assert_eq!(fed(0, SEED_WORST_WORLD_MAX + 1).failures().len(), 1);
    }

    #[test]
    fn galaxy_failures_judge_the_median_seed() {
        let runs = [fed(0, 0), fed(6, 101), fed(20, 250)];
        assert_eq!(galaxy_failures(&runs).len(), 2);
        let runs = [fed(0, 0), fed(5, 100), fed(20, 250)];
        assert!(galaxy_failures(&runs).is_empty());
    }

    #[test]
    fn galaxy_failures_with_no_runs_pass() {
        assert!(galaxy_failures(&[]).is_empty());
    }
}
