use sim_data::Content;

use super::super::trader::{Cargo, Pilot, Place};
use super::*;
use crate::config::GenConfig;
use crate::contracts::Offer;
use crate::galaxy::Galaxy;

fn setup() -> Economy {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(3), &c);
    Economy::new(&galaxy, &c, 3)
}

/// World 0, its system, and trader 0 docked there with an empty hold.
fn docked(e: &mut Economy) -> (u16, u16) {
    let (w, s) = (0, e.world_system(0));
    let t = &mut e.traders[0];
    t.place = Place::Docked {
        system: s,
        world: w,
        until: 0,
    };
    t.hold.clear();
    t.hire = None;
    t.job = None;
    t.credits = 1_000;
    (w, s)
}

fn lot(good: u8, qty: u32) -> Cargo {
    Cargo {
        good,
        qty,
        paid: 1,
        sell_at: 0,
    }
}

fn post(e: &mut Economy, task: Task, (at, at_system): (u16, u16), bond: u64) -> u32 {
    let offer = Offer {
        id: 0,
        task,
        at,
        at_system,
        reward: 500,
        bond,
        posted: 0,
        deadline: 30,
    };
    e.contracts.post(offer, Payer::World(at), false)
}

fn deliver(w: u16, s: u16) -> Task {
    Task::Deliver {
        good: 0,
        qty: 5,
        to: w,
        to_system: s,
    }
}

/// Another system than `s` (the first other one with worlds).
fn elsewhere(e: &Economy, s: u16) -> (u16, u16) {
    let w = (0..e.worlds.len())
        .find(|&w| e.world_system(w) != s)
        .unwrap_or(0);
    let w = u16::try_from(w).unwrap_or(0);
    (w, e.world_system(usize::from(w)))
}

#[test]
fn take_at_posting_planet_sets_job_and_takes_bond() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    let id = post(&mut e, deliver(far, fs), (w, s), 300);
    assert_eq!(e.take(0, id, 0), Ok(()));
    assert_eq!(e.traders[0].job, Some(id));
    assert_eq!(e.traders[0].credits, 700);
    assert!(e.contracts.get(id).and_then(|c| c.taker).is_some());
}

#[test]
fn take_errors_name_the_reason() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    let other = post(&mut e, deliver(far, fs), (far, fs), 0);
    assert_eq!(e.take(0, other, 0), Err(TakeError::NotHere));
    assert_eq!(e.take(0, 999, 0), Err(TakeError::Gone));
    let dear = post(&mut e, deliver(far, fs), (w, s), 5_000);
    assert_eq!(e.take(0, dear, 0), Err(TakeError::Bond));
    let id = post(&mut e, deliver(far, fs), (w, s), 0);
    assert_eq!(e.take(0, id, 0), Ok(()));
    let next = post(&mut e, deliver(far, fs), (w, s), 0);
    assert_eq!(e.take(0, next, 0), Err(TakeError::Busy));
    e.traders[1].place = e.traders[0].place.clone();
    e.traders[1].job = None;
    e.traders[1].hire = None;
    assert_eq!(e.take(1, id, 0), Err(TakeError::Gone));
    e.traders[1].place = Place::Lost {
        system: s,
        until: 0,
    };
    assert_eq!(e.take(1, next, 0), Err(TakeError::NotDocked));
}

#[test]
fn take_marked_crew_is_refused() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let crew = e.traders[0].crew;
    e.reputation.worlds[usize::from(w)].set(crew, -500);
    let id = post(&mut e, deliver(w, s), (w, s), 0);
    assert_eq!(e.take(0, id, 0), Err(TakeError::Refused));
}

#[test]
fn take_with_goods_aboard_delivers_at_once() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    e.traders[0].hold = vec![lot(0, 8)];
    let stock = e.worlds[usize::from(w)].stock[0];
    let id = post(&mut e, deliver(w, s), (w, s), 0);
    let credits = e.traders[0].credits;
    assert_eq!(e.take(0, id, 0), Ok(()));
    assert!(e.traders[0].credits >= credits + 500);
    assert_eq!(e.worlds[usize::from(w)].stock[0], stock + 5);
    assert_eq!(e.held(0, 0), 3);
    assert!(e.contracts.get(id).is_none() && e.traders[0].job.is_none());
    assert_eq!(e.contracts.stats.done[0], 1);
}

#[test]
fn keeps_contract_cargo_bound_elsewhere() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    let id = post(&mut e, deliver(far, fs), (w, s), 0);
    assert_eq!(e.take(0, id, 0), Ok(()));
    assert!(e.keeps(0, w, 0));
    assert!(!e.keeps(0, far, 0));
    assert!(!e.keeps(0, w, 1));
}

