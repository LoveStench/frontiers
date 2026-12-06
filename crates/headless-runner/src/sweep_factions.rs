//! Faction outcomes of one seed's run, for the sweep (Stage 8b, DESIGN.md
//! §4): every faction survives, none holds most of the galaxy, some worlds
//! stay independent, and factions make pacts.

use sim_core::Sim;
use sim_core::event::EventId;
use sim_core::factions::INDEPENDENT;

/// At most this % of seeds may see a major fall (hold no worlds at the end;
/// defeat is in the design, its fates come in 8d).
pub const FALLEN_MAX_PCT: u64 = 15;
/// Pirates must not take over trade: raids per trade ship per year, in
/// tenths, at most this (about 1-2% of laden departures).
pub const RAIDS_MAX_X10: u64 = 50;
/// No faction may hold more than this % of all worlds at the end.
pub const LARGEST_MAX_PCT: u64 = 60;
/// At least this % of worlds stay independent.
pub const INDEPENDENT_MIN_PCT: u64 = 5;
/// At least this many pacts are signed in the run.
pub const PACTS_MIN: u64 = 1;
/// Pirates must not die out: at the end, a cell was alive within this many
/// days (new cells form every three years, so a run can end between one
/// dying and the next forming).
pub const PIRATE_GAP_MAX_DAYS: u32 = 3 * 365;

/// Goods whose prices show war demand (what shipyards and fleets buy).
pub const WAR_GOODS: [&str; 3] = ["alloys", "ship_components", "munitions"];

/// Criteria judged across all seeds: majors fall in few of them.
#[must_use]
pub fn galaxy_failures(rows: &[FactionRow]) -> Vec<String> {
    let fallen = rows.iter().filter(|r| r.smallest_worlds == 0).count() as u64;
    let pct = (fallen * 100).checked_div(rows.len() as u64).unwrap_or(0);
    if pct > FALLEN_MAX_PCT {
        vec![format!(
            "a major fell in {pct}% of seeds (most {FALLEN_MAX_PCT}%)"
        )]
    } else {
        Vec::new()
    }
}

/// Event codes (`EventKind::code`).
const CHANGED_HANDS: u64 = 44;
const SHIPS_LOST: u64 = 51;
const WARS: u64 = 52;
const BATTLES: u64 = 54;
const SIGNED: u64 = 45;
const LAPSED: u64 = 47;
const BROKEN: u64 = 48;
const SUCCEEDED: u64 = 49;
const RAIDED: u64 = 56;
const TRADERS_LOST: u64 = 75;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FactionRow {
    /// The largest faction's share of worlds at the end, %.
    pub largest_pct: u64,
    /// Worlds the smallest faction holds at the end.
    pub smallest_worlds: u64,
    /// Worlds no faction controls at the end, %.
    pub independent_pct: u64,
    pub changed_hands: u64,
    pub signed: u64,
    pub lapsed: u64,
    pub broken: u64,
    pub successions: u64,
    pub wars: u64,
    pub battles: u64,
    pub ships_lost: u64,
    /// The longest any war ran, days.
    pub longest_war_days: u32,
    /// War goods' prices on days at war, % of their prices on days at
    /// peace (0 if the seed saw no war or no peace).
    pub war_price_pct: u64,
    /// Trade ships raided by pirates over the run, and per trade ship per
    /// year in tenths.
    pub raids: u64,
    pub raid_rate_x10: u64,
    /// Pirate cells and ships at the end.
    pub pirate_cells: u64,
    /// Days at the end since a pirate cell was last alive (0 if one is).
    pub pirate_gap_days: u32,
    pub pirate_ships: u64,
    /// Trade ships pirates destroyed over the run.
    pub traders_lost: u64,
    /// Pirate clans alive on an average day, in tenths.
    pub clans_mean_x10: u64,
    /// Crew-faction pairs (crews flying at the end) at Honoured or Kin, at
    /// Welcome, and at Unwelcome or worse, per mille (§5c snowball watch).
    pub standing: Standing,
    /// Worlds turning at least one crew away at the end.
    pub worlds_refusing: u64,
    /// Contracts over the whole run (§6b), all kinds.
    pub contracts: ContractCounts,
    /// Crews' records and opinions of ships met at the end (§5c, Draft 75).
    pub crews: CrewCounts,
}

/// Crews' records and opinions at the end of a run: records kept, mean
/// opinions held per living crew (tenths), opinions at Welcome or better
/// and at Unwelcome or worse (per mille of opinions held), deeds witnessed
/// and pairs that gossiped over the run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CrewCounts {
    pub records: u64,
    pub opinions_x10: u64,
    pub liked_pm: u64,
    pub hostile_pm: u64,
    pub witnessed: u64,
    pub gossip: u64,
}

