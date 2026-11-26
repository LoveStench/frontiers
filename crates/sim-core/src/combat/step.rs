//! One combat step, split around the ships' own step: `prepare` (orders and
//! power requests) runs before the ships step, `resolve` (movement, shields,
//! weapons, outcome) after, so weapons use the power the grid just granted.

use sim_data::systems::{Category, Role};

use super::{Combat, CombatSide, Outcome, RangeOrder, bot, max_shield, volley};
use crate::event::EventKind;
use crate::ship::damage::wrap_deg;
use crate::ship::{Ship, is_combat};

/// Bots choose orders, then every combat system's power request is set
/// from its side's energy split.
pub fn prepare(combat: &mut Combat, ships: &mut [Ship]) {
    if combat.outcome.is_some() {
        for ship in ships.iter_mut() {
            set_demands(ship, [0.0; 3]);
        }
        return;
    }
    for s in 0..2.min(ships.len()) {
        bot::act(combat, s, &mut ships[s]);
        let shares = shares(combat.sides[s].orders.split);
        set_demands(&mut ships[s], shares);
    }
}

/// Split percentages as fractions summing to 1.
fn shares(split: [u8; 3]) -> [f64; 3] {
    let total: f64 = split.iter().map(|p| f64::from(*p)).sum();
    if total <= 0.0 {
        return [0.0; 3];
    }
    split.map(|p| f64::from(p) / total)
}

/// Each category gets its share of the ship's whole combat draw, capped at
/// what its own systems can take, spread over them in proportion.
fn set_demands(ship: &mut Ship, shares: [f64; 3]) {
    let categories = [Category::Weapon, Category::Engine, Category::Shield];
    let total: f64 = ship
        .layout()
        .systems
        .iter()
        .filter(|s| is_combat(s.def.category))
        .map(|s| s.def.draw_w)
        .sum();
    for (category, share) in categories.iter().zip(shares) {
        let max: f64 = ship
            .layout()
            .systems
            .iter()
            .filter(|s| s.def.category == *category)
            .map(|s| s.def.draw_w)
            .sum();
        let fraction = if max > 0.0 {
            (total * share / max).min(1.0)
        } else {
            0.0
        };
        let targets: Vec<(usize, f64)> = ship
            .layout()
            .systems
            .iter()
            .enumerate()
            .filter(|(_, s)| s.def.category == *category)
            .map(|(i, s)| (i, s.def.draw_w * fraction))
            .collect();
        for (i, watts) in targets {
            ship.set_demand(i, watts);
        }
    }
}

/// Share of full output a combat system delivers this step (0 if unpowered,
/// broken, tripped or asking for nothing).
#[must_use]
pub fn output(ship: &Ship, system: usize) -> f64 {
    let def = &ship.layout().systems[system].def;
    let state = &ship.systems()[system];
    if !state.powered || state.broken() || state.tripped || def.draw_w <= 0.0 {
        return 0.0;
    }
    state.demand_w / def.draw_w
}

/// Helm skill on movement: full when the helm post is manned.
fn helm(ship: &Ship) -> f64 {
    let unmanned = ship.layout().tuning.crew.unmanned_efficiency;
    let post = ship
        .layout()
        .systems
        .iter()
        .position(|s| s.def.post == Some(Role::Helm));
    post.map_or(1.0, |p| {
        if ship.systems()[p].manned {
            1.0
        } else {
            unmanned
        }
    })
}

/// Movement, shields, weapons and the outcome for one step.
pub fn resolve(combat: &mut Combat, ships: &mut [Ship], dt: f64, events: &mut Vec<EventKind>) {
    if combat.outcome.is_some() || ships.len() < 2 {
        return;
    }
    move_ships(combat, ships, dt);
    for s in 0..2 {
        shields(&mut combat.sides[s], &ships[s], dt, events);
    }
    volley::fire_all(combat, ships, dt, events);
    combat.elapsed_s += dt;
    decide_outcome(combat, ships, events);
}

fn move_ships(combat: &mut Combat, ships: &[Ship], dt: f64) {
    let tuning = &ships[0].layout().tuning.combat;
    let mut closing = 0.0;
    for (side, ship) in combat.sides.iter_mut().zip(ships) {
        let (thrust, turn) = engines(ship);
        let effort = helm(ship);
        closing += match side.orders.range {
            RangeOrder::Close => thrust * effort,
            RangeOrder::Open => -thrust * effort,
            RangeOrder::Hold => 0.0,
        };
        let gap = wrap_deg(side.orders.facing.target_bearing_deg() - side.bearing_deg);
        let step = (turn * effort * dt).min(gap.abs());
        side.bearing_deg = wrap_deg(side.bearing_deg + step.copysign(gap));
    }
    combat.range_m = (combat.range_m - closing * dt).clamp(tuning.min_range_m, tuning.max_range_m);
}

/// (range change m/s, turn deg/s) the ship's engines deliver this step.
fn engines(ship: &Ship) -> (f64, f64) {
    let mut out = (0.0, 0.0);
    for (i, s) in ship.layout().systems.iter().enumerate() {
        if s.def.category == Category::Engine {
            let o = output(ship, i);
            out.0 += s.def.thrust_m_s * o;
            out.1 += s.def.turn_deg_s * o;
        }
    }
    out
}

/// Regenerates shields with the power they get; unpowered shields collapse.
fn shields(side: &mut CombatSide, ship: &Ship, dt: f64, events: &mut Vec<EventKind>) {
    let mut regen = 0.0;
    let mut up = false;
    for (i, s) in ship.layout().systems.iter().enumerate() {
        if s.def.category == Category::Shield {
            let o = output(ship, i);
            up |= o > 0.0;
            regen += s.def.shield_regen_per_s * o;
        }
    }
    let was_up = side.shield_hp > 0.0;
    side.shield_hp = if up {
        (side.shield_hp + regen * dt).min(max_shield(ship))
    } else {
        0.0
    };
    if was_up && side.shield_hp <= 0.0 {
        events.push(EventKind::ShieldDown { ship: ship.tag() });
    }
}

/// A ship is beaten when its hull falls to the threshold or its crew is gone.
fn decide_outcome(combat: &mut Combat, ships: &[Ship], events: &mut Vec<EventKind>) {
    let limit = ships[0].layout().tuning.combat.defeat_hull_fraction;
    let beaten = |s: &Ship| s.hull_fraction() <= limit || s.crew_alive() == 0;
    let (a, b) = (beaten(&ships[0]), beaten(&ships[1]));
    let timed_out = combat.elapsed_s >= ships[0].layout().tuning.combat.max_duration_s;
    let outcome = match (a, b) {
        (true, true) => Some(Outcome::Draw),
        (true, false) => Some(Outcome::Won(1)),
        (false, true) => Some(Outcome::Won(0)),
        (false, false) => timed_out.then_some(Outcome::Draw),
    };
    if let Some(o) = outcome {
        combat.outcome = Some(o);
        let winner = match o {
            Outcome::Won(s) => s,
            Outcome::Draw => u8::MAX,
        };
        events.push(EventKind::CombatEnded { winner });
    }
}
