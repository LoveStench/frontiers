//! Shots and grenades: hitscan rays that stop at walls, closed doors or the
//! first unit they meet, may cut conduits they pass over, and incendiary
//! grenades that hurt everyone nearby and set the room on fire.

use super::grid::{self, RAY_STEP, line_of_sight, tile_of};
use super::{Boarding, EnemyState, Tracer};
use crate::event::EventKind;
use crate::ship::{Ship, ShipCommand, chance_p};

/// Unit radius for hits, tiles.
pub const UNIT_RADIUS: f64 = 0.3;

/// Who fired: the officer, or an enemy by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shooter {
    Officer,
    Enemy(usize),
}

impl Shooter {
    fn unit(self) -> u8 {
        match self {
            Shooter::Officer => 0,
            Shooter::Enemy(i) => u8::try_from(i + 1).unwrap_or(u8::MAX),
        }
    }
}

/// Fires one round from `from` along `angle` (spread already applied).
/// A round's reach and damage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    pub range: f64,
    pub damage: f64,
}

pub fn fire(
    b: &mut Boarding,
    ship: &mut Ship,
    by: Shooter,
    from: (f64, f64),
    angle: f64,
    round: Round,
    events: &mut Vec<EventKind>,
) {
    let (range, damage) = (round.range, round.damage);
    let dir = (libm::cos(angle), libm::sin(angle));
    let mut cut = vec![false; ship.layout().conduits.len()];
    let mut end = from;
    let mut travelled = 0.0;
    events.push(EventKind::ShotFired { unit: by.unit() });
    while travelled < range {
        travelled += RAY_STEP;
        let p = (from.0 + dir.0 * travelled, from.1 + dir.1 * travelled);
        end = p;
        if !grid::bullet_passes(ship, tile_of(p)) {
            break;
        }
        cross_conduits(b, ship, p, &mut cut, events);
        if let Some(target) = unit_at(b, by, p) {
            hurt(b, target, damage, events);
            break;
        }
    }
    b.tracers.push(Tracer {
        from,
        to: end,
        unit: by.unit(),
        age_s: 0.0,
    });
}

/// The unit (other than the shooter) whose body contains `p`.
fn unit_at(b: &Boarding, by: Shooter, p: (f64, f64)) -> Option<Shooter> {
    let near = |q: (f64, f64)| {
        (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1) < UNIT_RADIUS * UNIT_RADIUS
    };
    if by != Shooter::Officer && b.officer.health > 0.0 && near(b.officer.pos) {
        return Some(Shooter::Officer);
    }
    b.enemies
        .iter()
        .enumerate()
        .find(|(i, e)| by != Shooter::Enemy(*i) && e.state != EnemyState::Dead && near(e.pos))
        .map(|(i, _)| Shooter::Enemy(i))
}

/// Each conduit a shot passes over gets one roll to be cut.
fn cross_conduits(
    b: &mut Boarding,
    ship: &mut Ship,
    p: (f64, f64),
    cut: &mut [bool],
    events: &mut Vec<EventKind>,
) {
    for (c, done) in cut.iter_mut().enumerate() {
        if *done || !ship.conduits()[c].intact {
            continue;
        }
        let points = &ship.layout().conduits[c].points;
        let over = points
            .windows(2)
            .any(|s| distance_to_segment(p, s[0], s[1]) < 0.12);
        if over {
            *done = true;
            if chance_p(&mut b.rng, b.tuning.conduit_hit_chance) {
                let _ = ship.apply(&ShipCommand::CutConduit { conduit: c }, events);
            }
        }
    }
}

#[must_use]
pub fn distance_to_segment(p: (f64, f64), a: (f64, f64), c: (f64, f64)) -> f64 {
    let (vx, vy) = (c.0 - a.0, c.1 - a.1);
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (qx, qy) = (a.0 + vx * t - p.0, a.1 + vy * t - p.1);
    libm::sqrt(qx * qx + qy * qy)
}

/// Applies damage: the officer's shield takes it first.
pub fn hurt(b: &mut Boarding, target: Shooter, damage: f64, events: &mut Vec<EventKind>) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let tenths = libm::round(damage * 10.0) as u32;
    match target {
        Shooter::Officer => {
            let o = &mut b.officer;
            let had_shield = o.shield > 0.0;
            let absorbed = o.shield.min(damage);
            o.shield -= absorbed;
            o.health = (o.health - (damage - absorbed)).max(0.0);
            o.since_hit_s = 0.0;
            events.push(EventKind::UnitHit {
                unit: 0,
                damage: tenths,
            });
            if had_shield && o.shield <= 0.0 {
                events.push(EventKind::ShieldBroken);
            }
        }
        Shooter::Enemy(i) => {
            let e = &mut b.enemies[i];
            if e.state == EnemyState::Dead {
                return;
            }
            e.health -= damage;
            let unit = Shooter::Enemy(i).unit();
            events.push(EventKind::UnitHit {
                unit,
                damage: tenths,
            });
            if e.health <= 0.0 {
                e.health = 0.0;
                e.state = EnemyState::Dead;
                e.path.clear();
                events.push(EventKind::UnitKilled { unit });
            }
        }
    }
}

/// Moves grenades and explodes the ones whose fuse has run out.
pub fn step_grenades(
    b: &mut Boarding,
    ship: &mut Ship,
    _live: &[bool],
    dt: f64,
    events: &mut Vec<EventKind>,
) {
    let speed = b.tuning.grenade.speed_tiles_s;
    let mut exploded = Vec::new();
    for (i, g) in b.grenades.iter_mut().enumerate() {
        let step = (speed * dt).min(g.travel_left);
        let next = (g.pos.0 + g.dir.0 * step, g.pos.1 + g.dir.1 * step);
        if step > 0.0 && grid::bullet_passes(ship, tile_of(next)) {
            g.pos = next;
            g.travel_left -= step;
        } else {
            g.travel_left = 0.0;
        }
        g.fuse_s -= dt;
        if g.fuse_s <= 0.0 {
            exploded.push(i);
        }
    }
    for i in exploded.into_iter().rev() {
        let g = b.grenades.remove(i);
        explode(b, ship, g.pos, events);
    }
}

fn explode(b: &mut Boarding, ship: &mut Ship, at: (f64, f64), events: &mut Vec<EventKind>) {
    let t = b.tuning.grenade.clone();
    let zone = ship.zone_at(at);
    events.push(EventKind::GrenadeExploded {
        zone: zone.map_or(u16::MAX, |z| u16::try_from(z).unwrap_or(u16::MAX)),
    });
    let falloff = |p: (f64, f64)| {
        let d = libm::sqrt((p.0 - at.0) * (p.0 - at.0) + (p.1 - at.1) * (p.1 - at.1));
        (d < t.radius_tiles && line_of_sight(ship, at, p))
            .then(|| t.damage * (1.0 - d / t.radius_tiles))
    };
    if let Some(d) = falloff(b.officer.pos) {
        hurt(b, Shooter::Officer, d, events);
    }
    for i in 0..b.enemies.len() {
        if b.enemies[i].state != EnemyState::Dead
            && let Some(d) = falloff(b.enemies[i].pos)
        {
            hurt(b, Shooter::Enemy(i), d, events);
        }
    }
    if let Some(z) = zone {
        let _ = ship.apply(&ShipCommand::StartFire { zone: z }, events);
    }
}
