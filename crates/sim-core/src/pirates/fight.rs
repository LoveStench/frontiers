//! Pirate fights (DESIGN.md §7b): clans that meet fight and the winner
//! absorbs the loser; a faction's fleet that finds a clan fights it, and
//! one that finds its haven sacks it. Every fight is pairs of ordinary duels
//! between the real ships, as in a faction battle (`war::battle`).

use super::{Ground, Pirates, settle};
use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::Faction;
use crate::fleets::{FleetShip, Military};
use crate::war::battle;

impl Pirates {
    /// Clans lying in wait in the same system: one that avoids fights
    /// slips away, the others fight and the winner absorbs the loser.
    pub(super) fn meet(&mut self, g: &Ground, m: &Military, events: &mut Vec<EventKind>) {
        let today = g.economy.day;
        let mut a = 0;
        while a < self.cells.len() {
            let system = self.cells[a].system;
            let other = (a + 1..self.cells.len()).find(|&b| self.cells[b].system == system);
            let Some(b) = other else {
                a += 1;
                continue;
            };
            if let Some(shy) = [b, a].into_iter().find(|&c| self.shy(c)) {
                self.cells[shy].system = self.cells[shy].haven_system;
                self.cells[shy].move_day = today + 1;
                if self.cells[shy].system == system {
                    a += 1;
                }
                continue;
            }
            self.clan_fight((a, b), m, events);
        }
    }

    /// Whether clan `c` avoids fights.
    fn shy(&self, c: usize) -> bool {
        self.temper(c).is_some_and(|t| t.avoids_fights)
    }

    /// Clans `a` and `b` fight; the stronger survivor absorbs what is left
    /// of the other (the first on a tie), up to `ships_max`.
    fn clan_fight(&mut self, (a, b): (usize, usize), m: &Military, events: &mut Vec<EventKind>) {
        let mut left = std::mem::take(&mut self.cells[a].ships);
        let mut right = std::mem::take(&mut self.cells[b].ships);
        let stream = (&mut self.duels, self.seed);
        battle::clash(&mut left, &mut right, m, stream, battle::ROUNDS);
        let (winner, loser) = if power(&left, m) >= power(&right, m) {
            (a, b)
        } else {
            (b, a)
        };
        left.append(&mut right);
        left.truncate(usize::try_from(self.tuning.ships_max).unwrap_or(usize::MAX));
        self.cells[winner].ships = left;
        let gone = self.cells.remove(loser);
        // Removing a clan before the winner moves the winner down one.
        let at = if loser < winner { winner - 1 } else { winner };
        self.cells[at].credits += gone.credits;
        events.push(EventKind::ClanAbsorbed {
            winner: self.cells[at].id,
            loser: gone.id,
        });
    }

    /// Faction fleets fight the clans they find, and sack the havens they
    /// know of, where they are.
    pub fn hunted(
        &mut self,
        (factions, m): (&mut [Faction], &mut Military),
        (economy, control): (&Economy, &[u8]),
        events: &mut Vec<EventKind>,
    ) {
        let mut c = 0;
        while c < self.cells.len() {
            self.caught(c, (factions, m), economy.day, events);
            if !self.cells[c].ships.is_empty() {
                self.sacked(c, (factions, m), (economy, control), events);
            }
            c += 1;
        }
        self.bury(events);
        m.fleets.retain(|f| !f.ships.is_empty());
        self.seen_empty(factions, m);
    }

    /// A fleet at a system its faction believes holds a haven, where no
    /// clan has its haven any more (it died, was absorbed or moved), sees
    /// that and forgets it, so hunters stop guarding empty havens.
    pub(super) fn seen_empty(&self, factions: &mut [Faction], m: &Military) {
        for fleet in &m.fleets {
            let (Some(system), Some(f)) =
                (fleet.system(), factions.get_mut(usize::from(fleet.owner)))
            else {
                continue;
            };
            let believed = f.beliefs.havens.contains(&system);
            if believed && !self.cells.iter().any(|c| c.haven_system == system) {
                f.beliefs.forget_haven(system);
            }
        }
    }

    /// The first faction with a fleet in `system`.
    fn hunter(m: &Military, system: u16) -> Option<u8> {
        let here = m.fleets.iter().filter(|f| f.system() == Some(system));
        here.filter(|f| !f.ships.is_empty()).map(|f| f.owner).min()
    }

