//! Test levers (DESIGN.md §1 pillar 7): dev-only start conditions that push
//! the galaxy somewhere it rarely goes on its own, so the sweep can check
//! that it recovers. The hegemon lever hands one faction most of the
//! worlds, a large treasury and a full navy; the fall lever leaves one
//! without a world, to test fates (`Sim::apply_lever`). A lever changes only where a run starts, never a rule,
//! and is not part of the seed. Used by `headless-runner sweep --lever`.

use sim_data::factions::FactionTuning;

use crate::economy::Economy;
use crate::factions::{self, Faction, INDEPENDENT};
use crate::galaxy::Galaxy;

/// The forced hegemon takes worlds until it holds this % of all worlds.
pub const HEGEMON_WORLDS_PCT: usize = 60;
/// Credits the forced hegemon starts with (it builds fleets from them).
pub const HEGEMON_TREASURY: u64 = 20_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lever {
    /// Faction `faction` starts as the galaxy's dominant power.
    Hegemon { faction: u8 },
    /// Faction `faction` starts with no world (its fate follows).
    Fall { faction: u8 },
}

/// Why a lever could not be applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeverError {
    /// Levers set where a run starts; this one has already begun.
    NotAtStart,
    UnknownFaction(u8),
}

impl std::fmt::Display for LeverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAtStart => write!(f, "a lever can only be applied on day 0"),
            Self::UnknownFaction(i) => write!(f, "no faction {i}"),
        }
    }
}

/// Gives faction `f` the worlds nearest its hub outside the other
/// factions' home regions, at home-region influence, until it holds
/// `HEGEMON_WORLDS_PCT` % of all worlds, and a large treasury.
pub fn make_hegemon(
    (galaxy, economy): (&Galaxy, &mut Economy),
    factions: &mut [Faction],
    f: u8,
    t: &FactionTuning,
) {
    let cores = factions::cores(galaxy, factions);
    let me = usize::from(f);
    let hub = factions[me].hub;
    let want = galaxy.worlds.len() * HEGEMON_WORLDS_PCT / 100;
    let held = cores.iter().filter(|&&c| c == f).count();
    let mut free: Vec<usize> = (0..galaxy.worlds.len())
        .filter(|&w| cores[w] == INDEPENDENT)
        .collect();
    let systems = economy.world_systems().to_vec();
    free.sort_by_key(|&w| (economy.routes().hours(hub, systems[w]), w));
    let start = u16::try_from(t.influence.home_start).unwrap_or(u16::MAX);
    for &w in free.iter().take(want.saturating_sub(held)) {
        let inf = &mut economy.worlds[w].influence;
        inf.iter_mut().for_each(|i| *i = 0);
        inf[me] = start;
    }
    factions[me].treasury += HEGEMON_TREASURY;
}

/// Faction `f` loses its influence everywhere.
pub fn dispossess(economy: &mut Economy, f: u8) {
    for w in &mut economy.worlds {
        if let Some(i) = w.influence.get_mut(usize::from(f)) {
            *i = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use sim_data::Content;

    use super::*;

    #[test]
    fn make_hegemon_takes_the_share_of_worlds_and_spares_other_homes() {
        let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let g = Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
        let mut e = Economy::new(&g, &c, 1);
        let mut fs = factions::place(&g, &c, 1);
        let t = c.faction_tuning;
        factions::claim_homes(&g, &mut e, &fs, &t);
        let before: Vec<Vec<u16>> = e.worlds.iter().map(|w| w.influence.clone()).collect();
        let treasury = fs[0].treasury;
        make_hegemon((&g, &mut e), &mut fs, 0, &t);
        let control: Vec<u8> = e
            .worlds
            .iter()
            .map(|w| factions::controller(&w.influence, &t))
            .collect();
        let held = control.iter().filter(|&&c| c == 0).count();
        assert_eq!(held, g.worlds.len() * HEGEMON_WORLDS_PCT / 100);
        let cores = factions::cores(&g, &fs);
        for (w, &core) in cores.iter().enumerate() {
            if core != INDEPENDENT && core != 0 {
                assert_eq!(e.worlds[w].influence, before[w], "home world {w} kept");
            }
        }
        assert_eq!(fs[0].treasury, treasury + HEGEMON_TREASURY);
    }
}
