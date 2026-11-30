use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::factions::{PactState, place};
use crate::galaxy::Galaxy;

/// Factions in id order: Cromdar 0 (war need, manpower, challenge),
/// Federation 1 (restraint), Merchants 2.
const CROMDAR: u8 = 0;
const FEDERATION: u8 = 1;
const MERCHANTS: u8 = 2;

struct Fixture {
    f: Vec<Faction>,
    e: Economy,
    wars: Wars,
    t: FactionTuning,
}

fn fixture() -> Fixture {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    Fixture {
        f: place(&g, &c, 1),
        e: Economy::new(&g, &c, 1),
        wars: Wars::default(),
        t: c.faction_tuning,
    }
}

impl Fixture {
    fn react(&mut self, events: &[EventKind]) {
        let scene = Scene {
            wars: &self.wars,
            tuning: &self.t,
        };
        react(&mut self.f, &mut self.e, events, &scene);
    }

    fn declare(&mut self, by: u8, on: u8) -> EventKind {
        self.wars
            .declare(by, on, self.e.day)
            .unwrap_or_else(|| panic!("no war"))
    }
}

#[test]
fn fixture_factions_are_in_id_order_with_their_traits() {
    let x = fixture();
    assert_eq!(x.f[usize::from(CROMDAR)].id, "cromdar");
    assert!(x.f[usize::from(FEDERATION)].traits.restraint.is_some());
    assert!(x.f[usize::from(CROMDAR)].traits.war_need.is_some());
}

#[test]
fn war_on_a_restrained_faction_provokes_it_and_it_mobilises() {
    let mut x = fixture();
    let war = x.declare(CROMDAR, FEDERATION);
    x.react(&[war]);
    let fed = &x.f[usize::from(FEDERATION)];
    assert_eq!(
        fed.temper.provocation[usize::from(CROMDAR)],
        x.t.provocation.war_on_it
    );
    let [lo, hi] = fed.traits.restraint.map_or([0, 0], |r| r.mobilise_days);
    let until = fed.temper.mobilised_on;
    assert!((x.e.day + lo..=x.e.day + hi).contains(&until), "{until}");
    assert_eq!(
        x.f[usize::from(CROMDAR)].temper.mobilised_on,
        0,
        "no restraint"
    );
}

#[test]
fn war_on_a_pact_partner_provokes_a_restrained_faction() {
    let mut x = fixture();
    x.f[usize::from(FEDERATION)].pacts.push(PactState {
        with: MERCHANTS,
        until_day: 9999,
    });
    let war = x.declare(CROMDAR, MERCHANTS);
    x.react(&[war]);
    let fed = &x.f[usize::from(FEDERATION)];
    assert_eq!(
        fed.temper.provocation[usize::from(CROMDAR)],
        x.t.provocation.war_on_partner
    );
    assert_eq!(fed.temper.mobilised_on, 0, "not its war");
}

#[test]
fn a_war_starts_a_swing_tally_on_both_sides() {
    let mut x = fixture();
    let war = x.declare(CROMDAR, MERCHANTS);
    x.react(&[war]);
    assert_eq!(x.f[0].temper.war_gains, vec![(MERCHANTS, 0)]);
    assert_eq!(x.f[2].temper.war_gains, vec![(CROMDAR, 0)]);
}

#[test]
fn battle_losses_provoke_a_restrained_side_only() {
    let mut x = fixture();
    x.react(&[EventKind::BattleFought {
        system: 0,
        a: CROMDAR,
        b: FEDERATION,
        lost_a: 2,
        lost_b: 3,
    }]);
    let per = x.t.provocation.per_ship;
    assert_eq!(x.f[1].temper.provocation[0], 3 * per);
    assert_eq!(x.f[0].temper.provocation[1], 0);
}

#[test]
fn a_world_taken_in_war_is_stripped_resists_and_swings() {
    let mut x = fixture();
    let war = x.declare(CROMDAR, FEDERATION);
    x.react(&[war]);
    let before = x.f[0].treasury;
    let stock: u64 = x.e.worlds[5].stock.iter().sum();
    x.react(&[EventKind::WorldChangedHands {
        world: 5,
        from: FEDERATION,
        to: CROMDAR,
    }]);
    assert!(x.f[0].treasury > before, "paid for plunder");
    assert!(x.e.worlds[5].stock.iter().sum::<u64>() < stock);
    assert_eq!(x.f[0].temper.conquests, vec![(5, x.e.day)]);
    assert_eq!(x.f[0].temper.war_gains, vec![(FEDERATION, 1)]);
    assert_eq!(x.f[1].temper.war_gains, vec![(CROMDAR, -1)]);
    let provoked = x.t.provocation.war_on_it + x.t.provocation.per_world;
    assert_eq!(x.f[1].temper.provocation[0], provoked);
}

#[test]
fn a_world_changing_hands_in_peace_is_no_conquest() {
    let mut x = fixture();
    let before = x.f[0].treasury;
    x.react(&[EventKind::WorldChangedHands {
        world: 5,
        from: MERCHANTS,
        to: CROMDAR,
    }]);
    assert_eq!(x.f[0].treasury, before);
    assert!(x.f[0].temper.conquests.is_empty());
}

#[test]
fn a_world_going_independent_provokes_no_one() {
    let mut x = fixture();
    x.react(&[EventKind::WorldChangedHands {
        world: 5,
        from: FEDERATION,
        to: INDEPENDENT,
    }]);
    assert!(x.f[1].temper.provocation.iter().all(|&p| p == 0));
}

#[test]
fn peace_after_losing_more_than_taken_is_a_lost_war() {
    let mut x = fixture();
    x.f[0].temper.war_swing(MERCHANTS, -2);
    x.f[2].temper.war_swing(CROMDAR, 2);
    x.react(&[EventKind::PeaceMade {
        a: CROMDAR,
        b: MERCHANTS,
        days: 100,
    }]);
    assert!(x.f[0].temper.lost_war);
    assert!(!x.f[2].temper.lost_war);
    assert!(x.f[0].temper.war_gains.is_empty());
}

#[test]
fn react_gaining_a_world_starts_growth_again() {
    let mut x = fixture();
    x.e.day = 500;
    x.react(&[EventKind::WorldChangedHands {
        world: 3,
        from: INDEPENDENT,
        to: MERCHANTS,
    }]);
    assert_eq!(x.f[usize::from(MERCHANTS)].temper.grown_on, 500);
    assert_eq!(x.f[usize::from(CROMDAR)].temper.grown_on, 0);
}