impl CrewCounts {
    /// From the crews' store.
    #[must_use]
    pub fn of(c: &sim_core::crews::Crews) -> Self {
        let t = c.tier_counts();
        let held: u64 = t.iter().sum();
        let pm = |n: u64| (n * 1000).checked_div(held).unwrap_or(0);
        Self {
            records: c.records.len() as u64,
            opinions_x10: (held * 10).checked_div(c.living() as u64).unwrap_or(0),
            liked_pm: pm(t[4] + t[5] + t[6]),
            hostile_pm: pm(t[0] + t[1] + t[2]),
            witnessed: c.stats.witnessed,
            gossip: c.stats.gossip,
        }
    }
}

/// Contracts posted, taken, done and failed over a run, smugglers caught
/// and stranded crews rescued.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContractCounts {
    pub posted: u64,
    pub taken: u64,
    pub done: u64,
    pub failed: u64,
    pub caught: u64,
    pub rescued: u64,
}

impl ContractCounts {
    /// The run's totals from the board's stats.
    #[must_use]
    pub fn of(s: &sim_core::contracts::ContractStats) -> Self {
        Self {
            posted: s.posted.iter().sum(),
            taken: s.taken.iter().sum(),
            done: s.done.iter().sum(),
            failed: s.failed.iter().sum(),
            caught: s.caught,
            rescued: s.rescued,
        }
    }
}

/// How standing is spread over crew-faction pairs, per mille.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Standing {
    pub honoured_pm: u64,
    pub welcome_pm: u64,
    pub hostile_pm: u64,
}

impl Standing {
    /// From faction tier counts (Anathema to Kin) over `pairs` pairs.
    #[must_use]
    pub fn of(counts: &[u64; 7], pairs: u64) -> Self {
        let pm = |n: u64| n * 1000 / pairs.max(1);
        Self {
            honoured_pm: pm(counts[5] + counts[6]),
            welcome_pm: pm(counts[4]),
            hostile_pm: pm(counts[0] + counts[1] + counts[2]),
        }
    }
}

/// Watches a run day by day for war: how long wars last and what war
/// goods cost in war and in peace.
#[derive(Debug, Clone, Default)]
pub struct WarWatch {
    goods: Vec<usize>,
    days: [u64; 2],
    price_sum: [u64; 2],
    longest: u32,
    /// The last day a pirate cell was alive, and the latest day seen.
    pirates_seen: u32,
    today: u32,
    /// Clans alive summed over the days watched.
    clan_days: u64,
}

impl WarWatch {
    #[must_use]
    pub fn new(content: &sim_data::Content) -> Self {
        let ids: Vec<&String> = content.economy.goods.keys().collect();
        Self {
            goods: WAR_GOODS
                .iter()
                .filter_map(|g| ids.iter().position(|k| *k == g))
                .collect(),
            ..Self::default()
        }
    }

    /// Records today: whether any war is on, and the war goods' mean price
    /// as % of base at the factions' shipyards.
    pub fn daily(&mut self, sim: &Sim) {
        let e = sim.economy();
        let today = e.day;
        self.today = today;
        if !sim.pirates().cells.is_empty() {
            self.pirates_seen = today;
        }
        self.clan_days += sim.pirates().cells.len() as u64;
        let at_war = usize::from(!sim.wars().wars.is_empty());
        for w in &sim.wars().wars {
            self.longest = self.longest.max(today.saturating_sub(w.since));
        }
        let bases = e.bases();
        let mut sum = 0u64;
        let mut n = 0u64;
        for world in sim
            .shipyards()
            .into_iter()
            .flatten()
            .map(|w| &e.worlds[usize::from(w)])
        {
            for &g in &self.goods {
                sum += u64::from(world.price[g]) * 100 / u64::from(bases[g].max(1));
                n += 1;
            }
        }
        self.days[at_war] += 1;
        self.price_sum[at_war] += sum / n.max(1);
    }

    /// Pirate clans alive on an average day watched, in tenths.
    #[must_use]
    pub fn clans_mean_x10(&self) -> u64 {
        let days = self.days[0] + self.days[1];
        self.clan_days * 10 / days.max(1)
    }

    /// War-day prices as % of peace-day prices (0 without both).
    #[must_use]
    pub fn price_pct(&self) -> u64 {
        if self.days[0] == 0 || self.days[1] == 0 {
            return 0;
        }
        let peace = self.price_sum[0] / self.days[0];
        let war = self.price_sum[1] / self.days[1];
        war * 100 / peace.max(1)
    }
}

