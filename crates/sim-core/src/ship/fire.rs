//! Fire (DESIGN.md §11): per-zone intensity that burns O₂ into CO₂ and heat,
//! grows while there is oxygen, dies without it, spreads through open doors,
//! and starts on its own in very hot rooms.

use std::sync::Arc;

use super::atmos::add_heat;
use super::{DoorState, Ship, chance, idx};
use crate::event::EventKind;

/// Starts a fire in zone `z` if it has none and enough oxygen to burn.
pub fn ignite(ship: &mut Ship, z: usize, events: &mut Vec<EventKind>) {
    let fire = &ship.layout.tuning.fire;
    let zone = &ship.zones[z];
    let o2_kpa = zone.kpa(zone.gas.o2, ship.layout.zones[z].volume_m3);
    if zone.fire <= 0.0 && o2_kpa >= fire.min_o2_kpa {
        ship.zones[z].fire = fire.ignite_intensity;
        events.push(EventKind::FireStarted {
            ship: ship.tag,
            zone: idx(z),
        });
    }
}

/// One step: burn and grow or decay every fire, then spread and autoignite.
pub fn step(ship: &mut Ship, events: &mut Vec<EventKind>) {
    for z in 0..ship.zones.len() {
        if ship.zones[z].fire > 0.0 {
            burn(ship, z, events);
        }
    }
    spread(ship, events);
    autoignite(ship, events);
}

fn burn(ship: &mut Ship, z: usize, events: &mut Vec<EventKind>) {
    let dt = ship.dt;
    let layout = Arc::clone(&ship.layout);
    let t = &layout.tuning.fire;
    let volume = layout.zones[z].volume_m3;
    let zone = &mut ship.zones[z];
    let o2_kpa = zone.kpa(zone.gas.o2, volume);
    if o2_kpa < t.min_o2_kpa {
        let starved = 1.0 + (t.min_o2_kpa - o2_kpa) / t.min_o2_kpa;
        zone.fire -= t.decay_per_s * starved * dt;
    } else {
        zone.fire += t.growth_per_s * (1.0 - zone.fire) * dt;
    }
    let burned = zone
        .gas
        .o2
        .min(t.burn_o2_mol_per_s * zone.fire.max(0.0) * dt);
    zone.gas.o2 -= burned;
    zone.gas.co2 += burned;
    add_heat(&layout, &mut ship.zones, z, burned * t.heat_per_mol_o2_j);
    put_out_if_small(ship, z, events);
}

/// Ends a fire whose intensity fell below the tuning's threshold.
pub fn put_out_if_small(ship: &mut Ship, z: usize, events: &mut Vec<EventKind>) {
    if ship.zones[z].fire > 0.0 && ship.zones[z].fire < ship.layout.tuning.fire.out_below {
        ship.zones[z].fire = 0.0;
        events.push(EventKind::FireOut {
            ship: ship.tag,
            zone: idx(z),
        });
    }
}

fn spread(ship: &mut Ship, events: &mut Vec<EventKind>) {
    let dt = ship.dt;
    let layout = Arc::clone(&ship.layout);
    let per_s = layout.tuning.fire.spread_per_s;
    for (d, door) in layout.doors.iter().enumerate() {
        let Some(b) = door.b else { continue };
        if ship.doors[d] != DoorState::Open {
            continue;
        }
        for (from, to) in [(door.a, b), (b, door.a)] {
            let intensity = ship.zones[from].fire;
            if intensity > 0.0
                && ship.zones[to].fire <= 0.0
                && chance(&mut ship.rng, per_s * intensity, dt)
            {
                ignite(ship, to, events);
            }
        }
    }
}

fn autoignite(ship: &mut Ship, events: &mut Vec<EventKind>) {
    let threshold = ship.layout.tuning.fire.autoignite_k;
    for z in 0..ship.zones.len() {
        if ship.zones[z].temp_k > threshold {
            ignite(ship, z, events);
        }
    }
}
