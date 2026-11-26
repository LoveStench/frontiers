//! Weapons: charging, firing volleys, hit rolls, shields and hull damage.

use sim_data::systems::{Family, WeaponDef};

use super::step::output;
use super::{Combat, WeaponState};
use crate::event::EventKind;
use crate::ship::damage::{Side, hit_room, lane_rooms, wrap_deg};
use crate::ship::layout::WeaponArc;
use crate::ship::{Ship, chance_p};

/// Charges and fires every weapon on both sides (side 0 first).
pub fn fire_all(combat: &mut Combat, ships: &mut [Ship], dt: f64, events: &mut Vec<EventKind>) {
    for shooter in 0..2 {
        for w in 0..combat.sides[shooter].weapons.len() {
            let ready = charge(combat, &ships[shooter], shooter, w, dt);
            if ready && may_fire(combat, &ships[shooter], shooter, w) {
                fire(combat, ships, shooter, w, events);
            }
        }
    }
}

fn weapon_def(ship: &Ship, weapon: &WeaponState) -> Option<WeaponDef> {
    ship.layout().systems[weapon.system].def.weapon.clone()
}

/// Adds charge from the power the weapon gets (only with a gunner at the
/// post). Returns whether a volley is ready; charge never banks past one.
fn charge(combat: &mut Combat, ship: &Ship, side: usize, w: usize, dt: f64) -> bool {
    let weapon = &mut combat.sides[side].weapons[w];
    let Some(def) = weapon_def(ship, weapon) else {
        return false;
    };
    let manned = ship.systems()[weapon.system].manned;
    let rate = if manned {
        output(ship, weapon.system)
    } else {
        0.0
    };
    weapon.charge_s = (weapon.charge_s + rate * dt).min(def.charge_s * 2.0);
    weapon.charge_s >= def.charge_s
}

/// Fire at will, the enemy in the arc and in range, and ammunition left.
fn may_fire(combat: &Combat, ship: &Ship, side: usize, w: usize) -> bool {
    let s = &combat.sides[side];
    let weapon = &s.weapons[w];
    let system = &ship.layout().systems[weapon.system];
    let Some(def) = system.def.weapon.as_ref() else {
        return false;
    };
    let half = ship.layout().tuning.combat.arc_half_deg;
    let in_arc = match system.arc {
        Some(WeaponArc::Turret) => true,
        Some(arc) => wrap_deg(s.bearing_deg - arc.centre_deg()).abs() <= half,
        None => false,
    };
    s.orders.fire && in_arc && combat.range_m <= def.range_m && weapon.ammo != Some(0)
}

/// One volley: spend charge and ammo, heat the weapon's room, roll to hit,
/// then shields and hull.
fn fire(
    combat: &mut Combat,
    ships: &mut [Ship],
    shooter: usize,
    w: usize,
    events: &mut Vec<EventKind>,
) {
    let target = 1 - shooter;
    let weapon = &mut combat.sides[shooter].weapons[w];
    let Some(def) = weapon_def(&ships[shooter], weapon) else {
        return;
    };
    weapon.charge_s -= def.charge_s;
    weapon.ammo = weapon.ammo.map(|a| a.saturating_sub(1));
    let system = weapon.system;
    let zone = ships[shooter].layout().systems[system].zone;
    ships[shooter].add_heat(zone, def.volley_heat_j);
    events.push(EventKind::VolleyFired {
        ship: ships[shooter].tag(),
        system: u16::try_from(system).unwrap_or(u16::MAX),
    });
    let close = ships[shooter].layout().tuning.combat.hit_chance_close;
    let reach = (combat.range_m / def.range_m).clamp(0.0, 1.0);
    let p_hit = close + (def.accuracy_at_max - close) * reach;
    if !chance_p(&mut combat.rng, p_hit) {
        events.push(EventKind::VolleyMissed {
            ship: ships[target].tag(),
        });
        return;
    }
    land(combat, &mut ships[target], target, &def, events);
}

/// Shields absorb their share; the rest hits rooms along a random lane on
/// the side the target shows the shooter.
fn land(
    combat: &mut Combat,
    ship: &mut Ship,
    target: usize,
    def: &WeaponDef,
    events: &mut Vec<EventKind>,
) {
    let tuning = ship.layout().tuning.combat.clone();
    let absorb_share = match def.family {
        Family::Kinetic => tuning.shield_absorb_kinetic,
        Family::Energy => tuning.shield_absorb_energy,
    };
    let side = &mut combat.sides[target];
    let absorbed = side.shield_hp.min(def.damage * absorb_share);
    side.shield_hp -= absorbed;
    let through = def.damage - absorbed;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let tenths = |v: f64| libm::round(v * 10.0) as u32;
    events.push(EventKind::VolleyHit {
        ship: ship.tag(),
        absorbed: tenths(absorbed),
        hull: tenths(through),
    });
    if through <= 0.0 {
        return;
    }
    let facing = Side::facing(side.bearing_deg);
    #[allow(clippy::cast_precision_loss)]
    let lane = combat.rng.below(1_000_000) as f64 / 1_000_000.0;
    let mut damage = through;
    for room in lane_rooms(ship.layout(), facing, lane, def.penetration) {
        hit_room(ship, room, damage, events);
        damage *= tuning.penetration_falloff;
    }
}