impl FactionRow {
    /// The faction outcomes of `sim` as it stands.
    #[must_use]
    pub fn of(sim: &Sim, watch: &WarWatch) -> Self {
        let control = sim.control();
        let n = (control.len() as u64).max(1);
        let held = |f: usize| control.iter().filter(|&&c| usize::from(c) == f).count() as u64;
        let counts: Vec<u64> = (0..sim.factions().len()).map(held).collect();
        let free = control.iter().filter(|&&c| c == INDEPENDENT).count() as u64;
        Self {
            largest_pct: counts.iter().max().copied().unwrap_or(0) * 100 / n,
            smallest_worlds: counts.iter().min().copied().unwrap_or(0),
            independent_pct: free * 100 / n,
            changed_hands: count(sim, CHANGED_HANDS),
            signed: count(sim, SIGNED),
            lapsed: count(sim, LAPSED),
            broken: count(sim, BROKEN),
            successions: count(sim, SUCCEEDED),
            wars: count(sim, WARS),
            battles: count(sim, BATTLES),
            ships_lost: count(sim, SHIPS_LOST),
            longest_war_days: watch.longest,
            war_price_pct: watch.price_pct(),
            raids: count(sim, RAIDED),
            raid_rate_x10: raid_rate_x10(sim),
            pirate_cells: sim.pirates().cells.len() as u64,
            pirate_gap_days: watch.today.saturating_sub(watch.pirates_seen),
            pirate_ships: u64::from(sim.pirates().ships()),
            traders_lost: count(sim, TRADERS_LOST),
            clans_mean_x10: watch.clans_mean_x10(),
            standing: standing(sim),
            worlds_refusing: sim.economy().reputation.worlds_refusing(),
            contracts: ContractCounts::of(&sim.economy().contracts.stats),
            crews: CrewCounts::of(&sim.economy().crews),
        }
    }

    /// The row's values for the seeds table, comma-separated, in the
    /// order of its header (largest_faction_pct to crews_gossip).
    #[must_use]
    pub fn csv_fields(&self) -> String {
        [
            self.largest_pct,
            self.smallest_worlds,
            self.independent_pct,
            self.changed_hands,
            self.signed,
            self.lapsed,
            self.broken,
            self.successions,
            self.wars,
            self.battles,
            self.ships_lost,
            u64::from(self.longest_war_days),
            self.war_price_pct,
            self.raids,
            self.raid_rate_x10,
            self.pirate_cells,
            self.pirate_ships,
            u64::from(self.pirate_gap_days),
            self.traders_lost,
            self.clans_mean_x10,
            self.standing.honoured_pm,
            self.standing.welcome_pm,
            self.standing.hostile_pm,
            self.worlds_refusing,
        ]
        .iter()
        .chain(&self.deed_fields())
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",")
    }

    /// The contract and crew fields, in the order of the header.
    fn deed_fields(&self) -> [u64; 12] {
        [
            self.contracts.posted,
            self.contracts.taken,
            self.contracts.done,
            self.contracts.failed,
            self.contracts.caught,
            self.contracts.rescued,
            self.crews.records,
            self.crews.opinions_x10,
            self.crews.liked_pm,
            self.crews.hostile_pm,
            self.crews.witnessed,
            self.crews.gossip,
        ]
    }

    /// Which faction criteria the run breaks.
    #[must_use]
    pub fn failures(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.largest_pct > LARGEST_MAX_PCT {
            out.push(format!(
                "a faction holds {}% of worlds (most {LARGEST_MAX_PCT}%)",
                self.largest_pct
            ));
        }
        if self.independent_pct < INDEPENDENT_MIN_PCT {
            out.push(format!(
                "{}% of worlds independent (least {INDEPENDENT_MIN_PCT}%)",
                self.independent_pct
            ));
        }
        if self.signed < PACTS_MIN {
            out.push("no pacts signed".to_owned());
        }
        if self.pirate_gap_days > PIRATE_GAP_MAX_DAYS {
            out.push(format!(
                "pirates died out ({} days without a cell; most {PIRATE_GAP_MAX_DAYS})",
                self.pirate_gap_days
            ));
        }
        if self.raid_rate_x10 > RAIDS_MAX_X10 {
            out.push(format!(
                "pirates raid each trade ship {}.{} times a year (most {}.{})",
                self.raid_rate_x10 / 10,
                self.raid_rate_x10 % 10,
                RAIDS_MAX_X10 / 10,
                RAIDS_MAX_X10 % 10
            ));
        }
        out
    }
}

/// Events of every kind in `codes` over the whole run.
pub fn count_all(sim: &Sim, codes: &[u64]) -> u64 {
    codes.iter().map(|&c| count(sim, c)).sum()
}

/// Raids per trade ship per year so far, in tenths.
fn raid_rate_x10(sim: &Sim) -> u64 {
    let ship_years = sim.economy().traders.len() as u64 * u64::from(sim.economy().day) / 365;
    (count(sim, RAIDED) * 10)
        .checked_div(ship_years)
        .unwrap_or(0)
}

