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
    /// Each faction's true hegemony score.
    scores: Vec<u32>,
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

#[test]
fn daily_a_hegemon_pays_more_upkeep_for_strife() {
    let mut plain = fixture();
    let mut strong = fixture();
    strong.scores[0] = strong.t.hegemony.threshold_pct + 20;
    plain.day();
    strong.day();
    assert!(
        strong.f[0].treasury < plain.f[0].treasury,
        "{} vs {}",
        strong.f[0].treasury,
        plain.f[0].treasury
    );
    assert_eq!(
        plain.f[1].treasury, strong.f[1].treasury,
        "others unchanged"
    );
}
