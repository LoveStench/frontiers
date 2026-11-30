use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::economy::trader::Place;
use crate::factions::{place, watch};
use crate::galaxy::Galaxy;

/// Factions in id order.
const CROMDAR: u8 = 0;
const FEDERATION: u8 = 1;
const MERCHANTS: u8 = 2;

struct Setup {
    f: Vec<Faction>,
    e: Economy,
    m: Military,
    wars: Wars,
}

/// Cromdar and the Federation at war; the Merchants have just seen both
/// yards, which want war goods, and one market with plenty. Two freighters
/// are free at their hub.
fn setup() -> Setup {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let mut e = Economy::new(&g, &c, 1);
    let mut f = place(&g, &c, 1);
    let m = Military::new(&c, 1);
    let good = usize::from(m.war_goods()[0]);
    for w in 0..e.worlds.len() {
        e.worlds[w].influence = vec![0; 3];
    }
    for side in [CROMDAR, FEDERATION] {
        let hub = f[usize::from(side)].hub;
        for w in (0..e.worlds.len())
            .filter(|&w| e.world_system(w) == hub)
            .collect::<Vec<_>>()
        {
            e.worlds[w].influence[usize::from(side)] = 500;
            e.set_order(w, good, 1000);
            e.worlds[w].stock[good] = 0;
        }
    }
    let hub = f[usize::from(MERCHANTS)].hub;
    let at_hub = (0..e.worlds.len()).find(|&w| e.world_system(w) == hub);
    e.worlds[at_hub.unwrap_or(0)].stock[good] = 1_000_000;
    for side in [CROMDAR, FEDERATION, MERCHANTS] {
        let system = f[usize::from(side)].hub;
        let local = e.local(system);
        watch(&mut f[usize::from(MERCHANTS)], system, &local, 0);
    }
    free_two(&mut e, hub);
    let mut wars = Wars::default();
    wars.declare(CROMDAR, FEDERATION, 0);
    Setup { f, e, m, wars }
}

/// Only traders 0 and 1 are free for hire, at `hub`.
fn free_two(e: &mut Economy, hub: u16) {
    for i in 0..e.traders.len() {
        e.traders[i].bulk = i >= 2;
        e.traders[i].hold.clear();
        if i < 2 {
            e.traders[i].place = Place::Docked {
                system: hub,
                world: 0,
                until: 0,
            };
        }
    }
}

impl Setup {
    fn day(&mut self) -> Vec<EventKind> {
        let mut events = Vec::new();
        let front = Front {
            wars: &self.wars,
            military: &self.m,
            hour: 0,
        };
        daily(&mut self.f, &mut self.e, &front, &mut events);
        events
    }

    /// The sides the hired freighters are supplying.
    fn sides(&self) -> Vec<u8> {
        let hires = self.e.traders.iter().filter_map(|t| t.hire);
        hires.map(|h| h.to).collect()
    }
}

#[test]
fn daily_supplies_both_sides_in_turn() {
    let mut s = setup();
    s.day();
    s.day();
    assert_eq!(s.sides(), vec![CROMDAR, FEDERATION]);
}

#[test]
fn daily_in_peace_hires_nobody() {
    let mut s = setup();
    s.wars = Wars::default();
    s.day();
    assert!(s.sides().is_empty());
}

#[test]
fn daily_a_supplier_at_war_itself_hires_nobody() {
    let mut s = setup();
    s.wars.declare(MERCHANTS, CROMDAR, 0);
    s.day();
    assert!(s.sides().is_empty());
}

#[test]
fn daily_without_the_trait_hires_nobody() {
    let mut s = setup();
    s.f[usize::from(MERCHANTS)].traits.supplier = None;
    s.day();
    assert!(s.sides().is_empty());
}

#[test]
fn daily_a_yard_it_never_saw_gets_nothing() {
    let mut s = setup();
    s.f[usize::from(MERCHANTS)].beliefs.worlds.fill(None);
    s.day();
    assert!(s.sides().is_empty());
}

#[test]
fn daily_ends_hires_when_the_war_ends_or_time_runs_out() {
    let mut s = setup();
    s.day();
    s.wars = Wars::default();
    s.day();
    assert!(s.sides().is_empty(), "the war ended");
    let mut s = setup();
    s.day();
    s.e.day = 120;
    s.f[usize::from(MERCHANTS)].traits.supplier = None;
    s.day();
    assert!(s.sides().is_empty(), "out of time");
}

#[test]
fn daily_an_enemy_fleet_at_the_yard_blockades_it() {
    let mut s = setup();
    s.day();
    let hub = s.f[usize::from(CROMDAR)].hub;
    s.m.grant_fleets(FEDERATION, hub, 1);
    s.day();
    let blocked = |s: &Setup| s.e.traders[0].hire.map(|h| (h.to, h.blocked));
    assert_eq!(blocked(&s), Some((CROMDAR, true)));
    s.m.disband(FEDERATION);
    s.day();
    assert_eq!(blocked(&s), Some((CROMDAR, false)));
}

#[test]
fn bank_pays_the_supplier_and_tells_the_tale() {
    let mut s = setup();
    let before = s.f[usize::from(MERCHANTS)].treasury;
    s.e.deliveries.push(Delivery {
        by: MERCHANTS,
        to: CROMDAR,
        good: 3,
        qty: 40,
        profit: 900,
    });
    let events = s.day();
    assert_eq!(s.f[usize::from(MERCHANTS)].treasury, before + 900);
    assert_eq!(
        events,
        vec![EventKind::WarGoodsDelivered {
            by: MERCHANTS,
            to: CROMDAR,
            good: 3,
            qty: 40
        }]
    );
}
