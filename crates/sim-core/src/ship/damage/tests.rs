use super::*;
use crate::ship::Ship;

fn skiff() -> Ship {
    let content = sim_data::Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Ship::from_scenario(&content, "skiff_debug", 1, 0).unwrap_or_else(|e| panic!("{e}"))
}

fn room(ship: &Ship, id: &str) -> usize {
    ship.layout()
        .room_index(id)
        .unwrap_or_else(|e| panic!("{e}"))
}

fn names(ship: &Ship, rooms: &[usize]) -> Vec<String> {
    rooms
        .iter()
        .map(|r| ship.layout().rooms[*r].id.clone())
        .collect()
}

#[test]
fn side_facing_quadrants() {
    assert_eq!(Side::facing(0.0), Side::Bow);
    assert_eq!(Side::facing(90.0), Side::Port);
    assert_eq!(Side::facing(-90.0), Side::Starboard);
    assert_eq!(Side::facing(180.0), Side::Stern);
    assert_eq!(Side::facing(46.0), Side::Port);
    assert_eq!(Side::facing(-170.0), Side::Stern);
}

#[test]
fn wrap_deg_folds_into_half_turns() {
    assert_eq!(wrap_deg(190.0), -170.0);
    assert_eq!(wrap_deg(-190.0), 170.0);
    assert_eq!(wrap_deg(720.0), 0.0);
}

#[test]
fn side_outward_port_is_left_of_west_bow() {
    // Facing west on a y-down map, the left hand points south.
    assert_eq!(Side::Port.outward((-1, 0)), (0, 1));
    assert_eq!(Side::Starboard.outward((-1, 0)), (0, -1));
}

#[test]
fn lane_bow_hits_bridge_first() {
    let ship = skiff();
    let rooms = lane_rooms(ship.layout(), Side::Bow, 0.0, 0);
    assert_eq!(names(&ship, &rooms), vec!["bridge"]);
}

#[test]
fn lane_penetration_reaches_room_behind() {
    let ship = skiff();
    let rooms = lane_rooms(ship.layout(), Side::Bow, 0.0, 1);
    assert_eq!(names(&ship, &rooms), vec!["bridge", "quarters"]);
}

#[test]
fn lane_stern_hits_aft_room_first() {
    let ship = skiff();
    let rooms = lane_rooms(ship.layout(), Side::Stern, 0.0, 0);
    assert_eq!(names(&ship, &rooms), vec!["life_support"]);
}

#[test]
fn lane_port_comes_from_the_south() {
    let ship = skiff();
    let rooms = lane_rooms(ship.layout(), Side::Port, 0.0, 1);
    assert_eq!(names(&ship, &rooms), vec!["engineering", "bridge"]);
}

#[test]
fn lane_top_of_range_stays_in_bounds() {
    let ship = skiff();
    assert_eq!(lane_rooms(ship.layout(), Side::Bow, 1.0, 0).len(), 1);
}

#[test]
fn hit_room_damages_structure_and_systems() {
    let mut ship = skiff();
    let mut events = Vec::new();
    let eng = room(&ship, "engineering");
    let before = ship.room_hp()[eng];
    hit_room(&mut ship, eng, 10.0, &mut events);
    assert!((ship.room_hp()[eng] - (before - 10.0)).abs() < 1e-9);
    let reactor = ship
        .layout()
        .systems
        .iter()
        .position(|s| s.id == "reactor")
        .unwrap_or(0);
    assert!(ship.systems()[reactor].health < ship.layout().systems[reactor].def.health);
}

#[test]
fn hit_room_breaches_and_injures_crew_inside() {
    let mut ship = skiff();
    let mut events = Vec::new();
    let eng = room(&ship, "engineering");
    hit_room(&mut ship, eng, 10.0, &mut events);
    let zone = ship.layout().rooms[eng].zones[0];
    assert!(ship.zones()[zone].breach_m2 > 0.0);
    let cy = ship
        .crew()
        .iter()
        .find(|c| c.name == "Cy")
        .map_or(100.0, |c| c.health);
    assert!(cy < 100.0);
}

#[test]
fn hit_room_breaking_a_system_reports_it() {
    let mut ship = skiff();
    let mut events = Vec::new();
    let eng = room(&ship, "engineering");
    hit_room(&mut ship, eng, 1000.0, &mut events);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::SystemBroken { .. }))
    );
    assert_eq!(ship.room_hp()[eng], 0.0);
}

#[test]
fn hit_room_zero_damage_changes_nothing() {
    let mut ship = skiff();
    let before = ship.clone();
    hit_room(&mut ship, 0, 0.0, &mut Vec::new());
    assert_eq!(ship, before);
}
