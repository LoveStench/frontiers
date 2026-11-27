//! Fleet supply: each day a fleet uses its ships' supplies; when it is
//! short of full it buys from worlds its owner holds within
//! `supply_reach_hours` (nearest first, along lanes no enemy fleet blocks).
//! Out of any supply, it loses a ship every `starve_days`.

use super::Military;

/// Whether an enemy of `owner` sits at `system` (supply cannot pass).
pub type Blocked<'a> = &'a dyn Fn(u8, u16) -> bool;
/// Whether `owner` is at war.
pub type AtWar<'a> = &'a dyn Fn(u8) -> bool;

/// Share of a ship's structure and systems repaired each day it can be
/// supplied (in port, so to speak).
const REFIT_SHARE: f64 = 0.1;
use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::Faction;

impl Military {
    /// One day of supply for every fleet. `blocked(owner, system)` says
    /// whether an enemy of `owner` sits there (supply cannot pass);
    /// `at_war(owner)` whether it is at war (fleets use munitions only
    /// then).
    pub fn supply_day(
        &mut self,
        economy: &mut Economy,
        (factions, control): (&mut [Faction], &[u8]),
        (blocked, at_war): (Blocked, AtWar),
        events: &mut Vec<EventKind>,
    ) {
        for f in 0..self.fleets.len() {
            let mut need = self.daily_need(f);
            if !at_war(self.fleets[f].owner) {
                need.retain(|&(g, _)| g != self.munitions);
            }
            self.use_supplies(f, &need);
            self.resupply(f, &need, economy, (factions, control), blocked);
            self.starve(f, &need, events);
        }
        self.fleets.retain(|f| !f.ships.is_empty());
    }

    /// Takes one day's supplies; with any good short, the fleet goes hungry.
    fn use_supplies(&mut self, f: usize, need: &[(u8, u32)]) {
        let fleet = &mut self.fleets[f];
        let mut short = false;
        for &(g, units) in need {
            match fleet.stores.iter_mut().find(|(k, _)| *k == g) {
                Some((_, have)) if *have >= units => *have -= units,
                Some((_, have)) => {
                    *have = 0;
                    short = true;
                }
                None => short = true,
            }
        }
        fleet.hungry_days = if short { fleet.hungry_days + 1 } else { 0 };
    }

    /// Tops fleet `f` up towards `supply_days` from its owner's worlds in
    /// reach (nearest first), paying from the owner's treasury.
    fn resupply(
        &mut self,
        f: usize,
        need: &[(u8, u32)],
        economy: &mut Economy,
        (factions, control): (&mut [Faction], &[u8]),
        blocked: &dyn Fn(u8, u16) -> bool,
    ) {
        let (owner, Some(at)) = (self.fleets[f].owner, self.fleets[f].system()) else {
            return;
        };
        if self.ready(f, need) {
            return;
        }
        let reach = self.tuning.supply_reach_hours;
        let sources = supply_worlds(economy, control, owner, at, reach, blocked);
        let Some(faction) = factions.get_mut(usize::from(owner)) else {
            return;
        };
        if !sources.is_empty() {
            for ship in &mut self.fleets[f].ships {
                ship.ship.refit(REFIT_SHARE);
            }
        }
        let full = self.tuning.supply_days;
        for &(g, per_day) in need {
            let fleet = &mut self.fleets[f];
            let have = fleet
                .stores
                .iter()
                .find(|(k, _)| *k == g)
                .map_or(0, |s| s.1);
            let mut missing = u64::from((per_day * full).saturating_sub(have));
            for &w in &sources {
                if missing == 0 {
                    break;
                }
                let (units, paid) =
                    economy.sell_surplus(w, usize::from(g), missing, faction.spendable());
                faction.treasury -= paid;
                missing -= units;
                add_store(&mut fleet.stores, g, u32::try_from(units).unwrap_or(0));
            }
        }
    }

    /// Whether fleet `f` is fully stocked and undamaged (nothing to buy or
    /// mend).
    fn ready(&self, f: usize, need: &[(u8, u32)]) -> bool {
        let fleet = &self.fleets[f];
        let full = self.tuning.supply_days;
        let stocked = need.iter().all(|&(g, per_day)| {
            let have = fleet
                .stores
                .iter()
                .find(|(k, _)| *k == g)
                .map_or(0, |s| s.1);
            have >= per_day * full
        });
        stocked && fleet.ships.iter().all(|s| s.ship.hull_fraction() >= 1.0)
    }

    /// A fleet hungry for a multiple of `starve_days` loses its last ship.
    fn starve(&mut self, f: usize, need: &[(u8, u32)], events: &mut Vec<EventKind>) {
        let starve = self.tuning.starve_days.max(1);
        let fleet = &mut self.fleets[f];
        if need.is_empty() || fleet.hungry_days == 0 || !fleet.hungry_days.is_multiple_of(starve) {
            return;
        }
        if let Some(lost) = fleet.ships.pop() {
            events.push(EventKind::ShipLost {
                owner: fleet.owner,
                class: lost.class,
                starved: true,
            });
        }
    }
}

/// Worlds `owner` controls within `reach` hours of `at`, nearest first,
/// whose route does not pass a system an enemy blocks.
fn supply_worlds(
    economy: &Economy,
    control: &[u8],
    owner: u8,
    at: u16,
    reach: u32,
    blocked: &dyn Fn(u8, u16) -> bool,
) -> Vec<usize> {
    let routes = economy.routes();
    let systems = economy.world_systems();
    let mut out: Vec<(u32, usize)> = (0..control.len())
        .filter(|&w| control[w] == owner)
        .filter_map(|w| {
            let hours = routes.hours(at, systems[w]);
            if hours > reach || blocked(owner, at) {
                return None;
            }
            let path = routes.path(at, systems[w]);
            path.iter()
                .all(|&s| !blocked(owner, s))
                .then_some((hours, w))
        })
        .collect();
    out.sort_unstable();
    out.into_iter().map(|(_, w)| w).collect()
}

fn add_store(stores: &mut Vec<(u8, u32)>, g: u8, units: u32) {
    match stores.iter_mut().find(|(k, _)| *k == g) {
        Some((_, have)) => *have += units,
        None => {
            stores.push((g, units));
            stores.sort_unstable();
        }
    }
}
