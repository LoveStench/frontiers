use super::*;
use crate::ship::Ship;
use crate::time::{HOURS_PER_DAY, TICKS_PER_HOUR};
use sim_data::Content;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn sim(seed: u64) -> Sim {
    Sim::new(GenConfig::with_seed(seed), &content()).unwrap_or_else(|e| panic!("{e}"))
}

fn skiff() -> Ship {
    Ship::from_scenario(&content(), "skiff_debug", 1, 0).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn sim_new_invalid_config_is_refused() {
    let config = GenConfig {
        systems: 0,
        ..GenConfig::with_seed(1)
    };
    assert!(Sim::new(config, &content()).is_err());
}

#[test]
fn sim_step_hour_advances_clock_one_hour() {
    let mut s = sim(1);
    s.step_hour();
    assert_eq!(s.clock(), Tick(TICKS_PER_HOUR));
}

#[test]
fn sim_new_generates_the_galaxy_and_logs_it() {
    let s = sim(1);
    assert_eq!(s.galaxy().systems.len(), 60);
    assert!(matches!(
        s.log().since(crate::event::EventId(0))[0].kind,
        EventKind::GalaxyGenerated { systems: 60, .. }
    ));
}

#[test]
fn sim_step_days_leaves_galaxy_unchanged() {
    let mut s = sim(1);
    let before = s.galaxy().clone();
    s.step_hours(HOURS_PER_DAY * 2 + 5);
    assert_eq!(s.galaxy(), &before);
}

#[test]
fn sim_same_seed_same_hash_after_steps() {
    let (mut a, mut b) = (sim(9), sim(9));
    a.step_hours(500);
    b.step_hours(500);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn sim_different_seed_different_hash() {
    let (mut a, mut b) = (sim(9), sim(10));
    a.step_hours(10);
    b.step_hours(10);
    assert_ne!(a.state_hash(), b.state_hash());
}

#[test]
fn sim_zero_hours_changes_nothing() {
    let mut s = sim(4);
    let before = s.state_hash();
    s.step_hours(0);
    assert_eq!(s.state_hash(), before);
}

#[test]
fn sim_bubble_hour_by_ticks_matches_jump_for_galaxy() {
    let mut jumped = sim(3);
    jumped.step_hours(2);
    let mut ticked = sim(3);
    ticked.open_bubble(skiff());
    ticked.step_hours(2);
    ticked.close_bubble();
    assert_eq!(ticked.clock(), jumped.clock());
    assert_eq!(ticked.galaxy(), jumped.galaxy());
}

#[test]
fn sim_step_tick_advances_one_tick() {
    let mut s = sim(1);
    s.open_bubble(skiff());
    s.step_tick();
    assert_eq!(s.clock(), Tick(1));
}

#[test]
fn sim_bubble_changes_hash() {
    let plain = sim(2);
    let mut with_ship = sim(2);
    with_ship.open_bubble(skiff());
    assert_ne!(plain.state_hash(), with_ship.state_hash());
}

#[test]
fn sim_ship_command_without_bubble_is_refused() {
    let mut s = sim(1);
    let result = s.apply_ship(0, &ShipCommand::StartFire { zone: 0 });
    assert!(result.is_err());
}

#[test]
fn sim_hour_after_closing_bubble_mid_hour_lands_on_boundary() {
    let mut s = sim(1);
    s.open_bubble(skiff());
    s.step_ticks(10);
    s.close_bubble();
    s.step_hour();
    assert_eq!(s.clock(), Tick(TICKS_PER_HOUR));
}
