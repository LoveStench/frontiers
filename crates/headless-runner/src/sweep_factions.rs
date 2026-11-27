//! Faction outcomes of one seed's run, for the sweep (Stage 8b, DESIGN.md
//! §4): every faction survives, none holds most of the galaxy, some worlds
//! stay independent, and factions make pacts.

use sim_core::Sim;
use sim_core::event::EventId;
use sim_core::factions::INDEPENDENT;

/// No faction may hold more than this % of all worlds at the end.
pub const LARGEST_MAX_PCT: u64 = 60;
/// At least this % of worlds stay independent.
pub const INDEPENDENT_MIN_PCT: u64 = 5;
/// At least this many pacts are signed in the run.
pub const PACTS_MIN: u64 = 1;

/// Event codes (`EventKind::code`).
const CHANGED_HANDS: u64 = 44;
const SIGNED: u64 = 45;
const LAPSED: u64 = 47;
const BROKEN: u64 = 48;
const SUCCEEDED: u64 = 49;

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
}

impl FactionRow {
    /// The faction outcomes of `sim` as it stands.
    #[must_use]
    pub fn of(sim: &Sim) -> Self {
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
        }
    }

    /// Which faction criteria the run breaks.
    #[must_use]
    pub fn failures(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.smallest_worlds == 0 {
            out.push("a faction holds no worlds".to_owned());
        }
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
        out
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> FactionRow {
        FactionRow {
            largest_pct: 40,
            smallest_worlds: 10,
            independent_pct: 20,
            signed: 2,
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
            smallest_worlds: 0,
            independent_pct: INDEPENDENT_MIN_PCT - 1,
            signed: 0,
            ..row()
        };
        assert_eq!(r.failures().len(), 4);
    }

    #[test]
    fn of_a_new_sim_has_homes_held_and_no_events() {
        let c = sim_data::Content::embedded().expect("content");
        let sim = Sim::new(sim_core::GenConfig::with_seed(1), &c).expect("sim");
        let r = FactionRow::of(&sim);
        assert!(r.smallest_worlds > 0 && r.independent_pct > 0);
        assert_eq!(r.changed_hands + r.signed + r.successions, 0);
    }
}
