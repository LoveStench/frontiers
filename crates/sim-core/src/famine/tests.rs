use super::*;

/// World 1 hungry, worlds 0 and 2 fed.
const ONE_HUNGRY: [bool; 3] = [false, true, false];
const ALL_FED: [bool; 3] = [false, false, false];

/// Runs `days` days from `from` with the given hunger; returns all events.
fn run(w: &mut FamineWatch, hungry: &[bool], from: u32, days: u32) -> Vec<EventKind> {
    (from..from + days)
        .flat_map(|d| w.daily(hungry, d))
        .collect()
}

#[test]
fn a_short_spell_of_hunger_is_never_a_famine() {
    let mut w = FamineWatch::new(14, 365);
    assert!(run(&mut w, &ONE_HUNGRY, 0, 10).is_empty());
    assert!(run(&mut w, &ALL_FED, 10, 40).is_empty());
}

#[test]
fn a_long_spell_becomes_one_famine() {
    let mut w = FamineWatch::new(14, 365);
    let events = run(&mut w, &ONE_HUNGRY, 0, 60);
    assert_eq!(
        events,
        vec![EventKind::FamineBegan {
            world: 1,
            recurring: false
        }]
    );
}

#[test]
fn a_famine_ends_only_after_the_world_has_been_fed_as_long() {
    let mut w = FamineWatch::new(14, 365);
    run(&mut w, &ONE_HUNGRY, 0, 30);
    assert!(run(&mut w, &ALL_FED, 30, 14).is_empty());
    assert_eq!(
        w.daily(&ALL_FED, 44),
        vec![EventKind::FamineEnded {
            world: 1,
            days: 30,
            recurring: false
        }]
    );
}

#[test]
fn hunger_returning_during_recovery_keeps_the_famine_going() {
    let mut w = FamineWatch::new(14, 365);
    run(&mut w, &ONE_HUNGRY, 0, 30);
    run(&mut w, &ALL_FED, 30, 10);
    let events = run(&mut w, &ONE_HUNGRY, 40, 5);
    assert!(events.is_empty(), "no second famine: {events:?}");
    assert!(run(&mut w, &ALL_FED, 45, 13).is_empty());
    assert_eq!(
        w.daily(&ALL_FED, 59),
        vec![EventKind::FamineEnded {
            world: 1,
            days: 45,
            recurring: false
        }]
    );
}

#[test]
fn fed_worlds_with_no_spell_cost_nothing() {
    let mut w = FamineWatch::new(14, 365);
    assert!(run(&mut w, &ALL_FED, 0, 100).is_empty());
    assert!(w.spells.is_empty());
}

#[test]
fn a_second_famine_within_the_window_is_recurring() {
    let mut w = FamineWatch::new(14, 365);
    run(&mut w, &ONE_HUNGRY, 0, 30);
    run(&mut w, &ALL_FED, 30, 20);
    let events = run(&mut w, &ONE_HUNGRY, 100, 20);
    assert_eq!(
        events,
        vec![EventKind::FamineBegan {
            world: 1,
            recurring: true
        }]
    );
}

#[test]
fn a_famine_after_the_window_is_news_again() {
    let mut w = FamineWatch::new(14, 365);
    run(&mut w, &ONE_HUNGRY, 0, 30);
    run(&mut w, &ALL_FED, 30, 20);
    let events = run(&mut w, &ONE_HUNGRY, 500, 20);
    assert_eq!(
        events,
        vec![EventKind::FamineBegan {
            world: 1,
            recurring: false
        }]
    );
}
