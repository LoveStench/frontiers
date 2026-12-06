use sim_data::Content;

use super::super::trader::{Cargo, Pilot, Place};
use super::*;
use crate::config::GenConfig;
use crate::galaxy::Galaxy;

fn setup() -> Economy {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(3), &c);
    Economy::new(&galaxy, &c, 3)
}

fn lot(qty: u32) -> Cargo {
    Cargo {
        good: 0,
        qty,
        paid: 10,
        sell_at: 0,
    }
}

/// A neighbour of system 0 and the lane's hours.
fn lane(e: &Economy) -> (u16, u32) {
    e.lanes[0][0]
}

fn travelling(e: &mut Economy, i: usize, (from, to): (u16, u16), arrive: u64) {
    e.traders[i].place = Place::Travelling {
        from,
        to,
        depart: 0,
        arrive,
        rest: Vec::new(),
        land: NO_LAND,
    };
}

const NO_LAND: u16 = crate::economy::orders::NO_WORLD;

#[test]
fn fill_pct_empty_half_and_full() {
    let mut e = setup();
    let cap = e.capacity(0);
    assert_eq!(e.fill_pct(0), 0);
    e.traders[0].hold = vec![lot(cap / 2)];
    assert_eq!(e.fill_pct(0), 50);
    e.traders[0].hold = vec![lot(cap)];
    assert_eq!(e.fill_pct(0), 100);
}

#[test]
fn arriving_lists_only_lane_arrivals_due_this_hour() {
    let mut e = setup();
    let (n, _) = lane(&e);
    for t in &mut e.traders {
        t.place = Place::Docked {
            system: 0,
            world: 0,
            until: u64::MAX,
        };
    }
    travelling(&mut e, 0, (0, n), 10);
    travelling(&mut e, 1, (0, n), 11);
    travelling(&mut e, 2, (n, n), 10);
    assert_eq!(e.arriving(10), vec![(0, 0, n)]);
}

#[test]
fn lose_clears_hold_and_hire_and_waits() {
    let mut e = setup();
    e.traders[0].hold = vec![lot(5)];
    e.lose(0, 4, 100);
    let t = &e.traders[0];
    assert!(t.hold.is_empty() && t.hire.is_none());
    assert_eq!(
        t.place,
        Place::Lost {
            system: 4,
            until: 100
        }
    );
}

#[test]
fn due_crews_waits_for_the_hour() {
    let mut e = setup();
    e.lose(0, 4, 100);
    assert!(e.due_crews(99).is_empty());
    assert_eq!(e.due_crews(100), vec![(0, 4)]);
}

#[test]
fn restart_planner_is_a_new_crew_at_the_port() {
    let mut e = setup();
    e.traders[0].credits = 7;
    e.traders[0].avoid = vec![(3, 999)];
    e.lose(0, 4, 0);
    e.restart(0, 2, 50);
    let t = &e.traders[0];
    assert_eq!(t.credits, u64::from(e.trading.start_credits));
    assert!(t.avoid.is_empty() && t.last_raid.is_none());
    assert!(t.memory.iter().all(|s| s.system == 2));
    let port = e.port(2);
    assert_eq!(
        t.place,
        Place::Docked {
            system: 2,
            world: port,
            until: 50 + u64::from(e.trading.dock_hours)
        }
    );
}

#[test]
fn restart_commanded_keeps_credits_charts_and_memory() {
    let mut e = setup();
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    e.traders[p].credits = 1234;
    let memory = e.traders[p].memory.clone();
    e.lose(p, 4, 0);
    e.restart(p, 2, 50);
    let t = &e.traders[p];
    assert_eq!(t.pilot, Pilot::Commands);
    assert_eq!(t.credits, 1234);
    assert_eq!(t.memory, memory);
    assert!(t.chart.contains(2));
    assert!(matches!(
        t.place,
        Place::Docked {
            system: 2,
            until: u64::MAX,
            ..
        }
    ));
}

