use sim_beliefs::rng::StreamKey;
use sim_data::Content;
use sim_data::factions::FactionTuning;

use super::*;

fn tuning() -> FactionTuning {
    Content::embedded()
        .unwrap_or_else(|e| panic!("{e:?}"))
        .faction_tuning
}

/// Systems 0 - 1 - 2 in a line, 10 hours a lane.
fn line() -> Routes {
    let hours = vec![0, 10, 20, 10, 0, 10, 20, 10, 0];
    let next = vec![0, 1, 1, 0, 1, 2, 1, 1, 2];
    Routes::from_tables(3, hours, next)
}

pub(crate) fn rng() -> RngStream {
    RngStream::derive(
        7,
        StreamKey {
            subsystem: 99,
            index: 0,
        },
    )
}

/// World `world` (in system `world`) seen today with `people` and the two
/// factions' influence.
pub(crate) fn seen(world: u16, people: u64, influence: [u16; 2]) -> Option<Sighting> {
    Some(Sighting {
        world,
        system: world,
        day: 10,
        stock: Vec::new(),
        target: Vec::new(),
        needed: 0,
        people,
        short: 0,
        met_pct: 100,
        influence: influence.to_vec(),
        forces: Vec::new(),
        board: [0; 4],
    })
}

/// Faction 0, holding world 0, rich, with no pacts.
pub(crate) struct Fixture {
    pub(crate) own: Vec<u16>,
    pub(crate) held: Vec<bool>,
    /// Hours from its held systems (worked out from `held` and `routes`).
    pub(crate) reach: Vec<u32>,
    pub(crate) pressure: Vec<u16>,
    pub(crate) known: Vec<Option<Sighting>>,
    pub(crate) systems: Vec<u16>,
    pub(crate) cores: Vec<u8>,
    pub(crate) routes: Routes,
    pub(crate) pacts: Vec<Pact>,
    pub(crate) affinity: Vec<i32>,
    pub(crate) tuning: FactionTuning,
    pub(crate) treasury: u64,
    pub(crate) principle: i32,
    pub(crate) desperation: u32,
    pub(crate) coalition: crate::coalition::CoalitionView<'static>,
    pub(crate) strength: u32,
    pub(crate) truces: Vec<u8>,
    pub(crate) closed: Vec<u16>,
    pub(crate) temper: crate::faction::TemperView<'static>,
}

impl Fixture {
    pub(crate) fn new() -> Self {
        let held = vec![true, false, false];
        let systems = vec![0, 1, 2];
        let routes = line();
        Self {
            reach: reach_table(&held, &systems, &routes),
            own: vec![800, 0, 0],
            held,
            pressure: vec![0, 0, 0],
            known: vec![
                seen(0, 2_000_000, [800, 0]),
                seen(1, 2_000_000, [0, 0]),
                None,
            ],
            systems,
            cores: vec![0, u8::MAX, u8::MAX],
            routes,
            pacts: Vec::new(),
            affinity: vec![0, 0],
            tuning: tuning(),
            treasury: 1_000_000,
            principle: 50,
            desperation: 0,
            coalition: crate::coalition::CoalitionView::default(),
            strength: 0,
            truces: Vec::new(),
            closed: Vec::new(),
            temper: crate::faction::TemperView::default(),
        }
    }

    pub(crate) fn outlook(&self) -> Outlook<'_> {
        Outlook {
            me: 0,
            hub: 0,
            day: 10,
            treasury: self.treasury,
            reserve: 0,
            own: &self.own,
            held: &self.held,
            reach: &self.reach,
            pressure: &self.pressure,
            known: &self.known,
            world_system: &self.systems,
            core_of: &self.cores,
            routes: &self.routes,
            pacts: &self.pacts,
            affinity: &self.affinity,
            drives: [50, 50, 50],
            principle: self.principle,
            aggression: 50,
            desperation: self.desperation,
            tuning: &self.tuning,
            strength: self.strength,
            wars: &[],
            truces: &self.truces,
            invaded: &[],
            supply_reach: 72,
            closed: &self.closed,
            coalition: self.coalition,
            temper: self.temper,
        }
    }

    fn decide(&self) -> Vec<Action> {
        decide(&self.outlook(), &mut rng())
    }
}

#[test]
fn decide_expands_into_a_known_world_within_reach() {
    assert!(
        Fixture::new()
            .decide()
            .contains(&Action::Expand { world: 1 })
    );
}

#[test]
fn decide_never_expands_into_a_world_that_seceded() {
    let mut f = Fixture::new();
    f.closed = vec![1];
    assert!(!f.decide().contains(&Action::Expand { world: 1 }));
}

#[test]
fn decide_never_expands_into_an_unknown_world() {
    let mut f = Fixture::new();
    f.known[1] = None;
    assert!(!f.decide().contains(&Action::Expand { world: 1 }));
}

#[test]
fn decide_never_expands_beyond_reach() {
    let mut f = Fixture::new();
    f.tuning.expand.reach_hours = 5;
    assert!(!f.decide().contains(&Action::Expand { world: 1 }));
}

#[test]
fn decide_with_an_empty_treasury_spends_nothing() {
    let mut f = Fixture::new();
    f.treasury = 0;
    assert!(f.decide().iter().all(|a| cost_of(&f.outlook(), *a) == 0));
}

