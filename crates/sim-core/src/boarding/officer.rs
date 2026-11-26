//! The Security Officer: movement, guns, reloads, grenades, medkits, using
//! doors and breakers, the recharging shield, and the suit (immune to bad
//! air and vacuum, not to fire).

use std::f64::consts::PI;

use sim_data::boarding::{BoardingTuning, GunTuning};

use super::grid::{self, door_unlocked};
use super::shoot::{self, Shooter};
use super::{Boarding, Grenade, Gun, Officer, OfficerInput};
use crate::event::EventKind;
use crate::ship::{DoorState, Ship, ShipCommand};

pub fn spawn(pos: (f64, f64), t: &BoardingTuning) -> Officer {
    let gun = |g: &GunTuning| Gun {
        magazine: g.magazine,
        spares: (g.spare_magazines > 0).then_some(g.spare_magazines),
        cooldown_s: 0.0,
        reload_s: 0.0,
    };
    Officer {
        pos,
        aim: 0.0,
        health: t.officer.health,
        shield: t.officer.shield,
        since_hit_s: t.officer.shield_delay_s,
        weapon: 0,
        guns: [gun(&t.rifle), gun(&t.sidearm)],
        grenades: t.officer.grenades,
        medkits: t.officer.medkits,
    }
}

fn gun_tuning(t: &BoardingTuning, weapon: u8) -> &GunTuning {
    if weapon == 0 { &t.rifle } else { &t.sidearm }
}

/// A random spread angle within ±`deg` degrees, in radians.
pub fn spread(b: &mut Boarding, deg: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let u = b.rng.below(1_000_001) as f64 / 1_000_000.0;
    (u * 2.0 - 1.0) * deg * PI / 180.0
}

/// One step of the officer.
pub fn step(
    b: &mut Boarding,
    ship: &mut Ship,
    live: &[bool],
    input: OfficerInput,
    dt: f64,
    events: &mut Vec<EventKind>,
) {
    if b.officer.health <= 0.0 {
        return;
    }
    walk(b, ship, live, input, dt);
    b.officer.aim = input.aim;
    if let Some(w) = input.weapon.filter(|w| *w < 2 && *w != b.officer.weapon) {
        b.officer.guns[usize::from(b.officer.weapon)].reload_s = 0.0;
        b.officer.weapon = w;
    }
    if input.medkit {
        medkit(b, events);
    }
    tick_gun(b, dt);
    if input.reload {
        start_reload(b, events);
    }
    if input.fire {
        pull_trigger(b, ship, events);
    }
    if input.grenade {
        throw(b, events);
    }
    if input.use_ {
        use_nearest(b, ship, live, events);
    }
    suffer_fire(b, ship, dt);
    recharge(b, dt);
}

fn walk(b: &mut Boarding, ship: &Ship, live: &[bool], input: OfficerInput, dt: f64) {
    let len = libm::sqrt(input.move_x * input.move_x + input.move_y * input.move_y);
    if len <= 1e-9 {
        return;
    }
    let scale = b.tuning.officer.speed_tiles_s * dt / len.max(1.0);
    let delta = (input.move_x * scale, input.move_y * scale);
    b.officer.pos = grid::slide(
        ship,
        live,
        b.officer.pos,
        delta,
        b.tuning.officer.radius_tiles,
    );
}

fn medkit(b: &mut Boarding, events: &mut Vec<EventKind>) {
    let o = &mut b.officer;
    if o.medkits > 0 && o.health < b.tuning.officer.health {
        o.medkits -= 1;
        o.health = (o.health + b.tuning.officer.medkit_heal).min(b.tuning.officer.health);
        events.push(EventKind::MedkitUsed);
    }
}

fn tick_gun(b: &mut Boarding, dt: f64) {
    let w = b.officer.weapon;
    let full = gun_tuning(&b.tuning, w).magazine;
    let gun = &mut b.officer.guns[usize::from(w)];
    gun.cooldown_s = (gun.cooldown_s - dt).max(0.0);
    if gun.reload_s > 0.0 {
        gun.reload_s -= dt;
        if gun.reload_s <= 0.0 {
            gun.reload_s = 0.0;
            gun.magazine = full;
            gun.spares = gun.spares.map(|s| s.saturating_sub(1));
        }
    }
}

/// Starts a reload if the magazine is not full and a spare is left.
fn start_reload(b: &mut Boarding, events: &mut Vec<EventKind>) {
    let w = b.officer.weapon;
    let t = gun_tuning(&b.tuning, w).clone();
    let gun = &mut b.officer.guns[usize::from(w)];
    if gun.reload_s > 0.0 || gun.magazine >= t.magazine || gun.spares == Some(0) {
        return;
    }
    gun.reload_s = t.reload_s;
    events.push(EventKind::ReloadStarted { weapon: w });
}

