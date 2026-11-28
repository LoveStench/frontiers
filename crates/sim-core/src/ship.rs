//! The ship sim (DESIGN.md §11, ship simulation layers): power, heat, life
//! support, compartments, damage, fire and crew.
//!
//! One state, two steppers (DESIGN.md §16 item 2): the same state is stepped
//! at 20 Hz in full fidelity, or in coarse steps (`[combat] abstract_step_s`)
//! when abstract. Every rule is written as a rate over `dt` (flows relax by
//! `1 - exp(-rate·dt)`, chances fire with that probability), so both step
//! lengths follow the same expected behaviour.

pub mod atmos;
mod command;
mod crew;
pub mod damage;
mod fire;
pub mod layout;
mod life;
mod nav;
mod power;
pub mod view;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::systems::Category;

use self::atmos::ZoneState;
pub use self::command::{ShipCommand, ShipCommandError};
pub(crate) use self::crew::harm_per_s as crew_harm;
pub use self::crew::{Crew, Order};
use self::layout::{BuildError, Layout};
use crate::event::EventKind;
use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};
use crate::time::TICKS_PER_SECOND;

/// Seconds per full-fidelity ship step.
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
    /// Damage left before it breaks; 0 is broken until repaired.
    pub health: f64,
    /// Power asked for this step (combat systems; others use their `draw_w`), W.
    pub demand_w: f64,
}

impl SystemState {
    #[must_use]
    pub fn broken(&self) -> bool {
        self.health <= 0.0
    }
}

/// One ship. The same state serves both steppers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ship {
    layout: Arc<Layout>,
    zones: Vec<ZoneState>,
    doors: Vec<DoorState>,
    conduits: Vec<ConduitState>,
    systems: Vec<SystemState>,
    crew: Vec<Crew>,
    /// Structure points per room.
    room_hp: Vec<f64>,
    rng: RngStream,
    /// This ship's index in its bubble; events carry it.
    tag: u8,
    /// Length of the step in progress, s (set by `step`; not part of state).
    #[serde(skip, default = "full_dt")]
    dt: f64,
}

fn full_dt() -> f64 {
    DT
}

