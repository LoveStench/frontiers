//! Wars between factions (DESIGN.md §7b war; Stage 8c). A war is declared
//! by one faction on another and ends in a peace both accept; each side's
//! weariness grows with every day and every ship lost, and a truce follows
//! peace. Battles (`battle`) are pairings of Stage 3 duels; a fleet holding
//! orbit over enemy worlds wins influence there (`occupation`); an enemy
//! fleet blocks supply through its system.

use serde::{Deserialize, Serialize};
use sim_data::factions::WarTuning;

use crate::event::EventKind;
use crate::hash::StateHasher;

pub mod battle;
pub mod occupation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    /// The two sides (a < b) and the day it began.
    pub a: u8,
    pub b: u8,
    pub since: u32,
    /// Each side's weariness (a's, then b's).
    pub weariness: [u32; 2],
}

impl War {
    fn side(&self, f: u8) -> Option<usize> {
        if f == self.a {
            Some(0)
        } else if f == self.b {
            Some(1)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wars {
    pub wars: Vec<War>,
    /// (a, b, until day): no new war between them before then.
    pub truces: Vec<(u8, u8, u32)>,
    /// Duels fought so far (each gets its own random stream).
    pub duels: u64,
}

fn pair(x: u8, y: u8) -> (u8, u8) {
    (x.min(y), x.max(y))
}

impl Wars {
    /// The war between `x` and `y`, if any.
    #[must_use]
    pub fn between(&self, x: u8, y: u8) -> Option<&War> {
        let (a, b) = pair(x, y);
        self.wars.iter().find(|w| w.a == a && w.b == b)
    }

    #[must_use]
    pub fn at_war(&self, x: u8, y: u8) -> bool {
        self.between(x, y).is_some()
    }

    /// Faction `f`'s weariness in its war with `enemy` (0 if none).
    #[must_use]
    pub fn weariness(&self, f: u8, enemy: u8) -> u32 {
        self.between(f, enemy)
            .and_then(|w| w.side(f).map(|s| w.weariness[s]))
            .unwrap_or(0)
    }

    /// Whether `x` and `y` are in a truce on `today`.
    #[must_use]
    pub fn in_truce(&self, x: u8, y: u8, today: u32) -> bool {
        let (a, b) = pair(x, y);
        self.truces
            .iter()
            .any(|t| t.0 == a && t.1 == b && t.2 > today)
    }

    /// `by` declares war on `on`, unless they are at war or in a truce.
    pub fn declare(&mut self, by: u8, on: u8, today: u32) -> Option<EventKind> {
        if by == on || self.at_war(by, on) || self.in_truce(by, on, today) {
            return None;
        }
        let (a, b) = pair(by, on);
        self.wars.push(War {
            a,
            b,
            since: today,
            weariness: [0, 0],
        });
        Some(EventKind::WarDeclared { by, on })
    }

    /// `x` and `y` make peace; a truce follows.
    pub fn make_peace(&mut self, x: u8, y: u8, today: u32, t: &WarTuning) -> Option<EventKind> {
        let (a, b) = pair(x, y);
        let i = self.wars.iter().position(|w| w.a == a && w.b == b)?;
        let war = self.wars.remove(i);
        self.truces
            .retain(|t| !(t.0 == a && t.1 == b) && t.2 > today);
        self.truces.push((a, b, today + t.truce_days));
        Some(EventKind::PeaceMade {
            a,
            b,
            days: today.saturating_sub(war.since),
        })
    }

    /// A day passes: every side grows a little wearier.
    pub fn daily(&mut self) {
        for w in &mut self.wars {
            w.weariness[0] += 1;
            w.weariness[1] += 1;
        }
    }

    /// Faction `f` lost `ships` ships in its wars: each war it is in
    /// weighs on it.
    pub fn losses(&mut self, f: u8, ships: u32, t: &WarTuning) {
        for w in &mut self.wars {
            if let Some(s) = w.side(f) {
                w.weariness[s] += ships * t.loss_weariness;
            }
        }
    }

    /// Faction `f`'s enemies.
    #[must_use]
    pub fn enemies_of(&self, f: u8) -> Vec<u8> {
        self.wars
            .iter()
            .filter_map(|w| match w.side(f) {
                Some(0) => Some(w.b),
                Some(_) => Some(w.a),
                None => None,
            })
            .collect()
    }

    /// Faction `f` is no more: its wars and truces end.
    pub fn forget(&mut self, f: u8) {
        self.wars.retain(|w| w.a != f && w.b != f);
        self.truces.retain(|t| t.0 != f && t.1 != f);
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(self.duels);
        for w in &self.wars {
            h.write_u64(u64::from(w.a) << 40 | u64::from(w.b) << 32 | u64::from(w.since));
            h.write_u64(u64::from(w.weariness[0]) << 32 | u64::from(w.weariness[1]));
        }
        for t in &self.truces {
            h.write_u64(u64::from(t.0) << 40 | u64::from(t.1) << 32 | u64::from(t.2));
        }
    }
}

#[cfg(test)]
mod tests;
