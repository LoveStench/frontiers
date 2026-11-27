//! A faction's beliefs (DESIGN.md §5c, §5d, §7b "Information & beliefs"):
//! the newest sighting it has of each world, carried to its hub by ships,
//! and the news it has heard from those sightings. Every fact keeps the day
//! it was seen, so beliefs age; nothing here is ground truth.

use serde::{Deserialize, Serialize};

use crate::observe::Sighting;

/// News items kept per faction (oldest dropped first).
pub const HEARD_CAP: usize = 64;

/// One piece of news a faction has heard: a shortage starting or ending at
/// a world, as of the day it was seen there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
    pub world: u16,
    pub good: u8,
    /// True when the shortage had begun; false when it had ended.
    pub began: bool,
    /// The day the world was seen in that state.
    pub seen_day: u32,
    /// The day the news reached the faction.
    pub learned_day: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beliefs {
    /// The newest sighting of each world, by world index.
    pub worlds: Vec<Option<Sighting>>,
    /// News heard, oldest first.
    pub heard: Vec<Heard>,
}

impl Beliefs {
    /// Knows nothing about any of `worlds` worlds.
    #[must_use]
    pub fn new(worlds: usize) -> Self {
        Self {
            worlds: vec![None; worlds],
            heard: Vec::new(),
        }
    }

    /// Takes in a sighting if it is newer than what is believed (an equally
    /// old one is ignored, so the first report of a day stands). A change in
    /// the world's shortages since the last sighting becomes news. Returns
    /// whether anything was learned.
    pub fn learn(&mut self, s: &Sighting, today: u32) -> bool {
        let Some(slot) = self.worlds.get_mut(usize::from(s.world)) else {
            return false;
        };
        let before = match slot {
            Some(old) if old.day >= s.day => return false,
            Some(old) => Some(old.short),
            None => None,
        };
        match slot {
            Some(old) => old.copy_from(s),
            None => *slot = Some(s.clone()),
        }
        if let Some(before) = before {
            self.hear_changes(s, before, today);
        }
        true
    }

    /// Takes in every sighting in `sightings`; returns how many were new.
    pub fn learn_all(&mut self, sightings: &[Sighting], today: u32) -> usize {
        sightings.iter().filter(|s| self.learn(s, today)).count()
    }

    fn hear_changes(&mut self, s: &Sighting, before: u32, today: u32) {
        let changed = before ^ s.short;
        for g in (0..32u8).filter(|g| changed >> g & 1 == 1) {
            if self.heard.len() == HEARD_CAP {
                self.heard.remove(0);
            }
            self.heard.push(Heard {
                world: s.world,
                good: g,
                began: s.short >> g & 1 == 1,
                seen_day: s.day,
                learned_day: today,
            });
        }
    }

    /// How old the belief about `world` is on `today`, in days (`None` if
    /// nothing is known).
    #[must_use]
    pub fn age(&self, world: u16, today: u32) -> Option<u32> {
        let s = self.worlds.get(usize::from(world))?.as_ref()?;
        Some(today.saturating_sub(s.day))
    }
}

#[cfg(test)]
mod tests;
