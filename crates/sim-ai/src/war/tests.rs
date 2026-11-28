use sim_data::factions::{Restraint, WarNeed};

use super::*;
use crate::faction::TemperView;
use crate::faction::tests::{Fixture, seen};

const RESTRAINT: Restraint = Restraint {
    provocation: 100,
    mobilise_days: [30, 60],
    deterrence_pct: 150,
};

const NEED: WarNeed = WarNeed {
    per_year: 30,
    war_drain: 3,
    urgent: 60,
    plunder: 30,
};

/// Faction 0 holds world 0, strong; faction 1 holds worlds 1 and 2 (2
/// million people each, in reach) and has 10 strength sighted at world 1.
/// Faction 0 feels nothing about it.
fn rival() -> Fixture {
    let mut f = Fixture::new();
    f.known[1] = seen(1, 2_000_000, [0, 800]);
    f.known[2] = seen(2, 2_000_000, [0, 800]);
    if let Some(s) = f.known[1].as_mut() {
        s.forces = vec![0, 10];
    }
    f.strength = 100;
    f
}

fn declares_on_1(f: &Fixture) -> bool {
    options(&f.outlook())
        .iter()
        .any(|(_, a)| *a == Action::DeclareWar { on: 1 })
}

#[test]
fn believed_forces_are_raised_by_deterrence() {
    let mut f = rival();
    assert_eq!(believed_forces(&f.outlook()), vec![0, 10]);
    f.temper.deterrence = &[100, 150];
    assert_eq!(believed_forces(&f.outlook()), vec![0, 15]);
}

#[test]
fn deterrence_can_take_away_the_edge() {
    let mut f = rival();
    f.affinity = vec![0, -80];
    f.strength = 20;
    assert!(declares_on_1(&f), "20 against 10 is an edge");
    f.temper.deterrence = &[100, 150];
    assert!(!declares_on_1(&f), "20 against a believed 15 is not");
}

#[test]
fn a_restrained_faction_needs_provocation_not_hatred() {
    let mut f = rival();
    f.affinity = vec![0, -100];
    f.temper.restraint = Some(RESTRAINT);
    f.temper.provocation = &[0, 99];
    assert!(!declares_on_1(&f), "hatred alone is not enough");
    f.temper.provocation = &[0, 100];
    assert!(declares_on_1(&f));
}

#[test]
fn an_urgent_war_need_goes_to_war_without_hatred() {
    let mut f = rival();
    f.temper.war_need = Some(NEED);
    f.temper.need = 59;
    assert!(!declares_on_1(&f));
    f.temper.need = 60;
    assert!(declares_on_1(&f));
}

#[test]
fn an_urgent_war_need_still_needs_the_edge() {
    let mut f = rival();
    f.temper.war_need = Some(NEED);
    f.temper.need = 100;
    f.strength = 10;
    assert!(!declares_on_1(&f));
}

#[test]
fn plunder_weighs_people_by_weakness() {
    let targets = [(1, 30_000_000), (2, 10_000_000)];
    assert_eq!(plunder(&targets, 100, 0), 40);
    assert_eq!(plunder(&targets, 50, 50), 20);
}

#[test]
fn plunder_is_capped_and_safe_with_no_forces() {
    assert_eq!(plunder(&[(1, 900_000_000)], 10, 0), 50);
    assert_eq!(plunder(&[], 0, 0), 0);
}

#[test]
fn a_needy_faction_scores_richer_weaker_targets_higher() {
    let mut f = rival();
    f.temper.war_need = Some(NEED);
    f.temper.need = 100;
    let score = |f: &Fixture| {
        options(&f.outlook())
            .iter()
            .find(|(_, a)| *a == Action::DeclareWar { on: 1 })
            .map_or(0, |(s, _)| *s)
    };
    let poor = score(&f);
    f.known[2] = seen(2, 40_000_000, [0, 800]);
    assert!(score(&f) > poor);
}

#[test]
fn the_default_temper_changes_nothing() {
    let f = rival();
    assert_eq!(TemperView::default().need, 0);
    assert!(!declares_on_1(&f), "no hatred, no need");
}
