//! Crew on the ship (DESIGN.md §11, crew 4c): position, orders, movement
//! between zones, breathing, harm from the room they are in, and the work
//! they do (manning posts, fighting fires, patching breaches). Room-level
//! movement; boarding moves to tile-level positions in Stage 4.

use serde::{Deserialize, Serialize};
use sim_data::scenario::CrewDef;
use sim_data::systems::Role;

use super::layout::{BuildError, Layout};
use super::nav::{self, Waypoint};
use super::{DoorState, Ship, fire, idx};
use crate::event::EventKind;
use crate::hash::StateHasher;

/// What a crew member has been told to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    Idle,
    GoTo(usize),
    /// Man the post of a system (by index).
    ManPost(usize),
    FightFire(usize),
    PatchBreach(usize),
    /// Repair a damaged system (by index).
    Repair(usize),
}

impl Order {
    fn code(self) -> (u64, u64) {
        match self {
            Order::Idle => (0, 0),
            Order::GoTo(z) => (1, z as u64),
            Order::ManPost(s) => (2, s as u64),
            Order::FightFire(z) => (3, z as u64),
            Order::PatchBreach(z) => (4, z as u64),
            Order::Repair(s) => (5, s as u64),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Crew {
    pub name: String,
    pub role: Role,
    pub zone: usize,
    /// Position in tiles.
    pub pos: (f64, f64),
    /// 0 (dead) to 100.
    pub health: f64,
    pub alive: bool,
    pub order: Order,
    route: Vec<Waypoint>,
}

impl Crew {
    /// A crew member from a scenario, standing in their room or at their post.
    pub fn from_def(layout: &Layout, def: &CrewDef) -> Result<Self, BuildError> {
        let room = layout.room_index(&def.room)?;
        let zone = layout.rooms[room].zones[0];
        let mut crew = Self {
            name: def.name.clone(),
            role: def.role,
            zone,
            pos: layout.zones[zone].centre,
            health: 100.0,
            alive: true,
            order: Order::Idle,
            route: Vec::new(),
        };
        if let Some(post) = &def.post {
            let s = layout
                .systems
                .iter()
                .position(|s| &s.id == post)
                .ok_or_else(|| BuildError(format!("unknown system `{post}`")))?;
            crew.zone = layout.systems[s].zone;
            crew.pos = layout.systems[s].pos;
            crew.order = Order::ManPost(s);
        }
        Ok(crew)
    }

    /// Whether the crew member is still walking.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        !self.route.is_empty()
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(self.zone as u64);
        h.write_f64(self.pos.0);
        h.write_f64(self.pos.1);
        h.write_f64(self.health);
        h.write_u64(u64::from(self.alive));
        let (kind, target) = self.order.code();
        h.write_u64(kind);
        h.write_u64(target);
        h.write_u64(self.route.len() as u64);
    }
}

/// Where an order sends the crew member: (zone, standing point).
fn destination(ship: &Ship, order: Order) -> Option<(usize, (f64, f64))> {
    let layout = &ship.layout;
    match order {
        Order::Idle => None,
        Order::GoTo(z) | Order::FightFire(z) | Order::PatchBreach(z) => {
            Some((z, layout.zones[z].centre))
        }
        Order::ManPost(s) | Order::Repair(s) => {
            Some((layout.systems[s].zone, layout.systems[s].pos))
        }
    }
}

/// Gives crew member `c` a new order and plans the route. Unreachable
/// targets leave the crew member idle and return `false`.
pub fn give_order(ship: &mut Ship, c: usize, order: Order) -> bool {
    let Some((zone, end)) = destination(ship, order) else {
        ship.crew[c].order = Order::Idle;
        ship.crew[c].route.clear();
        return true;
    };
    match nav::route(ship, ship.crew[c].zone, zone, end) {
        Some(route) => {
            ship.crew[c].order = order;
            ship.crew[c].route = route;
            true
        }
        None => {
            ship.crew[c].order = Order::Idle;
            ship.crew[c].route.clear();
            false
        }
    }
}

/// Marks each system manned if a living crew member stands at its post.
pub fn update_manning(ship: &mut Ship) {
    for state in &mut ship.systems {
        state.manned = false;
    }
    for c in &ship.crew {
        if let (true, false, Order::ManPost(s)) = (c.alive, c.is_moving(), c.order)
            && c.zone == ship.layout.systems[s].zone
        {
            ship.systems[s].manned = true;
        }
    }
}

/// One step for every living crew member.
pub fn step(ship: &mut Ship, events: &mut Vec<EventKind>) {
    for c in 0..ship.crew.len() {
        if !ship.crew[c].alive {
            continue;
        }
        walk(ship, c, events);
        work(ship, c, events);
        breathe_and_suffer(ship, c, events);
    }
}

fn walk(ship: &mut Ship, c: usize, events: &mut Vec<EventKind>) {
    let dt = ship.dt;
    let Some(next) = ship.crew[c].route.first().copied() else {
        return;
    };
    if let Some(d) = next.door
        && ship.doors[d] == DoorState::Sealed
    {
        // The way was sealed after the route was planned: re-plan or give up.
        let order = ship.crew[c].order;
        if !give_order(ship, c, order) {
            events.push(EventKind::CrewBlocked {
                ship: ship.tag,
                crew: idx(c),
            });
        }
        return;
    }
    let step =
        ship.layout.tuning.crew.walk_speed_m_s / ship.layout.tuning.atmosphere.tile_size_m * dt;
    let crew = &mut ship.crew[c];
    let (dx, dy) = (next.pos.0 - crew.pos.0, next.pos.1 - crew.pos.1);
    let dist = libm::sqrt(dx * dx + dy * dy);
    if dist <= step {
        crew.pos = next.pos;
        if let Some(z) = next.enter {
            crew.zone = z;
        }
        crew.route.remove(0);
    } else {
        crew.pos = (crew.pos.0 + dx / dist * step, crew.pos.1 + dy / dist * step);
    }
}

fn work(ship: &mut Ship, c: usize, events: &mut Vec<EventKind>) {
    let tag = ship.tag;
    let dt = ship.dt;
    let crew = &ship.crew[c];
    if crew.is_moving() {
        return;
    }
    let t = &ship.layout.tuning.crew;
    let z = crew.zone;
    match crew.order {
        Order::FightFire(target) if target == z && ship.zones[z].fire > 0.0 => {
            ship.zones[z].fire -= t.fight_fire_per_s * dt;
            fire::put_out_if_small(ship, z, events);
        }
        Order::PatchBreach(target) if target == z && ship.zones[z].breach_m2 > 0.0 => {
            let zone = &mut ship.zones[z];
            zone.breach_m2 = (zone.breach_m2 - t.patch_m2_per_s * dt).max(0.0);
            if zone.breach_m2 == 0.0 {
                events.push(EventKind::BreachSealed {
                    ship: tag,
                    zone: idx(z),
                });
            }
        }
        Order::Repair(s) if ship.layout.systems[s].zone == z => {
            let full = ship.layout.systems[s].def.health;
            let state = &mut ship.systems[s];
            let was_broken = state.broken();
            state.health = (state.health + t.repair_hp_per_s * dt).min(full);
            if was_broken && !state.broken() {
                events.push(EventKind::SystemRepaired {
                    ship: tag,
                    system: idx(s),
                });
            }
        }
        _ => {}
    }
}

fn breathe_and_suffer(ship: &mut Ship, c: usize, events: &mut Vec<EventKind>) {
    let tag = ship.tag;
    let dt = ship.dt;
    let t = ship.layout.tuning.crew.clone();
    let z = ship.crew[c].zone;
    let volume = ship.layout.zones[z].volume_m3;
    let zone = &mut ship.zones[z];
    let breathed = zone.gas.o2.min(t.o2_use_mol_per_s * dt);
    zone.gas.o2 -= breathed;
    zone.gas.co2 += t.co2_out_mol_per_s * dt * (breathed / (t.o2_use_mol_per_s * dt));
    let harm = harm_per_s(&t, zone, volume);
    let crew = &mut ship.crew[c];
    crew.health -= harm * dt;
    if crew.health <= 0.0 {
        crew.health = 0.0;
        crew.alive = false;
        crew.route.clear();
        events.push(EventKind::CrewDied {
            ship: tag,
            crew: idx(c),
        });
    }
}

/// Health lost per second from the conditions in a zone.
pub(crate) fn harm_per_s(
    t: &sim_data::tuning::CrewTuning,
    zone: &super::atmos::ZoneState,
    volume: f64,
) -> f64 {
    let o2 = zone.kpa(zone.gas.o2, volume);
    let co2 = zone.kpa(zone.gas.co2, volume);
    let pressure = zone.pressure_kpa(volume);
    let mut harm = 0.0;
    if o2 < t.safe_o2_kpa {
        harm += t.harm_low_o2_per_s * (t.safe_o2_kpa - o2) / t.safe_o2_kpa;
    }
    if co2 > t.max_co2_kpa {
        harm += t.harm_co2_per_s;
    }
    if pressure < t.vacuum_kpa {
        harm += t.harm_vacuum_per_s;
    }
    if zone.temp_k > t.max_temp_k {
        harm += t.harm_heat_per_s;
    }
    harm + t.harm_fire_per_s * zone.fire
}
