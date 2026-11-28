use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::factions::{INDEPENDENT, claim_homes, controller, cores, place};
use crate::galaxy::Galaxy;

struct Fixture {
    e: Economy,
    f: Vec<Faction>,
    control: Vec<u8>,
    cores: Vec<u8>,
    t: FactionTuning,
    wars: crate::war::Wars,
    /// Each faction's true hegemony score, and the hegemon.
    scores: Vec<u32>,
    hegemon: Option<(u8, u32)>,
}

/// Seed 1 with homes claimed, on a day when no one decides and it is not
/// the weekly step (day 3: factions 0-2 decide on days 0-2 of the week).
fn fixture() -> Fixture {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let mut e = Economy::new(&g, &c, 1);
    let f = place(&g, &c, 1);
    let t = c.faction_tuning;
    claim_homes(&g, &mut e, &f, &t);
    e.day = 3;
    let control = e
        .worlds
        .iter()
        .map(|w| controller(&w.influence, &t))
        .collect();
    let cores = cores(&g, &f);
    let scores = vec![0; f.len()];
    Fixture {
        scores,
        hegemon: None,
        e,
        f,
        control,
        cores,
        t,
        wars: crate::war::Wars::default(),
    }
}

impl Fixture {
    fn day(&mut self) -> Vec<EventKind> {
        let mut events = Vec::new();
        let strengths = vec![0; self.f.len()];
        let scores = self.scores.clone();
        let ground = Ground {
            cores: &self.cores,
            strengths: &strengths,
            tuning: &self.t,
            supply_reach: 72,
            hegemony: &scores,
            hegemon: self.hegemon,
            chokepoints: &[],
        };
        daily(
            &mut self.f,
            &mut self.e,
            (&mut self.control, &mut self.wars),
            &ground,
            &mut events,
        );
        events
    }
}

#[test]
fn daily_collects_levy_and_pays_upkeep() {
    let mut x = fixture();
    let before = x.f[0].treasury;
    let (levy, upkeep) = realm::day_accounts(&x.e, &x.control, (0, x.f[0].hub), &x.t);
    x.day();
    assert_eq!(x.f[0].treasury, before + levy - upkeep);
    assert!(!x.f[0].unpaid);
}

#[test]
fn daily_an_empty_treasury_that_cannot_pay_is_in_unrest() {
    let mut x = fixture();
    for w in &mut x.e.worlds {
        w.met_pct = 0;
    }
    x.f[0].treasury = 0;
    x.day();
    assert!(x.f[0].unpaid);
    assert_eq!(x.f[0].treasury, 0);
}

#[test]
fn daily_a_world_reaching_control_changes_hands() {
    let mut x = fixture();
    let w = (0..x.control.len())
        .find(|&w| x.control[w] == INDEPENDENT)
        .unwrap_or(0);
    x.e.worlds[w].influence[2] = 700;
    let events = x.day();
    let world = u16::try_from(w).unwrap_or(0);
    assert!(events.contains(&EventKind::WorldChangedHands {
        world,
        from: INDEPENDENT,
        to: 2
    }));
    assert_eq!(x.control[w], 2);
    assert!(x.f[2].peak_worlds >= 1);
}

#[test]
fn daily_a_leader_at_the_end_of_their_life_is_succeeded() {
    let mut x = fixture();
    x.f[1].leader.until_day = 3;
    let events = x.day();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::LeaderSucceeded { faction: 1, .. }))
    );
    assert_eq!(x.f[1].leader.since_day, 3);
    assert!(x.f[1].leader.until_day > 3);
}

#[test]
fn daily_a_challenge_overthrows_the_leader() {
    let mut x = fixture();
    // Faction 0 is Cromdar (challenge); its leader is past grace.
    x.e.day = x.t.challenge.grace_days + 3;
    x.f[0].leader.since_day = 0;
    x.f[0].temper.lost_war = true;
    let events = x.day();
    assert!(events.iter().any(|e| matches!(
        e,
        EventKind::LeaderSucceeded {
            faction: 0,
            overthrown: true,
            ..
        }
    )));
    assert!(!x.f[0].temper.lost_war);
    assert_eq!(x.f[0].leader.since_day, x.e.day);
}

#[test]
fn daily_without_the_trait_a_lost_war_brings_no_challenge() {
    let mut x = fixture();
    // Faction 2 is the Merchants (no challenge).
    x.e.day = x.t.challenge.grace_days + 3;
    x.f[2].leader.since_day = 0;
    x.f[2].temper.lost_war = true;
    let events = x.day();
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, EventKind::LeaderSucceeded { faction: 2, .. }))
    );
}

#[test]
fn daily_peace_builds_war_need_into_desperation() {
    let mut x = fixture();
    x.f[0].temper.peace_days = 365 * 3;
    x.day();
    let need = x.f[0].temper.war_need(&x.f[0].traits);
    assert!(need >= 90, "{need}");
    let held = x.control.iter().filter(|&&c| c == 0).count() as u64;
    let (_, upkeep) = realm::day_accounts(&x.e, &x.control, (0, x.f[0].hub), &x.t);
    assert!(politics::desperation(&x.f[0], (held, upkeep), &x.t) >= need);
}

#[test]
fn daily_war_need_alone_is_no_weak_spell() {
    let mut x = fixture();
    x.f[0].temper.peace_days = 365 * 10;
    x.day();
    assert_eq!(x.f[0].temper.weak_days, 0);
}