    /// A fleet where clan `c` lies in wait fights it, if it can catch it.
    /// Survivors flee to their haven, and the faction learns where that is.
    fn caught(
        &mut self,
        c: usize,
        (factions, m): (&mut [Faction], &mut Military),
        today: u32,
        events: &mut Vec<EventKind>,
    ) {
        let system = self.cells[c].system;
        let Some(owner) = Self::hunter(m, system) else {
            return;
        };
        let home = self.cells[c].haven_system == system;
        let knows = factions
            .get(usize::from(owner))
            .is_some_and(|f| f.beliefs.havens.contains(&system));
        // A haven its faction knows of is sacked instead (`sacked`).
        if home && knows {
            return;
        }
        let Some(rounds) = self.engagement(c, (owner, system), m) else {
            if !home {
                self.flee(c, today);
            }
            return;
        };
        let lost = self.fight_fleets(c, (owner, system), m, rounds);
        self.flee(c, today);
        if lost[0] > 0
            && let Some(f) = factions.get_mut(usize::from(owner))
        {
            f.beliefs.learn_haven(self.cells[c].haven_system);
        }
        events.push(EventKind::PiratesFought {
            cell: self.cells[c].id,
            faction: owner,
            system,
            lost_cell: u8::try_from(lost[0]).unwrap_or(u8::MAX),
            lost_fleet: u8::try_from(lost[1]).unwrap_or(u8::MAX),
        });
    }

    /// How many rounds clan `c` fights faction `owner`'s fleets in
    /// `system`: to the end if at least as strong, one if caught running,
    /// none if it slips away.
    fn engagement(&mut self, c: usize, (owner, system): (u8, u16), m: &Military) -> Option<usize> {
        let fleets = m.fleets.iter().filter(|f| f.owner == owner);
        let theirs: u32 = fleets
            .filter(|f| f.system() == Some(system))
            .map(|f| power(&f.ships, m))
            .sum();
        if power(&self.cells[c].ships, m) >= theirs {
            return Some(battle::ROUNDS);
        }
        let caught = self.rng.below(100) < u64::from(self.tuning.caught_pct);
        caught.then_some(1)
    }

    /// Clan `c` runs home and lies low a while.
    fn flee(&mut self, c: usize, today: u32) {
        let cell = &mut self.cells[c];
        cell.system = cell.haven_system;
        cell.takings = 0;
        cell.move_day = today + self.tuning.stay_days;
    }

    /// A fleet at clan `c`'s haven, whose faction knows it is there, sacks
    /// it: half the clan's ships cover the escape of the rest (a lone ship
    /// just runs), and it loses its money and finds a new haven. A rearguard
    /// that beats the fleet saves the haven.
    fn sacked(
        &mut self,
        c: usize,
        (factions, m): (&mut [Faction], &mut Military),
        (economy, control): (&Economy, &[u8]),
        events: &mut Vec<EventKind>,
    ) {
        let haven = self.cells[c].haven_system;
        let Some(owner) = Self::hunter(m, haven) else {
            return;
        };
        let knows = factions
            .get(usize::from(owner))
            .is_some_and(|f| f.beliefs.havens.contains(&haven));
        if !knows {
            return;
        }
        let Some(next) = self.find_haven(economy, control) else {
            return;
        };
        let half = self.cells[c].ships.len().div_ceil(2);
        let rear = self.cells[c].ships.len() - half;
        let escaped = self.cells[c].ships.split_off(rear);
        self.fight_fleets(c, (owner, haven), m, battle::ROUNDS);
        let beaten = Self::hunter(m, haven) == Some(owner);
        let reach = self.tuning.raid_reach_hours;
        let cell = &mut self.cells[c];
        if !beaten {
            cell.ships.extend(escaped);
            return;
        }
        if let Some(f) = factions.get_mut(usize::from(owner)) {
            f.beliefs.forget_haven(haven);
        }
        cell.ships = escaped;
        cell.credits = 0;
        cell.hungry_days = 0;
        settle(cell, next, reach, economy);
        cell.move_day = economy.day + self.tuning.stay_days;
        events.push(EventKind::ClanScattered {
            cell: cell.id,
            faction: owner,
            haven: next,
        });
    }

    /// Clan `c` against faction `owner`'s fleets in `system`; returns
    /// the ships each lost.
    fn fight_fleets(
        &mut self,
        c: usize,
        (owner, system): (u8, u16),
        m: &mut Military,
        rounds: usize,
    ) -> [usize; 2] {
        let mut clan = std::mem::take(&mut self.cells[c].ships);
        let mut lost = [0, 0];
        for f in 0..m.fleets.len() {
            if m.fleets[f].owner != owner || m.fleets[f].system() != Some(system) {
                continue;
            }
            let mut fleet = std::mem::take(&mut m.fleets[f].ships);
            let stream = (&mut self.duels, self.seed);
            let [a, b] = battle::clash(&mut clan, &mut fleet, m, stream, rounds);
            m.fleets[f].ships = fleet;
            lost[0] += a;
            lost[1] += b;
        }
        self.cells[c].ships = clan;
        lost
    }
}

/// The class strength of `ships` together.
fn power(ships: &[FleetShip], m: &Military) -> u32 {
    ships
        .iter()
        .map(|s| {
            m.classes
                .get(usize::from(s.class))
                .map_or(0, |c| c.strength)
        })
        .sum()
}
