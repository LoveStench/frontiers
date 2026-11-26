//! Tile-level geometry for boarding: who can walk where, what stops a
//! bullet, collision, line of sight and shortest paths.
//!
//! Units walk on floor tiles. Doors: open ones always pass; closed ones
//! open for a unit if either side has power (cut the power and the door
//! locks); sealed ones never pass. Bullets pass floor and open doors only.

use std::collections::VecDeque;

use crate::ship::{DoorState, Ship};

/// Tile containing a position.
#[must_use]
pub fn tile_of(pos: (f64, f64)) -> (i32, i32) {
    #[allow(clippy::cast_possible_truncation)]
    (libm::floor(pos.0) as i32, libm::floor(pos.1) as i32)
}

/// Centre of a tile.
#[must_use]
pub fn centre_of(t: (i32, i32)) -> (f64, f64) {
    (f64::from(t.0) + 0.5, f64::from(t.1) + 0.5)
}

/// Whether either room beside a door has power.
fn door_powered(ship: &Ship, live: &[bool], d: usize) -> bool {
    let layout = ship.layout();
    let door = &layout.doors[d];
    let room = |z: usize| layout.zones[z].room;
    live.get(room(door.a)).copied().unwrap_or(false)
        || door
            .b
            .is_some_and(|b| live.get(room(b)).copied().unwrap_or(false))
}

/// Whether a closed door can be opened by hand now (it has power).
#[must_use]
pub fn door_unlocked(ship: &Ship, live: &[bool], d: usize) -> bool {
    match ship.doors()[d] {
        DoorState::Open => true,
        DoorState::Closed => door_powered(ship, live, d),
        DoorState::Sealed => false,
    }
}

/// Whether a unit can stand in a tile.
#[must_use]
pub fn walkable(ship: &Ship, live: &[bool], t: (i32, i32)) -> bool {
    let layout = ship.layout();
    if layout.tile(t.0, t.1) != 1 {
        return false;
    }
    layout
        .door_at(t.0, t.1)
        .is_none_or(|d| door_unlocked(ship, live, d))
}

/// Whether a bullet can pass through a tile.
#[must_use]
pub fn bullet_passes(ship: &Ship, t: (i32, i32)) -> bool {
    let layout = ship.layout();
    match layout.tile(t.0, t.1) {
        1 => layout
            .door_at(t.0, t.1)
            .is_none_or(|d| ship.doors()[d] == DoorState::Open),
        // Bullets fly on through open space beyond an open airlock.
        0 => true,
        _ => false,
    }
}

/// Whether a circle at `pos` overlaps any tile a unit cannot stand in.
#[must_use]
pub fn blocked(ship: &Ship, live: &[bool], pos: (f64, f64), radius: f64) -> bool {
    let (x0, y0) = tile_of((pos.0 - radius, pos.1 - radius));
    let (x1, y1) = tile_of((pos.0 + radius, pos.1 + radius));
    for y in y0..=y1 {
        for x in x0..=x1 {
            if walkable(ship, live, (x, y)) {
                continue;
            }
            // Closest point of the tile to the circle's centre.
            let cx = pos.0.clamp(f64::from(x), f64::from(x) + 1.0);
            let cy = pos.1.clamp(f64::from(y), f64::from(y) + 1.0);
            if (cx - pos.0) * (cx - pos.0) + (cy - pos.1) * (cy - pos.1) < radius * radius {
                return true;
            }
        }
    }
    false
}

/// Moves a circle by `delta`, sliding along walls (x then y).
#[must_use]
pub fn slide(
    ship: &Ship,
    live: &[bool],
    pos: (f64, f64),
    delta: (f64, f64),
    radius: f64,
) -> (f64, f64) {
    let mut p = pos;
    let tx = (p.0 + delta.0, p.1);
    if !blocked(ship, live, tx, radius) {
        p = tx;
    }
    let ty = (p.0, p.1 + delta.1);
    if !blocked(ship, live, ty, radius) {
        p = ty;
    }
    p
}

/// Sample spacing along rays, tiles.
pub const RAY_STEP: f64 = 0.05;

/// Whether nothing blocks a bullet between two points.
#[must_use]
pub fn line_of_sight(ship: &Ship, from: (f64, f64), to: (f64, f64)) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let dist = libm::sqrt(dx * dx + dy * dy);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (dist / RAY_STEP) as u32;
    (1..steps).all(|i| {
        let f = f64::from(i) / f64::from(steps.max(1));
        bullet_passes(ship, tile_of((from.0 + dx * f, from.1 + dy * f)))
    })
}

/// Tiles from `start` to `goal` (excluding `start`), breadth-first over
/// walkable tiles in a fixed neighbour order; `None` if unreachable.
#[must_use]
pub fn path(
    ship: &Ship,
    live: &[bool],
    start: (i32, i32),
    goal: (i32, i32),
) -> Option<Vec<(i32, i32)>> {
    let layout = ship.layout();
    let (w, h) = (
        i32::try_from(layout.width).ok()?,
        i32::try_from(layout.height).ok()?,
    );
    let index = |t: (i32, i32)| usize::try_from(t.1 * w + t.0).ok();
    let mut came: Vec<Option<(i32, i32)>> = vec![None; usize::try_from(w * h).ok()?];
    let mut queue = VecDeque::from([start]);
    came[index(start)?] = Some(start);
    while let Some(t) = queue.pop_front() {
        if t == goal {
            break;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (t.0 + dx, t.1 + dy);
            if n.0 < 0 || n.1 < 0 || n.0 >= w || n.1 >= h || !walkable(ship, live, n) {
                continue;
            }
            let i = index(n)?;
            if came[i].is_none() {
                came[i] = Some(t);
                queue.push_back(n);
            }
        }
    }
    came[index(goal)?]?;
    let mut out = Vec::new();
    let mut t = goal;
    while t != start {
        out.push(t);
        t = came[index(t)?]?;
    }
    out.reverse();
    Some(out)
}
