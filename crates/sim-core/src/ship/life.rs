//! What running systems do to their rooms: heat, oxygen, scrubbing, radiator
//! cooling and vent ducts; and overheating (DESIGN.md §11, heat and life support).

use std::sync::Arc;

use sim_data::systems::Category;

use super::atmos::{self, add_heat};
use super::{Ship, chance, fire, idx, power};
use crate::event::EventKind;

/// Radiators never cool a room below this, K.
const RADIATOR_FLOOR_K: f64 = 250.0;

/// One step of system effects, then overheating checks.
pub fn step(ship: &mut Ship, events: &mut Vec<EventKind>) {
    let dt = ship.dt;
    let layout = Arc::clone(&ship.layout);
    for (s, system) in layout.systems.iter().enumerate() {
        let state = &ship.systems[s];
        if state.tripped || state.broken() || !state.powered {
            continue;
        }
        let eff = power::efficiency(ship, s);
        let z = system.zone;
        let def = &system.def;
        // Combat systems heat in proportion to the power they are given.
        let load = if super::is_combat(def.category) && def.draw_w > 0.0 {
            state.demand_w / def.draw_w
        } else {
            1.0
        };
        add_heat(&layout, &mut ship.zones, z, def.heat_w * eff * load * dt);
        match def.category {
            Category::Electrolyser => ship.zones[z].gas.o2 += def.o2_mol_s * eff * dt,
            Category::Scrubber => {
                let gas = &mut ship.zones[z].gas;
                gas.co2 -= gas.co2.min(def.co2_mol_s * eff * dt);
            }
            Category::Radiator => cool(ship, z, def.cooling_w * eff * dt),
            Category::Vents => ducts(ship, z, def.duct_rate_per_s * eff),
            // Weapons, shields and engines act through the combat layer.
            Category::Reactor
            | Category::Battery
            | Category::Consumer
            | Category::Weapon
            | Category::Shield
            | Category::Engine => {}
        }
    }
    overheating(ship, events);
}

fn cool(ship: &mut Ship, z: usize, joules: f64) {
    let layout = Arc::clone(&ship.layout);
    let structure = layout.tuning.atmosphere.structure_heat_capacity_j_per_k_m3;
    let zone = &ship.zones[z];
    let c = zone.heat_capacity(layout.zones[z].volume_m3, structure);
    let room_above_floor = (zone.temp_k - RADIATOR_FLOOR_K).max(0.0) * c;
    add_heat(&layout, &mut ship.zones, z, -joules.min(room_above_floor));
}

/// Vent ducts mix every zone whose damper is open with the vents' zone.
/// A damper closes while its zone's pressure is below the tuning threshold,
/// so a breach does not drain the whole ship through the ducts.
fn ducts(ship: &mut Ship, hub: usize, rate: f64) {
    let dt = ship.dt;
    let layout = Arc::clone(&ship.layout);
    let close_below = layout.tuning.atmosphere.damper_close_kpa;
    let flow = atmos::relax(rate, dt);
    for z in 0..ship.zones.len() {
        let open = ship.zones[z].pressure_kpa(layout.zones[z].volume_m3) >= close_below;
        ship.zones[z].damper_open = open;
    }
    if !ship.zones[hub].damper_open {
        return;
    }
    for z in 0..ship.zones.len() {
        if z != hub && ship.zones[z].damper_open {
            atmos::exchange(&layout, &mut ship.zones, hub, z, flow, flow);
        }
    }
}

/// Trips systems whose room is too hot; restarts them once it cools; a
/// tripped system may start a fire.
fn overheating(ship: &mut Ship, events: &mut Vec<EventKind>) {
    let tag = ship.tag;
    let dt = ship.dt;
    let layout = Arc::clone(&ship.layout);
    let tuning = &layout.tuning.systems;
    for (s, system) in layout.systems.iter().enumerate() {
        let temp = ship.zones[system.zone].temp_k;
        let state = &mut ship.systems[s];
        if !state.tripped && temp > system.def.max_temp_k {
            state.tripped = true;
            events.push(EventKind::SystemOverheated {
                ship: tag,
                system: idx(s),
            });
        } else if state.tripped && temp < system.def.max_temp_k - tuning.overheat_reset_margin_k {
            state.tripped = false;
            events.push(EventKind::SystemRecovered {
                ship: tag,
                system: idx(s),
            });
        }
        if ship.systems[s].tripped && chance(&mut ship.rng, tuning.overheat_fire_chance_per_s, dt) {
            fire::ignite(ship, system.zone, events);
        }
    }
}