#[test]
fn scout_turns_home_in_target_system_and_is_paid_home() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    let task = Task::Scout {
        system: fs,
        world: far,
    };
    let id = post(&mut e, task, (w, s), 0);
    assert_eq!(e.take(0, id, 0), Ok(()));
    e.progress_job(0, (fs, far), 10);
    assert!(e.contracts.get(id).is_some_and(|c| c.homeward));
    let credits = e.traders[0].credits;
    e.progress_job(0, (s, w), 20);
    assert_eq!(e.traders[0].credits, credits + 500);
    assert!(e.contracts.get(id).is_none());
}

#[test]
fn rescue_brings_stranded_crew_home() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    e.contracts.tuning.rescue.stranded_pct = 100;
    assert!(matches!(e.traders[1].pilot, Pilot::Planner));
    e.lose(1, fs, 10_000);
    let crew = e.traders[1].crew;
    let task = Task::Rescue {
        system: fs,
        world: far,
    };
    let id = post(&mut e, task, (w, s), 0);
    e.contracts.wrecks[0].contract = Some(id);
    assert_eq!(e.take(0, id, 0), Ok(()));
    e.progress_job(0, (fs, far), 10);
    assert_eq!(e.contracts.wrecks[0].aboard, Some(0));
    e.progress_job(0, (s, w), 20);
    assert!(e.contracts.wrecks.is_empty());
    assert_eq!(e.contracts.stats.rescued, 1);
    let t = &e.traders[1];
    assert_eq!(t.crew, crew);
    assert!(matches!(t.place, Place::Docked { world, .. } if world == w));
}

#[test]
fn lose_strands_planner_crew_only_by_chance() {
    let mut e = setup();
    e.contracts.tuning.rescue.stranded_pct = 0;
    e.lose(1, 2, 100);
    assert!(e.contracts.wrecks.is_empty());
    e.contracts.tuning.rescue.stranded_pct = 100;
    e.lose(2, 2, 100);
    assert_eq!(e.contracts.wrecks.len(), 1);
    assert_eq!(e.contracts.wrecks[0].trader, 2);
}

#[test]
fn lose_rescuer_loses_the_crew_it_carried() {
    let mut e = setup();
    e.contracts.tuning.rescue.stranded_pct = 100;
    e.lose(1, 2, 100);
    e.contracts.wrecks[0].aboard = Some(3);
    e.contracts.tuning.rescue.stranded_pct = 0;
    e.lose(3, 2, 100);
    assert!(e.contracts.wrecks.is_empty());
}

/// Trader 0, docked at a world of faction 0's with 700 influence and no
/// fleet, has taken a smuggling job into it from world 0's board.
fn smuggling(e: &mut Economy) -> (u32, u16, u16) {
    let (w, s) = docked(e);
    let (far, fs) = elsewhere(e, s);
    let mut control = vec![INDEPENDENT; e.worlds.len()];
    control[usize::from(far)] = 0;
    e.reputation.set_owners(&control);
    let world = &mut e.worlds[usize::from(far)];
    world.influence = vec![700, 0, 0];
    world.forces = vec![0, 0, 0];
    let task = Task::Smuggle {
        good: 0,
        qty: 5,
        to: far,
        to_system: fs,
    };
    let id = post(e, task, (w, s), 0);
    assert_eq!(e.take(0, id, 0), Ok(()));
    e.traders[0].hold = vec![lot(0, 5)];
    (id, far, fs)
}

#[test]
fn smuggle_landed_cuts_influence_and_heads_home() {
    let mut e = setup();
    e.contracts.tuning.smuggle.caught_unpatrolled_pct = 0;
    let (id, far, fs) = smuggling(&mut e);
    e.progress_job(0, (fs, far), 10);
    let cut = u16::try_from(e.contracts.tuning.smuggle.influence).unwrap_or(0);
    assert_eq!(e.worlds[usize::from(far)].influence[0], 700 - cut);
    assert_eq!(e.held(0, 0), 0);
    assert!(e.contracts.get(id).is_some_and(|c| c.homeward));
    assert!(e.traders[0].alignment[0] < 0);
}

#[test]
fn smuggle_caught_loses_goods_and_fails() {
    let mut e = setup();
    e.contracts.tuning.smuggle.caught_unpatrolled_pct = 100;
    let (id, far, fs) = smuggling(&mut e);
    let crew = e.traders[0].crew;
    e.progress_job(0, (fs, far), 10);
    assert_eq!(e.worlds[usize::from(far)].influence[0], 700);
    assert_eq!(e.held(0, 0), 0);
    assert!(e.contracts.get(id).is_none() && e.traders[0].job.is_none());
    assert_eq!(e.contracts.stats.caught, 1);
    assert!(e.reputation.worlds[usize::from(far)].get(crew) < 0);
}