#[test]
fn daily_on_its_day_a_faction_acts_and_others_wait() {
    let mut x = fixture();
    // Everyone has seen every market, so each has options to weigh.
    for f in &mut x.f {
        for s in 0..x.e.world_systems().iter().copied().max().unwrap_or(0) + 1 {
            crate::factions::watch(f, s, &x.e.local(s), 0);
        }
    }
    x.e.day = 7; // faction 0's day of the week, and the weekly step
    let rngs: Vec<_> = x.f.iter().map(|f| f.rng.clone()).collect();
    x.day();
    assert_ne!(x.f[0].rng, rngs[0]);
    assert_eq!(x.f[1].rng, rngs[1]);
    assert_eq!(x.f[2].rng, rngs[2]);
}

/// Fixture on a weekly day with faction 0 holding a world outside its
/// home region (at 700); returns the fixture and that world.
fn far_world_fixture() -> (Fixture, usize) {
    let mut x = fixture();
    x.e.day = 7;
    let hub = x.f[0].hub;
    let systems = x.e.world_systems().to_vec();
    let w = (0..x.control.len())
        .find(|&w| x.cores[w] == INDEPENDENT && systems[w] != hub)
        .unwrap_or(0);
    x.e.worlds[w].influence = vec![0; x.f.len()];
    x.e.worlds[w].influence[0] = 700;
    x.control[w] = 0;
    (x, w)
}

#[test]
fn daily_a_hegemon_far_worlds_wear_down_from_strife() {
    let (mut plain, w) = far_world_fixture();
    let (mut hegemon, _) = far_world_fixture();
    let t = hegemon.t.hegemony;
    hegemon.scores[0] = t.end_pct + 10;
    hegemon.hegemon = Some((0, 7));
    plain.day();
    hegemon.day();
    let loss = t.strife(t.end_pct + 10, 0);
    assert!(loss > 0);
    assert_eq!(
        u32::from(hegemon.e.worlds[w].influence[0]) + loss,
        u32::from(plain.e.worlds[w].influence[0])
    );
}

#[test]
fn daily_strife_grows_with_years_as_hegemon() {
    let (mut young, w) = far_world_fixture();
    let (mut old, _) = far_world_fixture();
    let end = young.t.hegemony.end_pct;
    young.scores[0] = end;
    old.scores[0] = end;
    young.hegemon = Some((0, 0));
    old.e.day = 7 * 53 * 10;
    old.hegemon = Some((0, 0));
    young.day();
    old.day();
    assert!(
        old.e.worlds[w].influence[0] < young.e.worlds[w].influence[0],
        "{} vs {}",
        old.e.worlds[w].influence[0],
        young.e.worlds[w].influence[0]
    );
}

#[test]
fn daily_strife_outlasts_the_hegemony_until_the_score_falls() {
    // At `strife_until_pct` the score term is 0; two years in, the years
    // term still bites.
    let (mut x, w) = far_world_fixture();
    let (mut plain, _) = far_world_fixture();
    for y in [&mut x, &mut plain] {
        y.e.day = 7 * 105;
        y.scores[0] = y.t.hegemony.strife_until_pct;
    }
    x.f[0].strife_since = Some(0);
    x.day();
    plain.day();
    assert!(
        x.e.worlds[w].influence[0] < plain.e.worlds[w].influence[0],
        "still in strife"
    );
    assert_eq!(x.f[0].strife_since, Some(0));
}

#[test]
fn daily_strife_ends_below_strife_until_pct() {
    let (mut x, w) = far_world_fixture();
    x.f[0].strife_since = Some(0);
    x.scores[0] = x.t.hegemony.strife_until_pct - 1;
    let (mut plain, _) = far_world_fixture();
    plain.scores[0] = x.scores[0];
    x.day();
    plain.day();
    assert_eq!(x.f[0].strife_since, None);
    assert_eq!(x.e.worlds[w].influence[0], plain.e.worlds[w].influence[0]);
}

#[test]
fn daily_becoming_hegemon_starts_strife_from_that_day() {
    let (mut x, _) = far_world_fixture();
    x.scores[0] = x.t.hegemony.threshold_pct;
    x.hegemon = Some((0, 5));
    x.day();
    assert_eq!(x.f[0].strife_since, Some(5));
}

#[test]
fn daily_a_world_lost_to_strife_secedes_and_is_remembered() {
    let (mut x, w) = far_world_fixture();
    x.scores[0] = 100;
    x.hegemon = Some((0, 7));
    x.e.worlds[w].influence[0] = u16::try_from(x.t.influence.keep).unwrap_or(0);
    x.day();
    let world = u16::try_from(w).unwrap_or(0);
    assert_eq!(x.f[0].seceded, vec![(world, 7)]);
    assert_eq!(x.e.worlds[w].influence[0], 0);
    assert_eq!(x.control[w], INDEPENDENT);
}

#[test]
fn daily_a_secession_is_forgotten_after_secession_days() {
    let (mut x, _) = far_world_fixture();
    let days = x.t.hegemony.secession_days;
    x.e.day = 7 * (days / 7 + 2);
    x.f[0].seceded = vec![(5, 0), (6, x.e.day - 7)];
    x.day();
    assert_eq!(x.f[0].seceded, vec![(6, x.e.day - 7)]);
}

#[test]
fn daily_without_a_hegemon_there_is_no_strife() {
    let (mut plain, w) = far_world_fixture();
    let (mut scored, _) = far_world_fixture();
    scored.scores[0] = 100;
    plain.day();
    scored.day();
    assert_eq!(
        plain.e.worlds[w].influence[0],
        scored.e.worlds[w].influence[0]
    );
}
