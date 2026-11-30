//! The galaxy (DESIGN.md §5, §14b): regions with roles, star systems joined
//! by lanes, chokepoints and worlds. Generated from the seed's config and the
//! content in `data/galaxy/`; nothing in it moves yet (the economy and
//! factions arrive in later stages).
//!
//! Generation (Draft 47): region centres are laid out around a central home
//! region; each region's systems are spread around its centre; lanes inside a
//! region form a relative neighbourhood graph plus short Gabriel edges;
//! regions are joined only through short chains of unclaimed corridor systems
//! (no-man's-land), which is where the chokepoints are measured. A try that breaks a §14b rule is rerolled from the same seed.

pub mod food;
pub mod gaps;
mod geom;
mod lanes;
mod layout;
mod names;
mod routes;
pub mod rules;
mod water;
mod worlds;

use serde::{Deserialize, Serialize};
use sim_data::Content;

use crate::config::GenConfig;
use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};

pub use geom::{Point, index, range};
pub use routes::{adjacency, travel_with_first_hop};
pub use rules::RuleCheck;

/// Stream subsystem tag for galaxy generation. Never reuse or renumber.
const SUBSYSTEM_GALAXY: u32 = 6;

/// What a region is for (§14b, §14c). Factions are placed into these in Stage 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionRole {
    /// A major power's home in the middle of the map.
    HomeCentral,
    /// A major power's home on the edge (two per galaxy, far apart).
    HomeEdge,
    /// The quiet border region the player starts in.
    Starter,
    /// Independent worlds.
    Independent,
}

impl RegionRole {
    #[must_use]
    pub fn is_home(self) -> bool {
        matches!(self, Self::HomeCentral | Self::HomeEdge)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::HomeCentral => "home_central",
            Self::HomeEdge => "home_edge",
            Self::Starter => "starter",
            Self::Independent => "independent",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub name: String,
    pub role: RegionRole,
    pub centre: Point,
    /// The system nearest the centre.
    pub capital: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct System {
    pub name: String,
    pub pos: Point,
    /// `None` for unclaimed (no-man's-land) systems.
    pub region: Option<u16>,
    pub chokepoint: bool,
}

/// A two-way lane between systems `a < b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lane {
    pub a: u16,
    pub b: u16,
    /// Travel time at base speed.
    pub hours: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub system: u16,
    pub name: String,
    /// Index into `Galaxy::world_types`.
    pub kind: u8,
}

/// The generated galaxy. Indices are positions in the vectors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Galaxy {
    pub regions: Vec<Region>,
    pub systems: Vec<System>,
    pub lanes: Vec<Lane>,
    pub worlds: Vec<World>,
    /// World type ids, in content order.
    pub world_types: Vec<String>,
    /// Region pairs joined by a corridor, `(a, b)` with `a < b`.
    pub borders: Vec<(u16, u16)>,
    /// Tries generation took (1 if the first try passed every rule).
    pub attempts: u32,
}

impl Galaxy {
    /// Which systems are chokepoints, by system.
    #[must_use]
    pub fn chokepoints(&self) -> Vec<bool> {
        self.systems.iter().map(|s| s.chokepoint).collect()
    }

    /// Generates the galaxy for a config. Each try that breaks a rule is
    /// rerolled from the same seed; after `max_attempts` the last try is kept
    /// (and its broken rules show in `check`).
    #[must_use]
    pub fn generate(config: &GenConfig, content: &Content) -> Self {
        let max = content.galaxy.generation.max_attempts.max(1);
        let mut attempt = 0;
        loop {
            let mut galaxy = Self::generate_once(config, content, attempt);
            galaxy.attempts = attempt + 1;
            attempt += 1;
            if attempt >= max || galaxy.passes(config, content) {
                return galaxy;
            }
        }
    }

    /// One try, without rerolls (the sweep uses it to tune first-try pass rates).
    #[must_use]
    pub fn generate_once(config: &GenConfig, content: &Content, attempt: u32) -> Self {
        let stream = |step: u64| {
            RngStream::derive(
                config.seed,
                StreamKey {
                    subsystem: SUBSYSTEM_GALAXY,
                    index: u64::from(attempt) << 8 | step,
                },
            )
        };
        let tuning = &content.galaxy.generation;
        let mut galaxy = layout::place(config, tuning, &mut stream(0));
        lanes::connect(&mut galaxy, tuning, &mut stream(1));
        routes::mark_chokepoints(&mut galaxy, tuning.rules.chokepoint_detour);
        worlds::populate(&mut galaxy, &content.galaxy, &mut stream(2));
        gaps::make_gaps(&mut galaxy, content, &mut stream(4));
        food::bring_food_near(&mut galaxy, content);
        water::bring_water_near(&mut galaxy, content);
        names::name_all(&mut galaxy, &content.galaxy.names, &mut stream(3));
        galaxy
    }

    /// The §14b rule checks for this galaxy.
    #[must_use]
    pub fn check(&self, config: &GenConfig, content: &Content) -> Vec<RuleCheck> {
        rules::check(self, config, content)
    }

    fn passes(&self, config: &GenConfig, content: &Content) -> bool {
        self.check(config, content).iter().all(|r| r.pass)
    }

    /// Lanes touching a system, as `(other system, hours)`.
    pub fn lanes_of(&self, system: u16) -> impl Iterator<Item = (u16, u32)> + '_ {
        self.lanes.iter().filter_map(move |l| {
            if l.a == system {
                Some((l.b, l.hours))
            } else if l.b == system {
                Some((l.a, l.hours))
            } else {
                None
            }
        })
    }

    /// Feeds the galaxy into a state hash, in a fixed order.
    pub fn hash_into(&self, h: &mut StateHasher) {
        for r in &self.regions {
            h.write_bytes(r.name.as_bytes());
            h.write_bytes(r.role.name().as_bytes());
            write_point(h, r.centre);
            h.write_u64(u64::from(r.capital));
        }
        for s in &self.systems {
            h.write_bytes(s.name.as_bytes());
            write_point(h, s.pos);
            h.write_u64(s.region.map_or(u64::MAX, u64::from));
            h.write_u64(u64::from(s.chokepoint));
        }
        for l in &self.lanes {
            h.write_u64(u64::from(l.a) << 32 | u64::from(l.b));
            h.write_u64(u64::from(l.hours));
        }
        for w in &self.worlds {
            h.write_u64(u64::from(w.system));
            h.write_bytes(w.name.as_bytes());
            h.write_u64(u64::from(w.kind));
        }
        h.write_u64(u64::from(self.attempts));
    }
}

fn write_point(h: &mut StateHasher, p: Point) {
    h.write_i64(i64::from(p.x));
    h.write_i64(i64::from(p.y));
}

#[cfg(test)]
mod tests;
