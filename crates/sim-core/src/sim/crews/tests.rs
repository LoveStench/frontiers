use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::economy::trader::Place;
use crate::event::EventId;
use crate::factions::INDEPENDENT;

fn sim() -> Sim {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Sim::new(GenConfig::with_seed(2), &content).unwrap_or_else(|e| panic!("{e}"))
}

fn docked_at(s: &Sim, i: usize) -> Option<u16> {
    match s.economy.traders[i].place {
        Place::Docked { system, .. } => Some(system),
        _ => None,
    }
}

fn restarted(s: &Sim) -> bool {
    s.log
        .since(EventId(0))
        .iter()
        .any(|e| matches!(e.kind, EventKind::CrewRestarted { .. }))
}

#[test]
fn patrolled_marks_the_systems_with_a_fleet() {
    let mut s = sim();
    s.military.fleets.clear();
    assert!(s.patrolled().iter().all(|p| !p));
    s.military.grant_fleets(0, 5, 1);
    let patrolled = s.patrolled();
    assert!(patrolled[5]);
    assert_eq!(patrolled.iter().filter(|p| **p).count(), 1);
}

#[test]
fn held_hubs_are_every_faction_hub_at_the_start() {
    let s = sim();
    let hubs: Vec<u16> = s.factions.iter().map(|f| f.hub).collect();
    assert_eq!(s.held_hubs(), hubs);
}

#[test]
fn a_lost_commanded_captain_wakes_at_the_nearest_held_hub_at_once() {
    let mut s = sim();
    let p = s.economy.player.unwrap_or_else(|| panic!("no player"));
    let lost_at = 11;
    s.economy.lose(p, lost_at, 40);
    s.restart_crews(40);
    let hubs = s.held_hubs();
    let nearest = s.nearest(lost_at, &hubs);
    assert_eq!(docked_at(&s, p), nearest);
    assert!(restarted(&s));
}

#[test]
fn a_lost_planner_crew_is_replaced_at_a_held_hub_when_due() {
    let mut s = sim();
    s.economy.lose(0, 11, 100);
    s.restart_crews(99);
    assert!(matches!(s.economy.traders[0].place, Place::Lost { .. }));
    s.restart_crews(100);
    let at = docked_at(&s, 0).unwrap_or_else(|| panic!("not restarted"));
    assert!(s.held_hubs().contains(&at));
}

#[test]
fn with_no_hub_held_a_crew_restarts_where_it_was_lost() {
    let mut s = sim();
    s.control.fill(INDEPENDENT);
    s.economy.lose(0, 11, 0);
    s.restart_crews(0);
    assert_eq!(docked_at(&s, 0), Some(11));
}

#[test]
fn nothing_due_restarts_nothing() {
    let mut s = sim();
    s.restart_crews(0);
    assert!(!restarted(&s));
}

#[test]
fn a_crew_docking_at_a_hub_hears_of_raids_reported_there() {
    let mut s = sim();
    let hub = s.factions[0].hub;
    s.economy.day = 30;
    s.factions[0].beliefs.learn_raids(&[(9, 25)]);
    s.economy.traders[0].avoid.clear();
    s.hear_raids(0, hub);
    let memory = s.economy.raid_memory_days;
    assert_eq!(s.economy.traders[0].avoid, vec![(9, 25 + memory)]);
}

#[test]
fn stale_raid_reports_are_not_passed_on() {
    let mut s = sim();
    let hub = s.factions[0].hub;
    let memory = s.economy.raid_memory_days;
    s.economy.day = memory + 10;
    s.factions[0].beliefs.learn_raids(&[(9, 10)]);
    s.economy.traders[0].avoid.clear();
    s.hear_raids(0, hub);
    assert!(s.economy.traders[0].avoid.is_empty());
}

#[test]
fn a_crew_away_from_hubs_hears_nothing() {
    let mut s = sim();
    s.economy.day = 30;
    s.factions[0].beliefs.learn_raids(&[(9, 25)]);
    s.economy.traders[0].avoid.clear();
    let hubs: Vec<u16> = s.factions.iter().map(|f| f.hub).collect();
    let away = (0..u16::MAX).find(|x| !hubs.contains(x)).unwrap_or(0);
    s.hear_raids(0, away);
    assert!(s.economy.traders[0].avoid.is_empty());
}

#[test]
fn a_year_of_crews_meets_and_stays_bounded() {
    let mut s = sim();
    s.step_hours(24 * 365);
    let c = &s.economy.crews;
    let cap = 16;
    assert!(c.stats.witnessed > 0, "no crew saw another's deed");
    assert!(c.live.iter().all(|l| l.met.len() <= cap));
    let live = s.economy.traders.iter().map(|t| t.crew);
    let known = live.filter(|&crew| c.get(crew).is_some()).count();
    assert_eq!(known, s.economy.traders.len());
}