impl Ship {
    /// Builds the scenario `scenario_id` (ship, swaps and crew) from content.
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
        let layout = Layout::build_with_swaps(content, &scenario.ship, &scenario.systems)?;
        let mut ship = Self::new(layout, seed, stream);
        for def in &scenario.crew {
            ship.crew.push(crew::Crew::from_def(&ship.layout, def)?);
        }
        Ok(ship)
    }

    /// A crewless ship with fresh air, closed breakers, full batteries and an
    /// undamaged hull. `stream` picks this ship's random stream within the seed.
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
            room_hp: layout.rooms.iter().map(|r| r.hp_max).collect(),
            rng: RngStream::derive(seed, key),
            tag: 0,
            dt: DT,
            layout: Arc::new(layout),
        }
    }

    /// Repairs in port: each room's structure and each system's health
    /// gain `share` of their maximum, trips reset and cut conduits are
    /// re-laid; once the hull is whole again the air is made good (breaches
    /// sealed, fires out). Dead crew stay dead.
    pub fn refit(&mut self, share: f64) {
        for (hp, room) in self.room_hp.iter_mut().zip(&self.layout.rooms) {
            *hp = (*hp + room.hp_max * share).min(room.hp_max);
        }
        for (s, placed) in self.systems.iter_mut().zip(&self.layout.systems) {
            s.health = (s.health + placed.def.health * share).min(placed.def.health);
            s.tripped = false;
        }
        for c in &mut self.conduits {
            c.intact = true;
        }
        if self.hull_fraction() >= 1.0 {
            self.zones = initial_zones(&self.layout);
        }
    }

    /// Gives this ship its own random stream `stream` within `seed` (for a
    /// ship copied from a prototype, so copies do not share their rolls).
    pub fn reseed(&mut self, seed: u64, stream: u64) {
        self.rng = RngStream::derive(
            seed,
            StreamKey {
                subsystem: SUBSYSTEM_SHIP,
                index: stream,
            },
        );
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

    #[must_use]
    pub fn room_hp(&self) -> &[f64] {
        &self.room_hp
    }

    /// Remaining hull structure as a share of full, 0..=1.
    #[must_use]
    pub fn hull_fraction(&self) -> f64 {
        let max: f64 = self.layout.rooms.iter().map(|r| r.hp_max).sum();
        if max > 0.0 {
            self.room_hp.iter().sum::<f64>() / max
        } else {
            0.0
        }
    }

    /// This ship's index in its bubble.
    #[must_use]
    pub fn tag(&self) -> u8 {
        self.tag
    }

    /// Sets the index events from this ship carry.
    pub fn set_tag(&mut self, tag: u8) {
        self.tag = tag;
    }

    /// Living crew members.
    #[must_use]
    pub fn crew_alive(&self) -> usize {
        self.crew.iter().filter(|c| c.alive).count()
    }

    /// Adds heat to a zone (a weapon's volley, for example), J.
    pub fn add_heat(&mut self, zone: usize, joules: f64) {
        if zone < self.zones.len() {
            let layout = Arc::clone(&self.layout);
            atmos::add_heat(&layout, &mut self.zones, zone, joules);
        }
    }

    /// Restores a system to full health (a boarding engineer's repair).
    pub fn repair_system(&mut self, system: usize, events: &mut Vec<EventKind>) {
        if let Some(state) = self.systems.get_mut(system) {
            let was_broken = state.broken();
            state.health = self.layout.systems[system].def.health;
            if was_broken {
                events.push(EventKind::SystemRepaired {
                    ship: self.tag,
                    system: idx(system),
                });
            }
        }
    }

    /// The zone at a position (tiles), if it is inside a room.
    #[must_use]
    pub fn zone_at(&self, pos: (f64, f64)) -> Option<usize> {
        #[allow(clippy::cast_possible_truncation)]
        let room = self
            .layout
            .room_at(libm::floor(pos.0) as i32, libm::floor(pos.1) as i32)?;
        Some(self.layout.nearest_zone(room, pos))
    }

    /// Sets the power a combat system asks for (weapons, shields, engines).
    /// Other systems always ask for their `draw_w`.
    pub fn set_demand(&mut self, system: usize, watts: f64) {
        if let Some(state) = self.systems.get_mut(system)
            && is_combat(self.layout.systems[system].def.category)
        {
            state.demand_w = watts.max(0.0);
        }
    }

    /// One step of `dt` seconds (`DT` in full fidelity). Events are appended.
    pub fn step(&mut self, dt: f64, events: &mut Vec<EventKind>) {
        self.dt = dt;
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
        let (a, dt) = (&layout.tuning.atmosphere, self.dt);
        let door_flow = atmos::relax(a.door_flow_rate_per_s, dt);
        let door_mix = atmos::relax(a.door_mix_rate_per_s, dt);
        let link = atmos::relax(a.zone_link_rate_per_s, dt);
        let wall = atmos::relax(a.wall_heat_rate_per_s, dt);
        for (door, state) in layout.doors.iter().zip(&self.doors) {
            match (state, door.b) {
                (DoorState::Open, Some(b)) => {
                    atmos::exchange(&layout, &mut self.zones, door.a, b, door_flow, door_mix)
                }
                (DoorState::Open, None) => {
                    atmos::vent(&layout, &mut self.zones, door.a, atmos::OPEN_HATCH_M2, dt)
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
                atmos::vent(&layout, &mut self.zones, z, hole, dt);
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
            h.write_f64(s.health);
            h.write_f64(s.demand_w);
        }
        for c in &self.crew {
            c.hash_into(h);
        }
        for hp in &self.room_hp {
            h.write_f64(*hp);
        }
        self.rng.hash_into(h);
    }
}

/// Systems whose power demand the combat energy split sets.
#[must_use]
pub fn is_combat(category: Category) -> bool {
    matches!(
        category,
        Category::Weapon | Category::Shield | Category::Engine
    )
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
    layout
        .systems
        .iter()
        .map(|s| SystemState {
            powered: false,
            tripped: false,
            manned: false,
            charge_j: s.def.capacity_j,
            health: s.def.health,
            demand_w: if is_combat(s.def.category) {
                0.0
            } else {
                s.def.draw_w
            },
        })
        .collect()
}

/// Clamps an index into the `u16` that events carry.
fn idx(i: usize) -> u16 {
    u16::try_from(i).unwrap_or(u16::MAX)
}

/// True with probability `p` (clamped to 0..=1).
pub(crate) fn chance_p(rng: &mut RngStream, p: f64) -> bool {
    const SCALE: u64 = 1 << 32;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let threshold = (p.clamp(0.0, 1.0) * SCALE as f64) as u64;
    rng.below(SCALE) < threshold
}

/// True with the probability that an event at `rate` per second happens
/// within `dt` seconds: `1 - exp(-rate·dt)`. Exact for any step length.
pub(crate) fn chance(rng: &mut RngStream, rate: f64, dt: f64) -> bool {
    chance_p(rng, atmos::relax(rate, dt))
}

#[cfg(test)]
mod tests;
