use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::galaxy::Galaxy;
use crate::time::HOURS_PER_DAY;

fn setup(seed: u64) -> Economy {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(seed), &c);
    Economy::new(&galaxy, &c, seed)
}

fn run_days(e: &mut Economy, days: u64) {
    for d in 0..days {
        for h in 0..HOURS_PER_DAY {
            e.step_hour(d * HOURS_PER_DAY + h);
        }
        e.step_day();
    }
}

#[test]
fn parallel_planning_matches_serial_planning_exactly() {
    for seed in [1, 2, 3] {
        let mut serial = setup(seed);
        let mut parallel = setup(seed);
        parallel.parallel = true;
        run_days(&mut serial, 200);
        run_days(&mut parallel, 200);
        assert_eq!(serial.worlds, parallel.worlds, "seed {seed}");
        assert_eq!(serial.traders, parallel.traders, "seed {seed}");
        assert_eq!(serial.stats, parallel.stats, "seed {seed}");
    }
}

#[test]
fn step_plans_leaves_traders_not_yet_due_alone() {
    let mut e = setup(1);
    for t in &mut e.traders {
        if let Place::Docked { until, .. } = &mut t.place {
            *until = 1_000;
        }
    }
    let before = e.traders.clone();
    e.step_plans(999);
    assert_eq!(e.traders, before);
}

#[test]
fn step_plans_never_plans_for_a_commanded_trader() {
    let mut e = setup(1);
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    if let Place::Docked { until, .. } = &mut e.traders[p].place {
        *until = 0;
    }
    let before = e.traders[p].clone();
    e.step_plans(10);
    assert_eq!(e.traders[p], before);
}

#[test]
fn buyable_is_capped_at_what_is_still_spare() {
    let e = setup(1);
    let (w, g) = (0..e.worlds.len())
        .find_map(|w| {
            let world = &e.worlds[w];
            (0..world.stock.len())
                .find(|&g| world.stock[g] > world.target(g))
                .map(|g| (w, g))
        })
        .unwrap_or_else(|| panic!("nothing spare"));
    let spare = e.worlds[w].stock[g] - e.worlds[w].target(g);
    let (w16, g8) = (u16::try_from(w).unwrap_or(0), u8::try_from(g).unwrap_or(0));
    let got = e.buyable(0, w16, g8, u32::MAX);
    assert!(u64::from(got) <= spare);
}

#[test]
fn buyable_with_nothing_spare_is_zero() {
    let mut e = setup(1);
    let target = e.worlds[0].target(0);
    e.worlds[0].stock[0] = target;
    assert_eq!(e.buyable(0, 0, 0, 100), 0);
}
