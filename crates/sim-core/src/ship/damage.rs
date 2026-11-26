//! The hit model (DESIGN.md §11): a shot enters on the side facing the
//! attacker, hits the outermost room in its lane, and penetrating weapons
//! carry on to the rooms behind. A hit damages the room's structure and its
//! systems, can breach it, start a fire and injure the crew inside.

use super::layout::Layout;
use super::{Ship, chance_p, fire, idx};
use crate::event::EventKind;

/// The side of a ship a shot comes in on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Bow,
    Port,
    Starboard,
    Stern,
}

impl Side {
    /// The side facing an enemy at `bearing_deg` from the bow (port positive).
    #[must_use]
    pub fn facing(bearing_deg: f64) -> Side {
        let b = wrap_deg(bearing_deg);
        if b.abs() <= 45.0 {
            Side::Bow
        } else if b.abs() >= 135.0 {
            Side::Stern
        } else if b > 0.0 {
            Side::Port
        } else {
            Side::Starboard
        }
    }

    /// Unit grid step pointing out of this side, given the bow's step.
    #[must_use]
    pub fn outward(self, bow: (i32, i32)) -> (i32, i32) {
        let (bx, by) = bow;
        match self {
            Side::Bow => (bx, by),
            Side::Stern => (-bx, -by),
            // Port is left of the bow; with y pointing down that is (by, -bx).
            Side::Port => (by, -bx),
            Side::Starboard => (-by, bx),
        }
    }
}

/// An angle in degrees folded into -180..=180.
#[must_use]
pub fn wrap_deg(deg: f64) -> f64 {
    let mut d = deg % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d
}

/// Rooms a shot from `side` crosses, outermost first: up to `1 + penetration`.
/// `lane` (0..1) picks which row or column of the ship the shot travels along.
#[must_use]
pub fn lane_rooms(layout: &Layout, side: Side, lane: f64, penetration: u32) -> Vec<usize> {
    let (ox, oy) = side.outward(layout.bow);
    let (w, h) = (layout.width as usize, layout.height as usize);
    let horizontal = ox != 0;
    let lanes: Vec<usize> = (0..if horizontal { h } else { w })
        .filter(|&l| {
            (0..if horizontal { w } else { h }).any(|i| room_at(layout, horizontal, l, i) >= 0)
        })
        .collect();
    if lanes.is_empty() {
        return Vec::new();
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let pick = ((lane.clamp(0.0, 0.999_999) * lanes.len() as f64) as usize).min(lanes.len() - 1);
    let length = if horizontal { w } else { h };
    // The shot travels inward, from the outward edge to the far edge.
    let from_high_end = if horizontal { ox > 0 } else { oy > 0 };
    let mut rooms = Vec::new();
    for step in 0..length {
        let i = if from_high_end {
            length - 1 - step
        } else {
            step
        };
        let room = room_at(layout, horizontal, lanes[pick], i);
        if let Ok(room) = usize::try_from(room)
            && !rooms.contains(&room)
        {
            rooms.push(room);
            if rooms.len() > penetration as usize {
                break;
            }
        }
    }
    rooms
}

fn room_at(layout: &Layout, horizontal: bool, lane: usize, i: usize) -> i32 {
    let w = layout.width as usize;
    let (x, y) = if horizontal { (i, lane) } else { (lane, i) };
    layout.room_grid.get(y * w + x).copied().unwrap_or(-1)
}

/// Applies `damage` to one room: structure, systems, breach, fire, crew.
pub fn hit_room(ship: &mut Ship, room: usize, damage: f64, events: &mut Vec<EventKind>) {
    if damage <= 0.0 || room >= ship.room_hp.len() {
        return;
    }
    let tuning = ship.layout.tuning.combat.clone();
    ship.room_hp[room] = (ship.room_hp[room] - damage).max(0.0);
    damage_systems(ship, room, damage, events);
    let zone = ship.layout.rooms[room].zones[0];
    let area = ship.zones[zone].breach_m2 + damage * tuning.breach_m2_per_damage;
    ship.zones[zone].breach_m2 = area.min(10.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let area_cm2 = libm::round(area * 10_000.0) as u32;
    events.push(EventKind::Breached {
        ship: ship.tag,
        zone: idx(zone),
        area_cm2,
    });
    if chance_p(&mut ship.rng, tuning.fire_chance_per_damage * damage) {
        fire::ignite(ship, zone, events);
    }
    let zones = ship.layout.rooms[room].zones.clone();
    for c in ship
        .crew
        .iter_mut()
        .filter(|c| c.alive && zones.contains(&c.zone))
    {
        c.health -= damage * tuning.crew_injury_per_damage;
    }
}

fn damage_systems(ship: &mut Ship, room: usize, damage: f64, events: &mut Vec<EventKind>) {
    for s in 0..ship.systems.len() {
        if ship.layout.systems[s].room != room || ship.systems[s].broken() {
            continue;
        }
        ship.systems[s].health = (ship.systems[s].health - damage).max(0.0);
        if ship.systems[s].broken() {
            events.push(EventKind::SystemBroken {
                ship: ship.tag,
                system: idx(s),
            });
        }
    }
}

#[cfg(test)]
mod tests;
