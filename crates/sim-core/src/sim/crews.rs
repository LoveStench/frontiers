//! Crews and pirates in the sim's hour (DESIGN.md §7b physical pirates,
//! §10b): where faction fleets keep pirates in check, lost crews starting
//! over at hubs, and crews hearing of pirates at hubs (news only).

use sim_beliefs::routes::NO_ROUTE;

use super::Sim;
use crate::economy::trader::Pilot;
use crate::event::EventKind;

impl Sim {
    /// Whether each system has a faction fleet in it.
    pub(super) fn patrolled(&self) -> Vec<bool> {
        let mut out = vec![false; self.galaxy.systems.len()];
        for f in self.military.fleets.iter().filter(|f| !f.ships.is_empty()) {
            if let Some(s) = f.system().and_then(|s| out.get_mut(usize::from(s))) {
                *s = true;
            }
        }
        out
    }

    /// Faction hubs still held by their faction (any world there), in
    /// faction order.
    fn held_hubs(&self) -> Vec<u16> {
        let systems = self.economy.world_systems();
        let holds = |f: usize, hub: u16| {
            (0..self.control.len()).any(|w| systems[w] == hub && usize::from(self.control[w]) == f)
        };
        let hubs = self.factions.iter().enumerate();
        hubs.filter(|&(f, faction)| holds(f, faction.hub))
            .map(|(_, faction)| faction.hub)
            .collect()
    }

    /// Lost crews due a restart start over at a hub: a new crew at a hub
    /// picked at random, a commanded trader's captain at the nearest one
    /// (§10b; no insurance or standing yet). With no hub held, where it
    /// was lost.
    pub(super) fn restart_crews(&mut self, hour: u64) {
        let due = self.economy.due_crews(hour);
        if due.is_empty() {
            return;
        }
        let hubs = self.held_hubs();
        for (i, lost_at) in due {
            let at = match self.economy.traders[i].pilot {
                Pilot::Planner => {
                    let n = hubs.len() as u64;
                    let k = self.economy.traders[i].rng.below(n.max(1));
                    hubs.get(usize::try_from(k).unwrap_or(0)).copied()
                }
                Pilot::Commands => self.nearest(lost_at, &hubs),
            };
            let system = at.unwrap_or(lost_at);
            self.economy.restart(i, system, hour);
            self.log_all(vec![EventKind::CrewRestarted {
                trader: u32::try_from(i).unwrap_or(u32::MAX),
                system,
            }]);
        }
    }

    /// The system of `among` nearest `from` by lane hours (the first on a
    /// tie), if any is reachable.
    fn nearest(&self, from: u16, among: &[u16]) -> Option<u16> {
        let routes = self.economy.routes();
        among
            .iter()
            .map(|&s| (routes.hours(from, s), s))
            .filter(|&(h, _)| h != NO_ROUTE)
            .min_by_key(|&(h, _)| h)
            .map(|(_, s)| s)
    }

    /// A crew docking at a faction hub hears of the raids reported there,
    /// and steers clear of those systems as if it had seen them itself.
    pub(super) fn hear_raids(&mut self, i: usize, system: u16) {
        let today = self.economy.day;
        let memory = self.economy.raid_memory_days;
        let heard: Vec<(u16, u32)> = self
            .factions
            .iter()
            .filter(|f| f.hub == system)
            .flat_map(|f| f.beliefs.raids.iter().copied())
            .filter(|&(_, day)| day + memory > today)
            .collect();
        let t = &mut self.economy.traders[i];
        for (s, day) in heard {
            t.hear_of_raid(s, today, day + memory);
        }
    }
}

#[cfg(test)]
mod tests;
