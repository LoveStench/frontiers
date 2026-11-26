//! The full-fidelity ship sim (DESIGN.md §11, ship simulation layers): power,
//! heat, life support, compartments, damage, fire and crew, stepped at 20 Hz.
//! Runs only inside the player's bubble or a test; this state schema is the
//! one Stage 3's abstract combat will share (DESIGN.md §16 item 2).

pub mod atmos;
mod command;
mod crew;
mod fire;
pub mod layout;
mod life;
mod nav;
mod power;
pub mod view;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sim_data::Content;

use self::atmos::ZoneState;
pub use self::command::{ShipCommand, ShipCommandError};
pub use self::crew::{Crew, Order};
use self::layout::{BuildError, Layout};
use crate::event::EventKind;
use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};
use crate::time::TICKS_PER_SECOND;

/// Seconds per ship step.
#[allow(clippy::cast_precision_loss)]
pub const DT: f64 = 1.0 / TICKS_PER_SECOND as f64;

/// Stream subsystem tag for ship randomness (fire spread, overheating).
const SUBSYSTEM_SHIP: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorState {
    Open,
    Closed,
    /// Locked shut: crew cannot pass.
    Sealed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConduitState {
    pub intact: bool,
    pub breaker_closed: bool,
}

impl ConduitState {
    /// Whether power can pass.
    #[must_use]
    pub fn carries(&self) -> bool {
        self.intact && self.breaker_closed
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemState {
    /// Receiving power (consumers) or online (reactors, batteries).
    pub powered: bool,
    /// Shut down by overheating.
    pub tripped: bool,
    /// A crew member is at this system's post.
    pub manned: bool,
    /// Stored energy (batteries only), J.
    pub charge_j: f64,
}

/// One ship in full fidelity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ship {
    layout: Arc<Layout>,
    zones: Vec<ZoneState>,
    doors: Vec<DoorState>,
    conduits: Vec<ConduitState>,
    systems: Vec<SystemState>,
    crew: Vec<Crew>,
    rng: RngStream,
}

impl Ship {
    /// Builds the scenario `scenario_id` (ship plus crew) from content.
    pub fn from_scenario(
        content: &Content,
        scenario_id: &str,
        seed: u64,
        stream: u64,
    ) -> Result<Self, BuildError> {
        let scenario = content
            .scenarios
            .get(scenario_id)
            .ok_or_else(|| BuildError(format!("unknown scenario `{scenario_id}`")))?;
        let layout = Layout::build(content, &scenario.ship)?;
        let mut ship = Self::new(layout, seed, stream);
        for def in &scenario.crew {
            ship.crew.push(crew::Crew::from_def(&ship.layout, def)?);
        }
        Ok(ship)
    }

    /// A crewless ship with fresh air, closed breakers and full batteries.
    /// `stream` picks this ship's random stream within the run's seed.
    #[must_use]
    pub fn new(layout: Layout, seed: u64, stream: u64) -> Self {
        let key = StreamKey {
            subsystem: SUBSYSTEM_SHIP,
            index: stream,
        };
        Self {
            zones: initial_zones(&layout),
            doors: initial_doors(&layout),
            conduits: vec![
                ConduitState {
                    intact: true,
                    breaker_closed: true
                };
                layout.conduits.len()
            ],
            systems: initial_systems(&layout),
            crew: Vec::new(),
            rng: RngStream::derive(seed, key),
            layout: Arc::new(layout),
        }
    }
    #[must_use]
    pub fn layout(&self) -> &Arc<Layout> {
        &self.layout
    }

    #[must_use]
    pub fn zones(&self) -> &[ZoneState] {
        &self.zones
    }

    #[must_use]
    pub fn doors(&self) -> &[DoorState] {
        &self.doors
    }

    #[must_use]
    pub fn conduits(&self) -> &[ConduitState] {
        &self.conduits
    }

    #[must_use]
    pub fn systems(&self) -> &[SystemState] {
        &self.systems
    }

    #[must_use]
    pub fn crew(&self) -> &[Crew] {
        &self.crew
    }

    /// One 20 Hz step. Events are appended to `events`.
    pub fn step(&mut self, events: &mut Vec<EventKind>) {
        crew::update_manning(self);
        power::step(self, events);
        life::step(self, events);
        self.step_air();
        fire::step(self, events);
        crew::step(self, events);
    }

    /// Doors, links, breaches and wall heat for one step.
    fn step_air(&mut self) {
        let layout = Arc::clone(&self.layout);
        let a = &layout.tuning.atmosphere;
        let (door_flow, door_mix) = (
            atmos::relax(a.door_flow_rate_per_s, DT),
            atmos::relax(a.door_mix_rate_per_s, DT),
        );
        let link = atmos::relax(a.zone_link_rate_per_s, DT);
        let wall = atmos::relax(a.wall_heat_rate_per_s, DT);
        for (door, state) in layout.doors.iter().zip(&self.doors) {
            match (state, door.b) {
                (DoorState::Open, Some(b)) => {
                    atmos::exchange(&layout, &mut self.zones, door.a, b, door_flow, door_mix)
                }
                (DoorState::Open, None) => {
                    atmos::vent(&layout, &mut self.zones, door.a, atmos::OPEN_HATCH_M2, DT)
                }
                (_, Some(b)) => atmos::conduct(&layout, &mut self.zones, door.a, b, wall),
                (_, None) => {}
            }
        }
        for l in &layout.links {
            atmos::exchange(&layout, &mut self.zones, l.a, l.b, link, link);
        }
        for z in 0..self.zones.len() {
            let hole = self.zones[z].breach_m2;
            if hole > 0.0 {
                atmos::vent(&layout, &mut self.zones, z, hole, DT);
            }
        }
    }

    /// Applies a command (a debug lever or an order).
    pub fn apply(
        &mut self,
        command: &ShipCommand,
        events: &mut Vec<EventKind>,
    ) -> Result<(), ShipCommandError> {
        command::apply(self, command, events)
    }

    /// Feeds the full ship state into a state hash.
    pub fn hash_into(&self, h: &mut StateHasher) {
        for z in &self.zones {
            z.hash_into(h);
        }
        for d in &self.doors {
            h.write_u64(*d as u64);
        }
        for c in &self.conduits {
            h.write_u64(u64::from(c.intact) | u64::from(c.breaker_closed) << 1);
        }
        for s in &self.systems {
            h.write_u64(
                u64::from(s.powered) | u64::from(s.tripped) << 1 | u64::from(s.manned) << 2,
            );
            h.write_f64(s.charge_j);
        }
        for c in &self.crew {
            c.hash_into(h);
        }
        self.rng.hash_into(h);
    }
}

fn initial_zones(layout: &Layout) -> Vec<ZoneState> {
    layout
        .zones
        .iter()
        .map(|z| ZoneState::initial(layout, z.volume_m3))
        .collect()
}

fn initial_doors(layout: &Layout) -> Vec<DoorState> {
    let state = |open: bool| {
        if open {
            DoorState::Open
        } else {
            DoorState::Closed
        }
    };
    layout.doors.iter().map(|d| state(d.start_open)).collect()
}

fn initial_systems(layout: &Layout) -> Vec<SystemState> {
    let state = |charge_j: f64| SystemState {
        powered: false,
        tripped: false,
        manned: false,
        charge_j,
    };
    layout
        .systems
        .iter()
        .map(|s| state(s.def.capacity_j))
        .collect()
}

/// Clamps an index into the `u16` that events carry.
fn idx(i: usize) -> u16 {
    u16::try_from(i).unwrap_or(u16::MAX)
}

/// Draws a chance: true with probability `p` (clamped to 0..=1).
fn chance(rng: &mut RngStream, p: f64) -> bool {
    const SCALE: u64 = 1 << 32;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let threshold = (p.clamp(0.0, 1.0) * SCALE as f64) as u64;
    rng.below(SCALE) < threshold
}

#[cfg(test)]
mod tests;
