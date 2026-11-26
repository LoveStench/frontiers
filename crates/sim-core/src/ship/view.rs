//! A read-only view of a ship for the front end: derived readings (kPa, °C,
//! powered rooms) next to the shared, immutable layout.

use std::sync::Arc;

use sim_data::systems::{Category, Role};

use super::crew::Order;
use super::layout::Layout;
use super::{ConduitState, DoorState, Ship, SystemState, power};

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneView {
    pub o2_kpa: f64,
    pub co2_kpa: f64,
    pub pressure_kpa: f64,
    pub temp_c: f64,
    pub fire: f64,
    pub breach_m2: f64,
    /// On a grid with a working power source.
    pub powered: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrewView {
    pub name: String,
    pub role: Role,
    pub zone: usize,
    pub pos: (f64, f64),
    pub health: f64,
    pub alive: bool,
    pub order: Order,
    pub moving: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShipView {
    pub layout: Arc<Layout>,
    pub zones: Vec<ZoneView>,
    pub doors: Vec<DoorState>,
    pub conduits: Vec<ConduitState>,
    pub systems: Vec<SystemState>,
    pub crew: Vec<CrewView>,
    /// Structure points per room.
    pub room_hp: Vec<f64>,
    /// Hull as a share of full, 0..=1.
    pub hull: f64,
    pub battery_j: f64,
    pub battery_capacity_j: f64,
}

impl ShipView {
    #[must_use]
    pub fn of(ship: &Ship) -> Self {
        let live = live_rooms(ship);
        let layout = Arc::clone(&ship.layout);
        let zones = ship
            .zones
            .iter()
            .zip(&layout.zones)
            .map(|(z, s)| ZoneView {
                o2_kpa: z.kpa(z.gas.o2, s.volume_m3),
                co2_kpa: z.kpa(z.gas.co2, s.volume_m3),
                pressure_kpa: z.pressure_kpa(s.volume_m3),
                temp_c: z.temp_k - 273.15,
                fire: z.fire,
                breach_m2: z.breach_m2,
                powered: live[s.room],
            })
            .collect();
        let (battery_j, battery_capacity_j) = batteries(ship);
        Self {
            layout,
            zones,
            doors: ship.doors.clone(),
            conduits: ship.conduits.clone(),
            systems: ship.systems.clone(),
            crew: ship.crew.iter().map(crew_view).collect(),
            room_hp: ship.room_hp.clone(),
            hull: ship.hull_fraction(),
            battery_j,
            battery_capacity_j,
        }
    }
}

fn crew_view(c: &super::Crew) -> CrewView {
    CrewView {
        name: c.name.clone(),
        role: c.role,
        zone: c.zone,
        pos: c.pos,
        health: c.health,
        alive: c.alive,
        order: c.order,
        moving: c.is_moving(),
    }
}

/// Rooms on a grid that has an online reactor or a charged battery.
#[must_use]
pub fn live_rooms(ship: &Ship) -> Vec<bool> {
    let grids = power::grids(ship);
    let mut live_grid = vec![false; grids.len()];
    for (s, system) in ship.layout.systems.iter().enumerate() {
        let state = &ship.systems[s];
        let source = match system.def.category {
            Category::Reactor => !state.tripped,
            Category::Battery => !state.tripped && state.charge_j > 0.0,
            _ => false,
        };
        if source {
            live_grid[grids[system.room]] = true;
        }
    }
    grids.iter().map(|g| live_grid[*g]).collect()
}

fn batteries(ship: &Ship) -> (f64, f64) {
    ship.layout
        .systems
        .iter()
        .zip(&ship.systems)
        .filter(|(s, _)| s.def.category == Category::Battery)
        .fold((0.0, 0.0), |(j, cap), (s, st)| {
            (j + st.charge_j, cap + s.def.capacity_j)
        })
}
