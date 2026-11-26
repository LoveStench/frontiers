use super::*;
use crate::bubble::Bubble;
use crate::event::EventKind;
use crate::ship::{Order, ShipCommand};
use crate::time::TICKS_PER_SECOND;

fn duel(seed: u64) -> Bubble {
    let content = sim_data::Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Bubble::from_scenario(&content, "skiff_duel", seed, 0).unwrap_or_else(|e| panic!("{e}"))
}

fn combat(b: &Bubble) -> &Combat {
    b.combat.as_ref().unwrap_or_else(|| panic!("no fight"))
}

fn order(b: &mut Bubble, side: usize, command: CombatCommand) {
    b.combat
        .as_mut()
        .map(|c| c.command(side, command))
        .unwrap_or(Ok(()))
        .unwrap_or_else(|e| panic!("{e}"));
}

fn run(b: &mut Bubble, seconds: u64) -> Vec<EventKind> {
    let mut events = Vec::new();
    for _ in 0..seconds * TICKS_PER_SECOND {
        b.tick(&mut events);
    }
    events
}

fn volleys_by(events: &[EventKind], ship: u8) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, EventKind::VolleyFired { ship: s, .. } if *s == ship))
        .count()
}

#[test]
fn combat_duel_scenario_builds_two_ships_and_a_fight() {
    let b = duel(1);
    assert_eq!(b.ships.len(), 2);
    let c = combat(&b);
    assert_eq!(c.sides[0].weapons.len(), 1);
    assert_eq!(c.sides[1].controller, Controller::BotAggressive);
    assert!(c.sides[0].shield_hp > 0.0);
}

#[test]
fn combat_close_order_shortens_range() {
    let mut b = duel(1);
    order(&mut b, 0, CombatCommand::Range(RangeOrder::Close));
    let before = combat(&b).range_m;
    run(&mut b, 5);
    assert!(combat(&b).range_m < before);
}

#[test]
fn combat_facing_order_turns_ship() {
    let mut b = duel(1);
    order(&mut b, 0, CombatCommand::Facing(FacingOrder::Port));
    run(&mut b, 3);
    let bearing = combat(&b).sides[0].bearing_deg;
    assert!(bearing > 0.0 && bearing <= 90.0, "{bearing}");
}

#[test]
fn combat_hold_fire_fires_nothing() {
    let mut b = duel(1);
    order(&mut b, 0, CombatCommand::Fire(false));
    let events = run(&mut b, 30);
    assert_eq!(volleys_by(&events, 0), 0);
}

#[test]
fn combat_unmanned_weapon_does_not_fire() {
    let mut b = duel(1);
    let quarters = b.ships[0].layout().rooms[1].zones[0];
    let di = b.ships[0]
        .crew()
        .iter()
        .position(|c| c.name == "Di")
        .unwrap_or(3);
    let mut ev = Vec::new();
    let go = ShipCommand::Order {
        crew: di,
        order: Order::GoTo(quarters),
    };
    b.ships[0]
        .apply(&go, &mut ev)
        .unwrap_or_else(|e| panic!("{e}"));
    let events = run(&mut b, 30);
    assert_eq!(volleys_by(&events, 0), 0);
}

#[test]
fn combat_out_of_range_weapon_does_not_fire() {
    let mut b = duel(1);
    if let Some(c) = b.combat.as_mut() {
        c.range_m = 5000.0;
    }
    b.set_controller(1, Controller::Orders);
    let events = run(&mut b, 30);
    assert_eq!(volleys_by(&events, 0), 0);
}

#[test]
fn combat_in_range_weapon_fires_and_hits_land() {
    let mut b = duel(1);
    let events = run(&mut b, 60);
    assert!(volleys_by(&events, 0) > 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::VolleyHit { .. }))
    );
}

#[test]
fn combat_zero_split_is_refused() {
    let mut b = duel(1);
    let result = b
        .combat
        .as_mut()
        .map(|c| c.command(0, CombatCommand::Split([0, 0, 0])));
    assert!(matches!(result, Some(Err(_))));
}

#[test]
fn combat_bad_side_is_refused() {
    let mut b = duel(1);
    let result = b
        .combat
        .as_mut()
        .map(|c| c.command(2, CombatCommand::Fire(true)));
    assert!(matches!(result, Some(Err(_))));
}

#[test]
fn combat_between_bots_ends_with_an_outcome() {
    let mut b = duel(3);
    b.set_controller(0, Controller::BotBalanced);
    let events = run(&mut b, 900);
    assert!(combat(&b).outcome.is_some());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::CombatEnded { .. }))
    );
}

#[test]
fn combat_abstract_mode_also_reaches_an_outcome() {
    let mut b = duel(3);
    b.set_controller(0, Controller::BotBalanced);
    b.set_abstract(true, &mut Vec::new());
    run(&mut b, 900);
    assert!(combat(&b).outcome.is_some());
}

#[test]
fn combat_switching_to_full_settles_the_partial_step() {
    let mut b = duel(5);
    b.set_abstract(true, &mut Vec::new());
    let mut events = Vec::new();
    for _ in 0..7 {
        b.tick(&mut events);
    }
    assert_eq!(combat(&b).elapsed_s, 0.0);
    b.set_abstract(false, &mut events);
    assert!((combat(&b).elapsed_s - 7.0 * crate::ship::DT).abs() < 1e-9);
}

#[test]
fn combat_same_seed_same_fight() {
    let fight = || {
        let mut b = duel(9);
        b.set_controller(0, Controller::BotBalanced);
        run(&mut b, 120);
        let mut h = crate::hash::StateHasher::new();
        b.hash_into(&mut h);
        h.finish()
    };
    assert_eq!(fight(), fight());
}
