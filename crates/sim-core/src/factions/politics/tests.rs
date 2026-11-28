use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::factions::{claim_homes, controller, place};
use crate::galaxy::Galaxy;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

/// Seed 1's economy and factions with homes claimed; and who controls what.
fn setup() -> (Economy, Vec<Faction>, Vec<u8>, FactionTuning) {
    let c = content();
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let mut e = Economy::new(&g, &c, 1);
    let f = place(&g, &c, 1);
    let t = c.faction_tuning;
    claim_homes(&g, &mut e, &f, &t);
    let control = e
        .worlds
        .iter()
        .map(|w| controller(&w.influence, &t))
        .collect();
    (e, f, control, t)
}

#[test]
fn desperation_is_zero_when_rich_and_whole() {
    let (_, mut f, _, t) = setup();
    f[0].treasury = u64::MAX / 2;
    f[0].peak_worlds = 3;
    assert_eq!(desperation(&f[0], (3, 100), &t), 0);
}

#[test]
fn desperation_rises_with_lost_worlds() {
    let (_, mut f, _, t) = setup();
    f[0].treasury = u64::MAX / 2;
    f[0].peak_worlds = 4;
    assert_eq!(desperation(&f[0], (3, 100), &t), 50);
}

#[test]
fn desperation_rises_with_an_empty_treasury() {
    let (_, mut f, _, t) = setup();
    f[0].treasury = 0;
    f[0].peak_worlds = 1;
    assert_eq!(desperation(&f[0], (1, 100), &t), 100);
}

#[test]
fn break_pact_each_betrayal_bites_harder() {
    let (_, mut f, _, t) = setup();
    for round in 1..=2 {
        f[0].pacts.push(PactState {
            with: 1,
            until_day: 999,
        });
        f[1].pacts.push(PactState {
            with: 0,
            until_day: 999,
        });
        assert!(break_pact(&mut f, 0, 1, &t).is_some());
        assert!(f[0].pacts.is_empty() && f[1].pacts.is_empty());
        assert_eq!(f[1].betrayals[0], round);
    }
    assert_eq!(f[1].grudges[0], (t.pacts.grudge * 3).min(200));
}

#[test]
fn break_pact_without_a_pact_does_nothing() {
    let (_, mut f, _, t) = setup();
    assert!(break_pact(&mut f, 0, 1, &t).is_none());
    assert_eq!(f[1].grudges[0], 0);
}

/// Everything a faction's view needs, borrowed from `setup`'s parts.
fn world<'a>(
    e: &'a Economy,
    control: &'a [u8],
    cores: &'a [u8],
    t: &'a FactionTuning,
) -> World<'a> {
    static NO_WARS: std::sync::OnceLock<crate::war::Wars> = std::sync::OnceLock::new();
    World {
        economy: e,
        control,
        cores,
        tuning: t,
        today: 100,
        wars: NO_WARS.get_or_init(crate::war::Wars::default),
        strengths: &[0, 0, 0],
        supply_reach: 72,
        chokepoints: &[],
    }
}

fn cores_of(f: &[Faction]) -> Vec<u8> {
    let c = content();
    crate::factions::cores(&Galaxy::generate(&GenConfig::with_seed(1), &c), f)
}

fn like(f: &mut [Faction], a: usize, b: usize, feeling: i32) {
    f[a].affinity[b] = feeling;
}

#[test]
fn propose_signs_a_pact_the_other_side_accepts() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    like(&mut f, 1, 0, 80);
    let w = world(&e, &control, &cores, &t);
    assert_eq!(
        propose(&mut f, 0, 1, &w),
        Some(EventKind::PactSigned { a: 0, b: 1 })
    );
    let until = f[0].pacts[0].until_day;
    assert_eq!(
        f[1].pacts,
        vec![PactState {
            with: 0,
            until_day: until
        }]
    );
    let [lo, hi] = t.pacts.years;
    assert!((100 + lo * 365..=100 + hi * 365).contains(&until));
}

#[test]
fn propose_refused_by_a_faction_that_dislikes_the_proposer() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    like(&mut f, 1, 0, -80);
    let w = world(&e, &control, &cores, &t);
    assert_eq!(propose(&mut f, 0, 1, &w), None);
    assert!(f[0].pacts.is_empty() && f[1].pacts.is_empty());
}

#[test]
fn propose_to_an_existing_partner_does_nothing() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    like(&mut f, 1, 0, 80);
    let w = world(&e, &control, &cores, &t);
    assert!(propose(&mut f, 0, 1, &w).is_some());
    assert_eq!(propose(&mut f, 0, 1, &w), None);
    assert_eq!(f[0].pacts.len(), 1);
}

/// Factions 0 and 1 with a pact that ends on day 100.
fn due(f: &mut [Faction]) {
    f[0].pacts = vec![PactState {
        with: 1,
        until_day: 100,
    }];
    f[1].pacts = vec![PactState {
        with: 0,
        until_day: 100,
    }];
}

#[test]
fn expire_pacts_renews_when_both_still_want_one() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    due(&mut f);
    like(&mut f, 0, 1, 80);
    like(&mut f, 1, 0, 80);
    let mut events = Vec::new();
    expire_pacts(&mut f, &world(&e, &control, &cores, &t), &mut events);
    assert_eq!(events, vec![EventKind::PactRenewed { a: 0, b: 1 }]);
    assert!(
        f[0].pacts[0].until_day > 100
            && f[0].pacts
                == vec![PactState {
                    with: 1,
                    until_day: f[1].pacts[0].until_day
                }]
    );
}