#[test]
fn decide_takes_at_most_the_actions_allowed() {
    let mut f = Fixture::new();
    f.known[2] = seen(2, 2_000_000, [0, 0]);
    f.tuning.expand.reach_hours = 100;
    f.tuning.actions_per_decision = 1;
    assert_eq!(f.decide().len(), 1);
}

#[test]
fn decide_consolidates_a_held_world_a_rival_presses() {
    let mut f = Fixture::new();
    f.pressure[0] = 350;
    f.known[1] = None;
    assert!(f.decide().contains(&Action::Consolidate { world: 0 }));
}

#[test]
fn decide_leaves_an_unpressed_held_world_alone() {
    let mut f = Fixture::new();
    f.known[1] = None;
    assert!(!f.decide().contains(&Action::Consolidate { world: 0 }));
}

/// Faction 0 has a pact with faction 1, which holds the big world 1.
fn blocked() -> Fixture {
    let mut f = Fixture::new();
    f.known[1] = seen(1, 6_000_000, [0, 700]);
    f.pacts = vec![Pact {
        with: 1,
        until_day: 100,
    }];
    f
}

#[test]
fn decide_never_expands_into_a_pact_partners_world() {
    assert!(!blocked().decide().contains(&Action::Expand { world: 1 }));
}

#[test]
fn decide_unprincipled_faction_breaks_a_pact_that_blocks_a_prize() {
    let mut f = blocked();
    f.principle = 0;
    assert!(f.decide().contains(&Action::BreakPact { with: 1 }));
}

#[test]
fn decide_principled_faction_keeps_the_pact() {
    let mut f = blocked();
    f.principle = 100;
    assert!(!f.decide().contains(&Action::BreakPact { with: 1 }));
}

#[test]
fn decide_proposes_a_pact_to_a_liked_faction() {
    let mut f = Fixture::new();
    f.affinity = vec![0, 60];
    assert!(f.decide().contains(&Action::ProposePact { with: 1 }));
}

#[test]
fn decide_never_proposes_to_a_disliked_faction() {
    let mut f = Fixture::new();
    f.affinity = vec![0, -60];
    assert!(!f.decide().contains(&Action::ProposePact { with: 1 }));
}

#[test]
fn decide_same_rng_same_choice() {
    let f = Fixture::new();
    assert_eq!(f.decide(), f.decide());
}

#[test]
fn pact_score_adds_affinity_contact_and_desperation() {
    let mut f = Fixture::new();
    f.affinity = vec![0, 10];
    f.desperation = 40;
    // World 0: both have influence there (contact 2).
    f.known[0] = seen(0, 2_000_000, [800, 100]);
    assert_eq!(pact_score(&f.outlook(), 1), 10 + 2 + 10);
}

#[test]
fn cost_of_expand_grows_with_distance() {
    let mut f = Fixture::new();
    f.tuning.expand.reach_hours = 100;
    let o = f.outlook();
    let near = cost_of(&o, Action::Expand { world: 1 });
    let far = cost_of(&o, Action::Expand { world: 2 });
    assert!(far > near);
    assert_eq!(cost_of(&o, Action::ProposePact { with: 1 }), 0);
}

#[test]
fn decide_keeps_the_reserve_unless_reckless() {
    let f = Fixture::new();
    let mut o = f.outlook();
    o.treasury = 30_000;
    o.reserve = 25_000;
    let spent: u64 = decide(&o, &mut rng()).iter().map(|a| cost_of(&o, *a)).sum();
    assert_eq!(spent, 0);
    o.desperation = 100;
    let spent: u64 = decide(&o, &mut rng()).iter().map(|a| cost_of(&o, *a)).sum();
    assert!(spent > 0);
}

#[test]
fn decide_never_expands_into_a_world_that_costs_more_than_it_pays() {
    let mut f = Fixture::new();
    // A tiny world: its levy cannot cover even the first world's upkeep.
    f.known[1] = seen(1, 1_000, [0, 0]);
    assert!(!f.decide().contains(&Action::Expand { world: 1 }));
}

#[test]
fn decide_never_proposes_a_pact_it_would_break_at_once() {
    // Faction 1 holds a big world faction 0 wants; with no principle,
    // faction 0 would break a pact over it, so it does not offer one.
    let mut f = Fixture::new();
    f.known[1] = seen(1, 6_000_000, [0, 700]);
    f.affinity = vec![0, 25];
    f.principle = 0;
    assert!(!f.decide().contains(&Action::ProposePact { with: 1 }));
    assert!(!accepts(&f.outlook(), 1));
}

#[test]
fn accepts_a_liked_faction_it_would_keep_faith_with() {
    let mut f = Fixture::new();
    f.affinity = vec![0, 60];
    assert!(accepts(&f.outlook(), 1));
    f.affinity = vec![0, -60];
    assert!(!accepts(&f.outlook(), 1));
}

#[test]
fn reach_table_is_hours_from_the_nearest_held_system() {
    let f = Fixture::new();
    assert_eq!(f.reach, vec![0, 10, 20]);
    assert_eq!(
        reach_table(&[false, false, false], &f.systems, &f.routes),
        vec![NO_ROUTE; 3]
    );
}

#[test]
fn pact_score_stalled_growth_leans_into_pacts() {
    let mut f = Fixture::new();
    f.affinity = vec![0, 10];
    f.desperation = 0;
    let mut o = f.outlook();
    let plain = pact_score(&o, 1);
    o.temper.pact_lean = 20;
    assert_eq!(pact_score(&o, 1), plain + 20);
}
