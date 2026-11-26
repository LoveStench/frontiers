//! Power grid (DESIGN.md §11): rooms joined by conduits form grids; reactors
//! and batteries in a grid supply its consumers in priority order, shedding
//! the least important first. A cut conduit or open breaker splits a grid.

use sim_data::systems::Category;

use super::{Ship, idx};
use crate::event::EventKind;

/// Grid id per room: rooms that can share power have the same id.
#[must_use]
pub fn grids(ship: &Ship) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..ship.layout.rooms.len()).collect();
    for (c, state) in ship.layout.conduits.iter().zip(&ship.conduits) {
        if state.carries() {
            let (a, b) = (find(&mut parent, c.from), find(&mut parent, c.to));
            parent[a.max(b)] = a.min(b);
        }
    }
    (0..parent.len()).map(|r| find(&mut parent, r)).collect()
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Efficiency of a system: full if it has no post or is manned.
#[must_use]
pub fn efficiency(ship: &Ship, s: usize) -> f64 {
    let manned_or_free = ship.layout.systems[s].def.post.is_none() || ship.systems[s].manned;
    if manned_or_free {
        1.0
    } else {
        ship.layout.tuning.crew.unmanned_efficiency
    }
}

/// One step: allocate power in every grid, charge or drain batteries.
pub fn step(ship: &mut Ship, events: &mut Vec<EventKind>) {
    let grid_of_room = grids(ship);
    let mut roots: Vec<usize> = grid_of_room.clone();
    roots.sort_unstable();
    roots.dedup();
    for root in roots {
        let members: Vec<usize> = (0..ship.layout.systems.len())
            .filter(|&s| grid_of_room[ship.layout.systems[s].room] == root)
            .collect();
        step_grid(ship, &members, events);
    }
}

fn is_source(category: Category) -> bool {
    matches!(category, Category::Reactor | Category::Battery)
}

fn step_grid(ship: &mut Ship, members: &[usize], events: &mut Vec<EventKind>) {
    let dt = ship.dt;
    let mut generated = 0.0;
    let mut battery_out = 0.0;
    for &s in members {
        let def = &ship.layout.systems[s].def;
        let state = &ship.systems[s];
        let working = !state.tripped && !state.broken();
        match def.category {
            Category::Reactor if working => generated += def.output_w * efficiency(ship, s),
            Category::Battery if working => {
                battery_out += def.max_discharge_w.min(state.charge_j / dt)
            }
            _ => {}
        }
    }
    let used = grant_consumers(ship, members, generated + battery_out, events);
    settle_batteries(ship, members, generated - used);
    for &s in members {
        if is_source(ship.layout.systems[s].def.category) {
            ship.systems[s].powered = !ship.systems[s].tripped && !ship.systems[s].broken();
        }
    }
}

/// Powers consumers in priority order while supply lasts. Returns watts used.
fn grant_consumers(
    ship: &mut Ship,
    members: &[usize],
    supply: f64,
    events: &mut Vec<EventKind>,
) -> f64 {
    let mut consumers: Vec<usize> = members
        .iter()
        .copied()
        .filter(|&s| !is_source(ship.layout.systems[s].def.category))
        .collect();
    consumers.sort_by_key(|&s| (ship.layout.systems[s].def.priority, s));
    let mut left = supply;
    for s in consumers {
        let state = &ship.systems[s];
        let draw = state.demand_w;
        let on = !state.tripped && !state.broken() && draw <= left;
        if on {
            left -= draw;
        }
        if ship.systems[s].powered != on {
            ship.systems[s].powered = on;
            events.push(EventKind::PowerChanged {
                ship: ship.tag,
                system: idx(s),
                on,
            });
        }
    }
    supply - left
}

/// Surplus watts charge batteries; a deficit drains them, in system order.
fn settle_batteries(ship: &mut Ship, members: &[usize], mut surplus_w: f64) {
    let dt = ship.dt;
    for &s in members {
        let def = &ship.layout.systems[s].def;
        if def.category != Category::Battery || ship.systems[s].tripped || ship.systems[s].broken()
        {
            continue;
        }
        let state = &mut ship.systems[s];
        if surplus_w >= 0.0 {
            let charge = surplus_w
                .min(def.max_charge_w)
                .min((def.capacity_j - state.charge_j) / dt);
            state.charge_j += charge * dt;
            surplus_w -= charge;
        } else {
            let drain = (-surplus_w)
                .min(def.max_discharge_w)
                .min(state.charge_j / dt);
            state.charge_j -= drain * dt;
            surplus_w += drain;
        }
    }
}