/// Events of kind `code` over the whole run (compacted and recent).
fn count(sim: &Sim, code: u64) -> u64 {
    let old: u64 = sim
        .history()
        .decades
        .iter()
        .flat_map(|d| d.counts.iter())
        .filter(|(c, _)| *c == code)
        .map(|(_, n)| n)
        .sum();
    let recent = sim
        .log()
        .since(EventId(0))
        .iter()
        .filter(|e| e.kind.code() == code)
        .count();
    old + recent as u64
}

/// How the factions' standing with the crews flying now is spread.
fn standing(sim: &Sim) -> Standing {
    let e = sim.economy();
    let mut crews: Vec<u32> = e.traders.iter().map(|t| t.crew).collect();
    crews.sort_unstable();
    let pairs = crews.len() as u64 * sim.factions().len() as u64;
    Standing::of(&e.reputation.faction_tier_counts(&crews), pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_of_spreads_counts_per_mille() {
        let s = Standing::of(&[1, 1, 2, 0, 10, 3, 1], 100);
        assert_eq!(
            s,
            Standing {
                honoured_pm: 40,
                welcome_pm: 100,
                hostile_pm: 40,
            }
        );
    }

    #[test]
    fn contract_counts_of_sums_every_kind() {
        let s = sim_core::contracts::ContractStats {
            posted: [4, 3, 2, 1],
            taken: [2, 1, 1, 1],
            done: [1, 1, 0, 1],
            failed: [1, 0, 1, 0],
            lapsed: [2, 2, 1, 0],
            caught: 1,
            paid: 900,
            stranded: 2,
            rescued: 1,
        };
        let c = ContractCounts::of(&s);
        assert_eq!((c.posted, c.taken, c.done, c.failed), (10, 5, 3, 2));
        assert_eq!((c.caught, c.rescued), (1, 1));
    }

    #[test]
    fn standing_of_no_pairs_is_zero() {
        assert_eq!(Standing::of(&[0; 7], 0), Standing::default());
    }

    fn row() -> FactionRow {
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
    fn failures_healthy_run_passes() {
        assert!(row().failures().is_empty());
    }

    #[test]
    fn failures_name_each_broken_criterion() {
        let r = FactionRow {
            largest_pct: LARGEST_MAX_PCT + 1,
            independent_pct: INDEPENDENT_MIN_PCT - 1,
            signed: 0,
            pirate_gap_days: PIRATE_GAP_MAX_DAYS + 1,
            raid_rate_x10: RAIDS_MAX_X10 + 1,
            ..row()
        };
        assert_eq!(r.failures().len(), 5);
    }

    #[test]
    fn failures_no_cells_at_the_end_but_one_recently_passes() {
        let r = FactionRow {
            pirate_cells: 0,
            pirate_gap_days: PIRATE_GAP_MAX_DAYS,
            ..row()
        };
        assert!(r.failures().is_empty(), "{:?}", r.failures());
    }

    #[test]
    fn failures_pirates_gone_too_long_fails() {
        let r = FactionRow {
            pirate_cells: 0,
            pirate_gap_days: PIRATE_GAP_MAX_DAYS + 1,
            ..row()
        };
        assert_eq!(r.failures().len(), 1);
    }

    #[test]
    fn failures_raid_rate_at_limit_passes() {
        let r = FactionRow {
            raid_rate_x10: RAIDS_MAX_X10,
            ..row()
        };
        assert!(r.failures().is_empty(), "{:?}", r.failures());
    }

    #[test]
    fn fallen_majors_are_judged_across_seeds() {
        let fallen = FactionRow {
            smallest_worlds: 0,
            ..row()
        };
        assert!(fallen.failures().is_empty(), "one seed's fall is allowed");
        let mut rows = vec![row(); 85];
        rows.extend(vec![fallen; 15]);
        assert!(galaxy_failures(&rows).is_empty());
        rows.extend(vec![fallen; 2]);
        assert_eq!(galaxy_failures(&rows).len(), 1, "17 of 102 is over 15%");
    }

    #[test]
    fn of_a_new_sim_has_homes_held_and_no_events() {
        let c = sim_data::Content::embedded().expect("content");
        let sim = Sim::new(sim_core::GenConfig::with_seed(1), &c).expect("sim");
        let r = FactionRow::of(&sim, &WarWatch::new(&c));
        assert!(r.smallest_worlds > 0 && r.independent_pct > 0);
        assert_eq!(r.changed_hands + r.signed + r.successions + r.wars, 0);
        assert_eq!(r.war_price_pct, 0);
    }
}