#[test]
fn daily_out_of_time_fails_with_broken_contract() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    let id = post(&mut e, deliver(far, fs), (w, s), 200);
    assert_eq!(e.take(0, id, 0), Ok(()));
    let purse = e.worlds[usize::from(w)].purse;
    e.day = 31;
    e.contracts_daily();
    assert!(e.contracts.get(id).is_none() && e.traders[0].job.is_none());
    assert_eq!(e.contracts.stats.failed[0], 1);
    assert_eq!(e.worlds[usize::from(w)].purse, purse + 700);
    assert!(e.reputation.worlds[usize::from(w)].get(e.traders[0].crew) < 0);
}

#[test]
fn daily_untaken_out_of_time_lapses_back_to_purse() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    let id = post(
        &mut e,
        Task::Scout {
            system: fs,
            world: far,
        },
        (w, s),
        0,
    );
    e.day = 31;
    e.contracts_daily();
    assert!(e.contracts.get(id).is_none());
    assert_eq!(e.contracts.stats.lapsed[1], 1);
    assert_eq!(e.worlds[usize::from(w)].purse, 500);
}

#[test]
fn daily_taker_lost_fails_without_deed() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    let id = post(&mut e, deliver(far, fs), (w, s), 0);
    assert_eq!(e.take(0, id, 0), Ok(()));
    let crew = e.traders[0].crew;
    e.lose(0, s, 100);
    e.contracts_daily();
    assert!(e.contracts.get(id).is_none());
    assert_eq!(e.reputation.worlds[usize::from(w)].get(crew), 0);
}

#[test]
fn daily_rescue_whose_crew_died_is_withdrawn_with_bond_back() {
    let mut e = setup();
    let (w, s) = docked(&mut e);
    let (far, fs) = elsewhere(&e, s);
    e.contracts.tuning.rescue.stranded_pct = 100;
    e.lose(1, fs, 10_000);
    let id = post(
        &mut e,
        Task::Rescue {
            system: fs,
            world: far,
        },
        (w, s),
        100,
    );
    e.contracts.wrecks[0].contract = Some(id);
    assert_eq!(e.take(0, id, 0), Ok(()));
    e.day = e.contracts.wrecks[0].until + 1;
    e.contracts_daily();
    assert!(e.contracts.get(id).is_none() && e.traders[0].job.is_none());
    assert_eq!(e.traders[0].credits, 1_000);
    assert!(e.contracts.wrecks.is_empty());
}

#[test]
fn post_deliveries_posts_for_needed_shortage_paid_from_purse() {
    let mut e = setup();
    let w = 0usize;
    let g = e.worlds[w].needed.trailing_zeros() as usize;
    e.worlds[w].stock[g] = 0;
    e.short[w] = 1 << g;
    e.worlds[w].purse = 1_000_000;
    e.post_deliveries(&mut []);
    let good = u8::try_from(g).unwrap_or(0);
    assert!(e.contracts.delivery_open(0, good));
    assert!(e.worlds[w].purse < 1_000_000);
}

#[test]
fn post_deliveries_without_money_posts_nothing() {
    let mut e = setup();
    let w = 0usize;
    let g = e.worlds[w].needed.trailing_zeros() as usize;
    e.worlds[w].stock[g] = 0;
    e.short[w] = 1 << g;
    e.worlds[w].purse = 0;
    e.post_deliveries(&mut []);
    assert!(e.contracts.list.is_empty());
}

#[test]
fn post_deliveries_keeps_to_board_size() {
    let mut e = setup();
    let w = 0usize;
    e.short[w] = e.worlds[w].needed;
    for g in 0..e.worlds[w].stock.len() {
        e.worlds[w].stock[g] = 0;
    }
    e.worlds[w].purse = u64::MAX / 2;
    e.post_deliveries(&mut []);
    let most = e.contracts.tuning.board.local_max;
    assert!(e.contracts.count_at(0, false, None) <= most);
}

#[test]
fn selling_to_independent_world_fills_its_purse() {
    let mut e = setup();
    let (w, _) = docked(&mut e);
    e.traders[0].hold = vec![lot(0, 50)];
    let earned = e.sell(0, w, 0, 50, 0);
    let pct = u64::from(e.contracts.tuning.board.purse_pct);
    assert_eq!(e.worlds[usize::from(w)].purse, earned * pct / 100);
}
