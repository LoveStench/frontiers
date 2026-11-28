//! Golden hash with a ship bubble (CLAUDE.md "Determinism tests").
//!
//! Opens the Skiff debug scenario, starts a fire, breaches a room, orders a
//! crew member to fight the fire, and runs 10 game minutes at 20 Hz. Covers
//! the f64 ship sim (libm, gas flow, fire, power, crew) on both platforms.
//! The pinned value also changes when ship content or tuning in `data/`
//! changes; any change must be deliberate and explained in the commit.

use sim_core::ship::{Order, Ship, ShipCommand};
use sim_core::time::TICKS_PER_SECOND;
use sim_core::{GenConfig, Sim};
use sim_data::Content;

const SEED: u64 = 0x00F0_57E1_2026_0002;
const MINUTES: u64 = 10;
const GOLDEN_SHIP_HASH: u64 = 0xA6CF_67F7_0A3E_CDC0;

fn zone_of(sim: &Sim, room: &str) -> usize {
    let layout = sim.ship(0).unwrap_or_else(|| panic!("no bubble")).layout();
    let r = layout.room_index(room).unwrap_or_else(|e| panic!("{e}"));
    layout.rooms[r].zones[0]
}

#[test]
fn golden_ship_hash_ten_minutes_matches_pinned_value() {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(GenConfig::with_seed(SEED), &content).unwrap_or_else(|e| panic!("{e}"));
    let ship =
        Ship::from_scenario(&content, "skiff_debug", SEED, 0).unwrap_or_else(|e| panic!("{e}"));
    sim.open_bubble(ship);
    let (cargo, quarters) = (zone_of(&sim, "cargo"), zone_of(&sim, "quarters"));
    for command in [
        ShipCommand::StartFire { zone: cargo },
        ShipCommand::Breach {
            zone: quarters,
            area_m2: 0.02,
        },
        ShipCommand::Order {
            crew: 1,
            order: Order::FightFire(cargo),
        },
    ] {
        sim.apply_ship(0, &command)
            .unwrap_or_else(|e| panic!("{e}"));
    }
    sim.step_ticks(MINUTES * 60 * TICKS_PER_SECOND);
    let hash = sim.state_hash();
    assert_eq!(
        hash,
        GOLDEN_SHIP_HASH,
        "golden ship hash changed: got {hash:#018X} ({} events)",
        sim.log().len()
    );
}
