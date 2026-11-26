//! Enemy boarding units: guard their post until they see the officer, then
//! close to their preferred range and fire in bursts. Engineers avoid the
//! fight and repair cut conduits and broken systems. Everyone breathes the
//! ship's air: venting a room or setting it on fire hurts them.

use sim_data::boarding::{BoardingTuning, EnemyTuning};

use super::grid::{self, centre_of, line_of_sight, tile_of};
use super::officer::spread;
use super::shoot::{self, Shooter, UNIT_RADIUS};
use super::{Boarding, Enemy, EnemyState};
use crate::event::EventKind;
use crate::ship::{Ship, ShipCommand};

/// Seconds between path searches.
const REPATH_S: f64 = 0.5;
/// Seconds an engineer works to fix one thing.
const REPAIR_S: f64 = 3.0;
/// An engineer runs when the officer is this close and in sight.
const FLEE_TILES: f64 = 5.0;

pub fn spawn(kind: &str, pos: (f64, f64), t: &BoardingTuning) -> Enemy {
    Enemy {
        kind: kind.to_owned(),
        pos,
        post: pos,
        aim: 0.0,
        health: t.enemies.get(kind).map_or(1.0, |e| e.health),
        state: EnemyState::Guard,
        cooldown_s: 0.0,
        last_seen: None,
        path: Vec::new(),
        repath_s: 0.0,
        work_s: 0.0,
    }
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    libm::sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

/// One step of enemy `i`.
pub fn step(
    b: &mut Boarding,
    ship: &mut Ship,
    live: &[bool],
    i: usize,
    dt: f64,
    events: &mut Vec<EventKind>,
) {
    if matches!(
        b.enemies[i].state,
        EnemyState::Dead | EnemyState::Surrendered
    ) {
        return;
    }
    breathe(b, ship, i, dt, events);
    if b.enemies[i].state == EnemyState::Dead {
        return;
    }
    let Some(t) = b.tuning.enemies.get(&b.enemies[i].kind).cloned() else {
        return;
    };
    let e = &b.enemies[i];
    let gap = dist(e.pos, b.officer.pos);
    let sees =
        b.officer.health > 0.0 && gap <= t.sight_tiles && line_of_sight(ship, e.pos, b.officer.pos);
    b.enemies[i].cooldown_s = (b.enemies[i].cooldown_s - dt).max(0.0);
    b.enemies[i].repath_s -= dt;
    if t.preferred_tiles <= 0.0 {
        engineer(b, ship, live, i, &t, sees && gap < FLEE_TILES, dt, events);
    } else {
        fighter(b, ship, live, i, &t, sees, dt, events);
    }
}

/// The room's air and fire, by the same harm rules as ship crew.
fn breathe(b: &mut Boarding, ship: &Ship, i: usize, dt: f64, events: &mut Vec<EventKind>) {
    let Some(z) = ship.zone_at(b.enemies[i].pos) else {
        return;
    };
    let volume = ship.layout().zones[z].volume_m3;
    let harm = crate::ship::crew_harm(&ship.layout().tuning.crew, &ship.zones()[z], volume) * dt;
    if harm > 0.0 {
        b.enemies[i].health -= harm;
        if b.enemies[i].health <= 0.0 {
            // Reuse the hit path so the kill is reported once, consistently.
            b.enemies[i].health = 1e-9;
            shoot::hurt(b, Shooter::Enemy(i), 1.0, events);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fighter(
    b: &mut Boarding,
    ship: &mut Ship,
    live: &[bool],
    i: usize,
    t: &EnemyTuning,
    sees: bool,
    dt: f64,
    events: &mut Vec<EventKind>,
) {
    let officer = b.officer.pos;
    if sees {
        let e = &mut b.enemies[i];
        e.state = EnemyState::Engage;
        e.last_seen = Some(officer);
        e.aim = libm::atan2(officer.1 - e.pos.1, officer.0 - e.pos.0);
        let gap = dist(e.pos, officer);
        if gap > t.preferred_tiles + 0.5 {
            walk_to(b, ship, live, i, officer, t.speed_tiles_s, dt);
        } else if gap < t.preferred_tiles - 1.0 {
            step_away(b, ship, live, i, officer, t.speed_tiles_s, dt);
        }
        if b.enemies[i].cooldown_s <= 0.0 && gap <= t.range_tiles {
            b.enemies[i].cooldown_s = t.interval_s;
            let angle = b.enemies[i].aim + spread(b, t.spread_deg);
            let from = b.enemies[i].pos;
            shoot::fire(
                b,
                ship,
                Shooter::Enemy(i),
                from,
                angle,
                shoot::Round {
                    range: t.range_tiles,
                    damage: t.damage,
                },
                events,
            );
        }
        return;
    }
    search(b, ship, live, i, t, dt);
}

/// Not seeing the officer: go where they were last seen, else back to post.
fn search(b: &mut Boarding, ship: &Ship, live: &[bool], i: usize, t: &EnemyTuning, dt: f64) {
    let target = match b.enemies[i].last_seen {
        Some(p) if dist(b.enemies[i].pos, p) > 0.6 => p,
        _ => {
            b.enemies[i].last_seen = None;
            b.enemies[i].state = EnemyState::Guard;
            b.enemies[i].post
        }
    };
    if dist(b.enemies[i].pos, target) > 0.3 {
        walk_to(b, ship, live, i, target, t.speed_tiles_s, dt);
    }
}

#[allow(clippy::too_many_arguments)]
fn engineer(
    b: &mut Boarding,
    ship: &mut Ship,
    live: &[bool],
    i: usize,
    t: &EnemyTuning,
    threatened: bool,
    dt: f64,
    events: &mut Vec<EventKind>,
) {
    if threatened {
        b.enemies[i].state = EnemyState::Flee;
        b.enemies[i].work_s = 0.0;
        let officer = b.officer.pos;
        step_away(b, ship, live, i, officer, t.speed_tiles_s, dt);
        return;
    }
    let Some((job, spot)) = next_job(ship, live) else {
        b.enemies[i].state = EnemyState::Guard;
        let post = b.enemies[i].post;
        walk_to(b, ship, live, i, post, t.speed_tiles_s, dt);
        return;
    };
    b.enemies[i].state = EnemyState::Repair;
    if dist(b.enemies[i].pos, spot) > 1.0 {
        walk_to(b, ship, live, i, spot, t.speed_tiles_s, dt);
        return;
    }
    b.enemies[i].work_s += dt;
    if b.enemies[i].work_s >= REPAIR_S {
        b.enemies[i].work_s = 0.0;
        match job {
            Job::Conduit(c) => {
                let _ = ship.apply(&ShipCommand::RepairConduit { conduit: c }, events);
            }
            Job::System(s) => ship.repair_system(s, events),
        }
    }
}

#[derive(Clone, Copy)]
enum Job {
    Conduit(usize),
    System(usize),
}

/// The first cut conduit (worked on at a walkable point along it), else the
/// first broken system.
fn next_job(ship: &Ship, live: &[bool]) -> Option<(Job, (f64, f64))> {
    let layout = ship.layout();
    for (c, state) in ship.conduits().iter().enumerate() {
        if !state.intact {
            let spot = layout.conduits[c]
                .points
                .iter()
                .copied()
                .find(|p| grid::walkable(ship, live, tile_of(*p)));
            if let Some(p) = spot {
                return Some((Job::Conduit(c), p));
            }
        }
    }
    ship.systems()
        .iter()
        .position(super::super::ship::SystemState::broken)
        .map(|s| (Job::System(s), layout.systems[s].pos))
}

/// Follows a tile path toward `target`, re-planning every `REPATH_S`.
fn walk_to(
    b: &mut Boarding,
    ship: &Ship,
    live: &[bool],
    i: usize,
    target: (f64, f64),
    speed: f64,
    dt: f64,
) {
    let e = &mut b.enemies[i];
    if e.repath_s <= 0.0 || e.path.is_empty() {
        e.repath_s = REPATH_S;
        e.path = grid::path(ship, live, tile_of(e.pos), tile_of(target)).unwrap_or_default();
    }
    let next = e.path.first().map_or(target, |t| centre_of(*t));
    let gap = dist(e.pos, next);
    if gap < 0.1 {
        if !e.path.is_empty() {
            e.path.remove(0);
        }
        return;
    }
    let step = (speed * dt).min(gap);
    let delta = (
        (next.0 - e.pos.0) / gap * step,
        (next.1 - e.pos.1) / gap * step,
    );
    e.pos = grid::slide(ship, live, e.pos, delta, UNIT_RADIUS);
}

/// Backs straight away from `from`.
fn step_away(
    b: &mut Boarding,
    ship: &Ship,
    live: &[bool],
    i: usize,
    from: (f64, f64),
    speed: f64,
    dt: f64,
) {
    let e = &mut b.enemies[i];
    let gap = dist(e.pos, from).max(1e-6);
    let delta = (
        (e.pos.0 - from.0) / gap * speed * dt,
        (e.pos.1 - from.1) / gap * speed * dt,
    );
    e.pos = grid::slide(ship, live, e.pos, delta, UNIT_RADIUS);
    e.path.clear();
}
