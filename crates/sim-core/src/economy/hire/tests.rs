use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::economy::trader::Cargo;
use crate::galaxy::Galaxy;

const GOOD: u8 = 1;

struct Setup {
    e: Economy,
    source: u16,
    yard: u16,
}

/// Trader 0 docked at the source with an empty hold, hired to take `GOOD`
/// to a yard in another system that wants 1,000 of it. Both worlds use none
/// of it themselves; the source has 50 to spare.
fn setup() -> Setup {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let mut e = Economy::new(&g, &c, 1);
    let source = 0;
    let yard = (0..e.worlds.len())
        .find(|&w| e.world_system(w) != e.world_system(0))
        .and_then(|w| u16::try_from(w).ok())
        .unwrap_or(0);
    let good = usize::from(GOOD);
    e.worlds[0].stock[good] = e.worlds[0].target(good) + 50;
    e.set_order(usize::from(yard), good, 1000);
    e.worlds[usize::from(yard)].stock[good] = 0;
    let t = &mut e.traders[0];
    (t.hold, t.bulk, t.credits) = (Vec::new(), false, 1_000_000);
    let mut s = Setup { e, source, yard };
    s.dock_at(source);
    s.hire();
    s
}

impl Setup {
    fn dock_at(&mut self, world: u16) {
        let system = self.e.world_system(usize::from(world));
        self.e.traders[0].place = Place::Docked {
            system,
            world,
            until: 0,
        };
    }

    fn hire(&mut self) {
        let run = Run {
            good: GOOD,
            source: self.source,
            yard: self.yard,
        };
        self.e.hire(0, (2, 0), run, (120, 80));
    }

    /// Trader 0's next run from where it is docked.
    fn next(&mut self) -> Plan {
        let Place::Docked { system, .. } = self.e.traders[0].place else {
            panic!("not docked");
        };
        self.e.choose(0, system)
    }

    fn load(&mut self, qty: u32, paid: u32) {
        self.e.traders[0].hold = vec![Cargo {
            good: GOOD,
            qty,
            paid,
            sell_at: self.yard,
        }];
    }

    fn block(&mut self) {
        if let Some(h) = &mut self.e.traders[0].hire {
            h.blocked = true;
        }
    }
}

#[test]
fn next_run_empty_elsewhere_fetches_from_the_source() {
    let mut s = setup();
    s.dock_at(s.yard);
    assert!(matches!(s.next(), Plan::Fetch { world, .. } if world == s.source));
}

#[test]
fn next_run_at_the_source_buys_for_the_yard() {
    let mut s = setup();
    assert!(matches!(
        s.next(),
        Plan::Buy { world, good, sell_at, .. }
            if world == s.source && good == GOOD && sell_at == s.yard
    ));
}

#[test]
fn next_run_with_nothing_left_to_buy_ends_the_hire() {
    let mut s = setup();
    s.e.worlds[0].stock[usize::from(GOOD)] = 0;
    s.next();
    assert_eq!(s.e.traders[0].hire, None);
}

#[test]
fn next_run_loaded_carries_to_the_yard_and_waits_there() {
    let mut s = setup();
    s.load(10, 5);
    assert!(matches!(s.next(), Plan::Carry { sell_at, .. } if sell_at == s.yard));
    s.dock_at(s.yard);
    assert_eq!(s.next(), Plan::Wait);
}

#[test]
fn settle_hire_pays_the_faction_its_share_of_the_profit() {
    let mut s = setup();
    s.load(10, 1);
    s.dock_at(s.yard);
    let before = s.e.traders[0].credits;
    s.e.unload_hire(0, 0);
    let d = s.e.deliveries[0];
    let gained = s.e.traders[0].credits - before;
    let made = gained + d.profit - 10;
    assert_eq!((d.by, d.to, d.good, d.qty), (2, 0, GOOD, 10));
    assert_eq!(d.profit, made * 80 / 100);
    assert!(d.profit > 0);
    assert_eq!(s.e.traders[0].hire, None, "the hire is done");
}

#[test]
fn settle_hire_at_a_loss_takes_nothing() {
    let mut s = setup();
    s.load(10, 1_000_000);
    s.dock_at(s.yard);
    s.e.unload_hire(0, 0);
    assert_eq!(s.e.deliveries[0].profit, 0);
}

#[test]
fn settle_hire_selling_elsewhere_is_not_a_delivery() {
    let mut s = setup();
    s.load(10, 1);
    s.e.sell(0, s.source, GOOD, 10, 0);
    assert!(s.e.deliveries.is_empty());
    assert!(s.e.traders[0].hire.is_some());
}

#[test]
fn unload_hire_blockaded_waits_with_its_cargo() {
    let mut s = setup();
    s.load(10, 1);
    s.dock_at(s.yard);
    s.block();
    s.e.unload_hire(0, 0);
    assert_eq!(s.e.traders[0].held(), 10);
    assert!(s.e.traders[0].hire.is_some());
}

#[test]
fn release_at_the_yard_sells_even_after_a_blockade() {
    let mut s = setup();
    s.load(10, 1);
    s.dock_at(s.yard);
    s.block();
    s.e.release(0, 0);
    assert_eq!(s.e.traders[0].held(), 0);
    assert!(s.e.deliveries.is_empty(), "it was no longer hired");
}

#[test]
fn free_freighter_skips_hired_loaded_and_bulk_ships() {
    let mut s = setup();
    let system = s.e.world_system(usize::from(s.source));
    assert_ne!(s.e.free_freighter(system), Some(0), "hired");
    s.e.traders[0].hire = None;
    assert_eq!(s.e.free_freighter(system), Some(0));
    s.load(1, 1);
    assert_ne!(s.e.free_freighter(system), Some(0), "loaded");
    s.e.traders[0].hold.clear();
    s.e.traders[0].bulk = true;
    assert_ne!(s.e.free_freighter(system), Some(0), "bulk");
}

#[test]
fn free_freighter_never_takes_the_player() {
    let mut s = setup();
    let player = s.e.player.unwrap_or(0);
    let system = s.e.world_system(usize::from(s.source));
    for t in &mut s.e.traders {
        t.bulk = true;
    }
    s.e.traders[player].bulk = false;
    s.e.traders[player].hold.clear();
    s.e.traders[player].place = Place::Docked {
        system,
        world: s.source,
        until: u64::MAX,
    };
    assert_eq!(s.e.free_freighter(system), None);
}