#[test]
fn lost_trader_is_left_alone_by_the_hour() {
    let mut e = setup();
    e.lose(0, 4, u64::MAX);
    for h in 0..48 {
        e.step_hour(h);
    }
    assert!(matches!(e.traders[0].place, Place::Lost { .. }));
}

#[test]
fn hear_of_raid_keeps_the_longer_warning() {
    let mut e = setup();
    let t = &mut e.traders[0];
    t.avoid = vec![(3, 50)];
    t.hear_of_raid(3, 10, 40);
    assert_eq!(t.avoid, vec![(3, 50)]);
    t.hear_of_raid(3, 10, 60);
    assert_eq!(t.avoid, vec![(3, 60)]);
}

#[test]
fn hear_of_raid_already_over_is_ignored() {
    let mut e = setup();
    let t = &mut e.traders[0];
    t.avoid.clear();
    t.hear_of_raid(3, 10, 10);
    assert!(t.avoid.is_empty());
}

#[test]
fn restart_planner_gets_a_crew_with_no_standing() {
    let mut e = setup();
    let old = e.traders[0].crew;
    e.traders[0].alignment = [300, -200];
    e.traders[0].refused.push((1, 500));
    e.lose(0, 0, 0);
    e.restart(0, 0, 0);
    let t = &e.traders[0];
    assert_ne!(t.crew, old);
    assert!(e.traders.iter().filter(|o| o.crew == t.crew).count() == 1);
    assert_eq!(t.alignment, [0, 0]);
    assert!(t.refused.is_empty());
}

#[test]
fn restart_commanded_keeps_its_crew() {
    let mut e = setup();
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    let crew = e.traders[p].crew;
    e.traders[p].alignment = [300, -200];
    e.lose(p, 0, 0);
    e.restart(p, 0, 0);
    assert_eq!(e.traders[p].crew, crew);
    assert_eq!(e.traders[p].alignment, [300, -200]);
}

#[test]
fn lose_planner_takes_its_untold_deeds_with_it() {
    let mut e = setup();
    e.traders[0].told.push((1, 0));
    e.lose(0, 0, 10);
    assert!(e.traders[0].told.is_empty());
}

#[test]
fn lose_commanded_captain_still_has_deeds_to_tell() {
    let mut e = setup();
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    e.traders[p].told.push((1, 0));
    e.lose(p, 0, 10);
    assert_eq!(e.traders[p].told, vec![(1, 0)]);
}

fn fate_of(e: &Economy, crew: u32) -> Option<crate::crews::Fate> {
    e.crews.get(crew).map(|r| r.fate)
}

#[test]
fn every_trader_starts_with_a_record() {
    let e = setup();
    assert!(e.traders.iter().all(|t| e.crews.get(t.crew).is_some()));
    assert_eq!(e.crews.living(), e.traders.len());
}

#[test]
fn lose_records_where_the_crew_was_lost() {
    let mut e = setup();
    let crew = e.traders[0].crew;
    e.day = 12;
    e.lose(0, 4, 0);
    let lost = crate::crews::Fate::Lost { day: 12, system: 4 };
    assert_eq!(fate_of(&e, crew), Some(lost));
}

#[test]
fn restart_planner_old_crew_dies_and_a_new_one_is_founded() {
    let mut e = setup();
    let old = e.traders[0].crew;
    e.lose(0, 4, 0);
    e.restart(0, 2, 0);
    let dead = matches!(
        fate_of(&e, old),
        Some(crate::crews::Fate::Dead { system: 4, .. })
    );
    assert!(dead, "{:?}", fate_of(&e, old));
    let new = e.crews.get(e.traders[0].crew).map(|r| (r.home, r.fate));
    assert_eq!(new, Some((2, crate::crews::Fate::Active)));
}

#[test]
fn restart_commanded_captain_lives_on_in_a_new_ship() {
    let mut e = setup();
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    let crew = e.traders[p].crew;
    e.lose(p, 4, 0);
    e.restart(p, 2, 0);
    assert_eq!(fate_of(&e, crew), Some(crate::crews::Fate::Active));
}
