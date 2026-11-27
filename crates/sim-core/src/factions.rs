//! Factions (DESIGN.md §7, §7b). Stage 8a: the majors as belief holders
//! with a hub. Ships that dock at a hub hand over the sightings they carry,
//! and the news is then known faction-wide (§5c); a faction also watches
//! the markets of its own hub system each day. Decisions come in 8b.

use serde::{Deserialize, Serialize};
use sim_beliefs::belief::Beliefs;
use sim_beliefs::observe::{LocalMarket, Sighting, remember};
use sim_data::Content;

use crate::galaxy::Galaxy;
use crate::hash::StateHasher;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction {
    pub id: String,
    pub name: String,
    /// Its home region.
    pub region: u16,
    /// The system its news hub is in (its home region's capital).
    pub hub: u16,
    pub beliefs: Beliefs,
}

/// Places each faction in `content` on the next unused region of its home
/// role (factions in id order, regions in index order). A faction with no
/// such region left is not placed.
#[must_use]
pub fn place(galaxy: &Galaxy, content: &Content) -> Vec<Faction> {
    let mut used = vec![false; galaxy.regions.len()];
    let mut out = Vec::new();
    for (id, def) in &content.factions {
        let free = (0..galaxy.regions.len())
            .find(|&r| !used[r] && galaxy.regions[r].role.name() == def.home);
        let Some(r) = free else {
            continue;
        };
        used[r] = true;
        out.push(Faction {
            id: id.clone(),
            name: def.name.clone(),
            region: u16::try_from(r).unwrap_or(u16::MAX),
            hub: galaxy.regions[r].capital,
            beliefs: Beliefs::new(galaxy.worlds.len()),
        });
    }
    out
}

/// A ship docked at `system` carrying `memory`: every faction whose hub is
/// there learns what it is carrying.
pub fn deliver(factions: &mut [Faction], system: u16, memory: &[Sighting], today: u32) {
    for f in factions.iter_mut().filter(|f| f.hub == system) {
        f.beliefs.learn_all(memory, today);
    }
}

/// A faction sees its own hub system's markets for itself every day.
pub fn watch_hub(faction: &mut Faction, local: &[LocalMarket], today: u32) {
    let mut seen = Vec::with_capacity(local.len());
    remember(&mut seen, faction.hub, today, local, u32::MAX);
    faction.beliefs.learn_all(&seen, today);
}

impl Faction {
    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_bytes(self.id.as_bytes());
        h.write_u64(u64::from(self.region) << 16 | u64::from(self.hub));
        for s in self.beliefs.worlds.iter().flatten() {
            h.write_u64(u64::from(s.world) << 32 | u64::from(s.day));
            h.write_u64(u64::from(s.short));
        }
        h.write_u64(self.beliefs.heard.len() as u64);
    }
}

#[cfg(test)]
mod tests;