#[test]
fn expire_pacts_lapse_when_one_side_has_cooled() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    due(&mut f);
    like(&mut f, 0, 1, 80);
    like(&mut f, 1, 0, -80);
    let mut events = Vec::new();
    expire_pacts(&mut f, &world(&e, &control, &cores, &t), &mut events);
    assert_eq!(events, vec![EventKind::PactLapsed { a: 0, b: 1 }]);
    assert!(f[0].pacts.is_empty() && f[1].pacts.is_empty());
}

#[test]
fn expire_pacts_leaves_running_pacts_alone() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    due(&mut f);
    f[0].pacts[0].until_day = 500;
    f[1].pacts[0].until_day = 500;
    let mut events = Vec::new();
    expire_pacts(&mut f, &world(&e, &control, &cores, &t), &mut events);
    assert!(events.is_empty());
}

#[test]
fn share_beliefs_partners_learn_what_the_other_knows() {
    let (e, mut f, _, _) = setup();
    let local = e.local(f[0].hub);
    let hub = f[0].hub;
    crate::factions::watch(&mut f[0], hub, &local, 5);
    let seen = local[0].world;
    assert!(f[1].beliefs.worlds[usize::from(seen)].is_none());
    due(&mut f);
    share_beliefs(&mut f, 6);
    assert!(f[1].beliefs.worlds[usize::from(seen)].is_some());
}

#[test]
fn pay_for_an_expansion_charges_the_treasury_and_scales_the_gain() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    // An independent world faction 0 knows, within its reach.
    let w = world(&e, &control, &cores, &t);
    let target = (0..control.len())
        .find(|&x| control[x] == super::super::INDEPENDENT)
        .unwrap_or(0);
    let world_id = u16::try_from(target).unwrap_or(0);
    f[0].treasury = 1_000_000;
    let paid = pay_for(&mut f, 0, Action::Expand { world: world_id }, &w);
    let scaled = f[0].leader.scale(t.expand.gain);
    assert_eq!(paid, Some((world_id, scaled)));
    assert!(f[0].treasury < 1_000_000);
}

#[test]
fn pay_for_without_the_money_does_nothing() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    let w = world(&e, &control, &cores, &t);
    f[0].treasury = 0;
    assert_eq!(
        pay_for(&mut f, 0, Action::Consolidate { world: 0 }, &w),
        None
    );
    assert_eq!(f[0].treasury, 0);
}

#[test]
fn pay_for_into_a_rivals_home_achieves_least() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    let w = world(&e, &control, &cores, &t);
    let target = (0..control.len())
        .find(|&x| control[x] == 1 && cores[x] == 1)
        .unwrap_or(0);
    f[0].treasury = 10_000_000;
    let paid = pay_for(
        &mut f,
        0,
        Action::Expand {
            world: u16::try_from(target).unwrap_or(0),
        },
        &w,
    );
    let core = f[0]
        .leader
        .scale(t.expand.gain * t.expand.core_gain_pct / 100);
    assert_eq!(paid.map(|p| p.1), Some(core));
}

#[test]
fn allies_are_the_others_pledged_against_the_same_power() {
    let (_, mut f, _, _) = setup();
    assert!(Faction::allies(&f, 0).is_empty());
    f[0].coalition = Some((2, 0));
    f[1].coalition = Some((2, 50));
    assert_eq!(Faction::allies(&f, 0), vec![1]);
    f[1].coalition = Some((0, 50));
    assert!(Faction::allies(&f, 0).is_empty(), "different powers");
}

#[test]
fn share_beliefs_coalition_allies_learn_what_the_other_knows() {
    let (e, mut f, _, _) = setup();
    let local = e.local(f[0].hub);
    let hub = f[0].hub;
    crate::factions::watch(&mut f[0], hub, &local, 5);
    let seen = local[0].world;
    f[0].coalition = Some((2, 0));
    f[1].coalition = Some((2, 0));
    share_beliefs(&mut f, 6);
    assert!(f[1].beliefs.worlds[usize::from(seen)].is_some());
}

#[test]
fn coalition_move_leaves_once_served_and_the_power_fell() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    let mut w = world(&e, &control, &cores, &t);
    w.today = t.coalitions.min_days + 100;
    f[0].coalition = Some((1, 100));
    // Faction 0 has seen nothing of faction 1: it believes it weak.
    let event = coalition_move(&mut f, 0, &w);
    assert_eq!(
        event,
        Some(EventKind::CoalitionLeft {
            member: 0,
            against: 1,
            days: t.coalitions.min_days
        })
    );
    assert_eq!(f[0].coalition, None);
    assert_eq!(f[0].coalition_left, Some((1, w.today)));
}

#[test]
fn coalition_move_stays_before_min_days() {
    let (e, mut f, control, t) = setup();
    let cores = cores_of(&f);
    let w = world(&e, &control, &cores, &t);
    f[0].coalition = Some((1, 90));
    assert_eq!(coalition_move(&mut f, 0, &w), None);
    assert_eq!(f[0].coalition, Some((1, 90)));
}

#[test]
fn invaded_counts_an_allys_system_with_our_enemy_in_it() {
    let (mut e, f, control, t) = setup();
    let cores = cores_of(&f);
    let ally_world = control
        .iter()
        .position(|&c| c == 1)
        .unwrap_or_else(|| panic!("faction 1 holds a world"));
    e.worlds[ally_world].forces = vec![0, 0, 7];
    let mut wars = crate::war::Wars::default();
    wars.declare(0, 2, 100);
    let mut w = world(&e, &control, &cores, &t);
    w.wars = &wars;
    let system = e.world_systems()[ally_world];
    assert!(invaded(&w, 0, &[]).is_empty());
    assert_eq!(invaded(&w, 0, &[1]), vec![(system, 7)]);
}
