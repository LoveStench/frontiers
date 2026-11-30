use sim_data::Content;
use sim_data::factions::WarNeed;

use super::*;
use crate::GenConfig;
use crate::galaxy::Galaxy;

fn tuning() -> FactionTuning {
    Content::embedded()
        .unwrap_or_else(|e| panic!("{e:?}"))
        .faction_tuning
}

fn needy() -> Traits {
    Traits {
        war_need: Some(WarNeed {
            per_year: 30,
            war_drain: 3,
            urgent: 60,
            plunder: 30,
        }),
        challenge: true,
        ..Traits::default()
    }
}

/// An economy (seed 1) on `day` where faction 0 holds world 3 at 700.
fn economy(day: u32) -> (Economy, Vec<u8>) {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let mut e = Economy::new(&g, &c, 1);
    for w in &mut e.worlds {
        w.influence = vec![0, 0, 0];
    }
    e.worlds[3].influence[0] = 700;
    e.day = day;
    let mut control = vec![u8::MAX; e.worlds.len()];
    control[3] = 0;
    (e, control)
}

#[test]
fn war_need_without_the_trait_is_zero() {
    let t = Temper {
        peace_days: 10_000,
        ..Temper::new(3)
    };
    assert_eq!(t.war_need(&Traits::default()), 0);
    assert_eq!(t.war_need(&needy()), 100);
}

#[test]
fn daily_peace_builds_need_and_war_wears_it_off() {
    let mut t = Temper::new(3);
    for _ in 0..365 {
        t.daily(&needy(), false, false);
    }
    assert_eq!(t.war_need(&needy()), 30);
    t.daily(&needy(), true, false);
    assert_eq!(t.peace_days, 362);
}

#[test]
fn daily_war_need_never_goes_below_zero() {
    let mut t = Temper::new(3);
    t.daily(&needy(), true, false);
    assert_eq!(t.peace_days, 0);
}

#[test]
fn daily_without_war_need_counts_no_peace() {
    let mut t = Temper::new(3);
    t.daily(&Traits::default(), false, false);
    assert_eq!(t.peace_days, 0);
}

#[test]
fn daily_desperate_days_make_a_weak_spell_that_ends_when_not() {
    let mut t = Temper::new(3);
    t.daily(&Traits::default(), false, true);
    t.daily(&Traits::default(), false, true);
    assert_eq!(t.weak_days, 2);
    t.daily(&Traits::default(), false, false);
    assert_eq!(t.weak_days, 0);
}

#[test]
fn provoke_adds_toward_one_faction_up_to_the_cap() {
    let mut t = Temper::new(3);
    t.provoke(2, 40);
    t.provoke(2, 40);
    assert_eq!(t.provocation, vec![0, 0, 80]);
    t.provoke(2, u32::MAX);
    assert_eq!(t.provocation[2], PROVOCATION_MAX);
}

#[test]
fn provoke_unknown_faction_is_ignored() {
    let mut t = Temper::new(3);
    t.provoke(9, 40);
    assert_eq!(t.provocation, vec![0, 0, 0]);
}

#[test]
fn mobilising_until_the_day() {
    let t = Temper {
        mobilised_on: 50,
        ..Temper::new(3)
    };
    assert!(t.mobilising(49));
    assert!(!t.mobilising(50));
}

#[test]
fn challenge_due_needs_the_trait_a_cause_and_grace_over() {
    let c = tuning();
    let grace = c.challenge.grace_days;
    let lost = Temper {
        lost_war: true,
        ..Temper::new(3)
    };
    assert!(lost.challenge_due(&needy(), 0, grace, &c));
    assert!(!lost.challenge_due(&needy(), 0, grace - 1, &c), "in grace");
    assert!(
        !lost.challenge_due(&Traits::default(), 0, grace, &c),
        "no trait"
    );
    assert!(
        !Temper::new(3).challenge_due(&needy(), 0, grace, &c),
        "no cause"
    );
}

#[test]
fn challenge_due_after_a_long_weak_spell() {
    let c = tuning();
    let weak = Temper {
        weak_days: c.challenge.weak_days,
        ..Temper::new(3)
    };
    assert!(weak.challenge_due(&needy(), 0, c.challenge.grace_days, &c));
}

#[test]
fn challenged_clears_the_causes() {
    let mut t = Temper {
        lost_war: true,
        weak_days: 400,
        ..Temper::new(3)
    };
    t.challenged();
    assert!(!t.lost_war);
    assert_eq!(t.weak_days, 0);
}

#[test]
fn war_ended_with_more_lost_than_taken_is_a_lost_war() {
    let mut t = Temper::new(3);
    t.war_swing(1, 2);
    t.war_swing(1, -3);
    t.war_ended(1);
    assert!(t.lost_war);
    assert!(t.war_gains.is_empty());
}

#[test]
fn war_ended_even_or_ahead_is_not_lost() {
    let mut t = Temper::new(3);
    t.war_swing(1, 0);
    t.war_ended(1);
    t.war_swing(2, 1);
    t.war_ended(2);
    assert!(!t.lost_war);
}

#[test]
fn war_ended_with_unknown_enemy_changes_nothing() {
    let mut t = Temper::new(3);
    t.war_ended(1);
    assert!(!t.lost_war);
}

#[test]
fn weekly_fades_provocation() {
    let c = tuning();
    let (mut e, control) = economy(7);
    let mut t = Temper::new(3);
    t.provoke(1, 10);
    t.weekly(&mut e, (&control, 0), &c);
    assert_eq!(t.provocation[1], 10 - c.provocation.fade_per_week);
}

#[test]
fn weekly_a_held_conquest_resists() {
    let c = tuning();
    let (mut e, control) = economy(7);
    let mut t = Temper {
        conquests: vec![(3, 0)],
        ..Temper::new(3)
    };
    t.weekly(&mut e, (&control, 0), &c);
    let fall = u16::try_from(c.conquest.resist_per_week).unwrap_or(0);
    assert_eq!(e.worlds[3].influence[0], 700 - fall);
    assert_eq!(t.conquests, vec![(3, 0)]);
}

#[test]
fn weekly_forgets_conquests_lost_or_done_resisting() {
    let c = tuning();
    let (mut e, control) = economy(c.conquest.resist_days);
    let mut t = Temper {
        conquests: vec![(3, 0), (4, c.conquest.resist_days)],
        ..Temper::new(3)
    };
    t.weekly(&mut e, (&control, 0), &c);
    assert!(t.conquests.is_empty(), "{:?}", t.conquests);
    assert_eq!(e.worlds[3].influence[0], 700);
}

#[test]
fn stalled_after_the_stall_days_without_a_new_world() {
    let growth = sim_data::factions::Growth {
        stall_days: 730,
        expand: 20,
        pact: 10,
    };
    let traits = Traits {
        growth: Some(growth),
        ..Traits::default()
    };
    let t = Temper {
        grown_on: 100,
        ..Temper::new(3)
    };
    assert_eq!(t.stalled(&traits, 829), None);
    assert_eq!(t.stalled(&traits, 830), Some(growth));
    assert_eq!(t.stalled(&Traits::default(), 9000), None, "no trait");
}