fn pull_trigger(b: &mut Boarding, ship: &mut Ship, events: &mut Vec<EventKind>) {
    let w = b.officer.weapon;
    let t = gun_tuning(&b.tuning, w).clone();
    let gun = &b.officer.guns[usize::from(w)];
    if gun.reload_s > 0.0 || gun.cooldown_s > 0.0 {
        return;
    }
    if gun.magazine == 0 {
        start_reload(b, events);
        return;
    }
    let gun = &mut b.officer.guns[usize::from(w)];
    gun.magazine -= 1;
    gun.cooldown_s = t.interval_s;
    let angle = b.officer.aim + spread(b, t.spread_deg);
    let from = b.officer.pos;
    shoot::fire(
        b,
        ship,
        Shooter::Officer,
        from,
        angle,
        shoot::Round {
            range: t.range_tiles,
            damage: t.damage,
        },
        events,
    );
}

fn throw(b: &mut Boarding, events: &mut Vec<EventKind>) {
    if b.officer.grenades == 0 {
        return;
    }
    b.officer.grenades -= 1;
    let aim = b.officer.aim;
    b.grenades.push(Grenade {
        pos: b.officer.pos,
        dir: (libm::cos(aim), libm::sin(aim)),
        travel_left: b.tuning.grenade.throw_tiles,
        fuse_s: b.tuning.grenade.fuse_s,
    });
    events.push(EventKind::GrenadeThrown);
}

/// Something the officer can use, and its distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Usable {
    Door(usize),
    Breaker(usize),
}

/// The nearest door or breaker within reach of `pos`.
#[must_use]
pub fn nearest_usable(ship: &Ship, pos: (f64, f64), reach: f64) -> Option<Usable> {
    let dist =
        |p: (f64, f64)| libm::sqrt((p.0 - pos.0) * (p.0 - pos.0) + (p.1 - pos.1) * (p.1 - pos.1));
    let layout = ship.layout();
    let doors = layout
        .doors
        .iter()
        .enumerate()
        .map(|(i, d)| (dist(d.pos), Usable::Door(i)));
    let breakers = layout
        .conduits
        .iter()
        .enumerate()
        .filter_map(|(i, c)| Some((dist(*c.points.first()?), Usable::Breaker(i))));
    doors
        .chain(breakers)
        .filter(|(d, _)| *d <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, u)| u)
}

/// Opens or closes the nearest door (a locked door will not open), or flips
/// the nearest breaker.
fn use_nearest(b: &mut Boarding, ship: &mut Ship, live: &[bool], events: &mut Vec<EventKind>) {
    let command = match nearest_usable(ship, b.officer.pos, b.tuning.use_reach_tiles) {
        Some(Usable::Door(d)) => match ship.doors()[d] {
            DoorState::Open => Some(ShipCommand::SetDoor {
                door: d,
                state: DoorState::Closed,
            }),
            DoorState::Closed if door_unlocked(ship, live, d) => Some(ShipCommand::SetDoor {
                door: d,
                state: DoorState::Open,
            }),
            _ => None,
        },
        Some(Usable::Breaker(c)) => Some(ShipCommand::SetBreaker {
            conduit: c,
            closed: !ship.conduits()[c].breaker_closed,
        }),
        None => None,
    };
    if let Some(c) = command {
        let _ = ship.apply(&c, events);
        events.push(EventKind::Used);
    }
}

/// The suit keeps out bad air and vacuum, but fire still burns.
fn suffer_fire(b: &mut Boarding, ship: &Ship, dt: f64) {
    let Some(z) = ship.zone_at(b.officer.pos) else {
        return;
    };
    let burn = ship.layout().tuning.crew.harm_fire_per_s * ship.zones()[z].fire * dt;
    if burn > 0.0 {
        let o = &mut b.officer;
        let absorbed = o.shield.min(burn);
        o.shield -= absorbed;
        o.health = (o.health - (burn - absorbed)).max(0.0);
        o.since_hit_s = 0.0;
    }
}

fn recharge(b: &mut Boarding, dt: f64) {
    let t = &b.tuning.officer;
    let o = &mut b.officer;
    o.since_hit_s += dt;
    if o.since_hit_s >= t.shield_delay_s {
        o.shield = (o.shield + t.shield_regen_per_s * dt).min(t.shield);
    }
}
