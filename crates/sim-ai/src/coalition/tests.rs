use super::*;
use crate::faction::tests::{Fixture, rng, seen};
use crate::faction::{Action, Pact};

const NO_CHOKEPOINTS: &[bool] = &[false, false, false];

/// Faction 0 holds world 0; faction 1 holds worlds 1 and 2 (4 of the 6
/// million people seen), all within reach.
fn rival_rising() -> Fixture {
    let mut f = Fixture::new();
    f.known[1] = seen(1, 2_000_000, [0, 800]);
    f.known[2] = seen(2, 2_000_000, [0, 800]);
    f.coalition.chokepoints = NO_CHOKEPOINTS;
    f
}

#[test]
fn believed_scores_split_what_each_is_seen_to_hold() {
    let mut f = Fixture::new();
    f.known[1] = seen(1, 2_000_000, [0, 800]);
    f.coalition.chokepoints = NO_CHOKEPOINTS;
    assert_eq!(believed_scores(&f.outlook()), vec![50, 50]);
}

#[test]
fn believed_scores_count_independent_worlds_in_the_totals() {
    let mut f = Fixture::new();
    f.coalition.chokepoints = NO_CHOKEPOINTS;
    // World 1 is seen independent: it takes half the people and levy.
    assert_eq!(believed_scores(&f.outlook()), vec![50, 0]);
}

#[test]
fn believed_scores_give_a_chokepoint_to_its_believed_holder() {
    let mut f = rival_rising();
    f.coalition.chokepoints = &[false, true, false];
    let s = believed_scores(&f.outlook());
    assert!(s[1] > 66, "{s:?}");
}

#[test]
fn stance_joins_against_a_rising_power_in_reach() {
    let f = rival_rising();
    assert_eq!(stance(&f.outlook()), Some(Move::Join { against: 1 }));
}

#[test]
fn stance_does_not_rejoin_soon_after_leaving() {
    let mut f = rival_rising();
    let days = f.tuning.coalitions.rejoin_days;
    f.coalition.left = Some((1, 0));
    let mut o = f.outlook();
    o.day = days - 1;
    assert_eq!(stance(&o), None);
    o.day = days;
    assert_eq!(stance(&o), Some(Move::Join { against: 1 }));
}

#[test]
fn stance_never_joins_against_a_pact_partner() {
    let mut f = rival_rising();
    f.pacts.push(Pact {
        with: 1,
        until_day: 999,
    });
    assert_eq!(stance(&f.outlook()), None);
}

#[test]
fn stance_ignores_a_power_below_the_rise() {
    let mut f = Fixture::new();
    f.known[1] = seen(1, 2_000_000, [0, 800]);
    f.coalition.chokepoints = NO_CHOKEPOINTS;
    assert_eq!(stance(&f.outlook()), None);
}

#[test]
fn stance_stays_before_min_days_even_if_the_power_fell() {
    let mut f = Fixture::new();
    f.coalition.chokepoints = NO_CHOKEPOINTS;
    f.coalition.pledge = Some((1, 5));
    assert_eq!(stance(&f.outlook()), None);
}

#[test]
fn stance_leaves_once_served_and_the_power_fell() {
    let mut f = Fixture::new();
    f.coalition.chokepoints = NO_CHOKEPOINTS;
    let min = f.tuning.coalitions.min_days;
    f.coalition.pledge = Some((1, 0));
    let mut o = f.outlook();
    o.day = min;
    assert_eq!(stance(&o), Some(Move::Leave));
}

#[test]
fn stance_stays_while_the_power_is_still_strong() {
    let mut f = rival_rising();
    let min = f.tuning.coalitions.min_days;
    f.coalition.pledge = Some((1, 0));
    let mut o = f.outlook();
    o.day = min * 3;
    assert_eq!(stance(&o), None);
}

#[test]
fn allies_answer_a_call_to_arms() {
    let mut f = rival_rising();
    f.coalition.pledge = Some((1, 0));
    f.coalition.allied_wars = &[1];
    let options = crate::war::options(&f.outlook());
    assert!(options.contains(&(crate::war::CALL_TO_ARMS, Action::DeclareWar { on: 1 })));
}

#[test]
fn a_truce_holds_against_a_call_to_arms() {
    let mut f = rival_rising();
    f.coalition.pledge = Some((1, 0));
    f.coalition.allied_wars = &[1];
    f.truces = vec![1];
    let options = crate::war::options(&f.outlook());
    assert!(
        !options
            .iter()
            .any(|(_, a)| *a == Action::DeclareWar { on: 1 })
    );
}

#[test]
fn a_member_may_go_to_war_on_the_power_without_hatred() {
    let mut f = rival_rising();
    f.strength = 10;
    let options = crate::war::options(&f.outlook());
    assert!(
        !options
            .iter()
            .any(|(_, a)| *a == Action::DeclareWar { on: 1 })
    );
    f.coalition.pledge = Some((1, 0));
    let options = crate::war::options(&f.outlook());
    assert!(
        options
            .iter()
            .any(|(_, a)| *a == Action::DeclareWar { on: 1 })
    );
}

#[test]
fn a_member_does_not_contest_an_allys_world() {
    let mut f = Fixture::new();
    f.known[1] = seen(1, 2_000_000, [0, 800]);
    let before = crate::faction::decide(&f.outlook(), &mut rng());
    assert!(before.contains(&Action::Expand { world: 1 }), "{before:?}");
    f.coalition.allies = &[1];
    let after = crate::faction::decide(&f.outlook(), &mut rng());
    assert!(!after.contains(&Action::Expand { world: 1 }), "{after:?}");
}

#[test]
fn a_member_refuses_a_pact_with_the_power() {
    let mut f = rival_rising();
    f.affinity = vec![0, 100];
    assert!(crate::faction::accepts(&f.outlook(), 1));
    f.coalition.pledge = Some((1, 0));
    assert!(!crate::faction::accepts(&f.outlook(), 1));
}
