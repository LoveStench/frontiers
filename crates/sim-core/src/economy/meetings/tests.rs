use sim_data::Content;

use super::super::trader::Place;
use super::*;
use crate::config::GenConfig;
use crate::galaxy::Galaxy;

fn setup() -> Economy {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(3), &c);
    Economy::new(&galaxy, &c, 3)
}

/// Traders 0, 1 and 2 docked at world `w`, 1 and 2 friends of 0; every
/// other trader at sea.
fn three_at(e: &mut Economy, w: u16) {
    let system = e.world_system(usize::from(w));
    for (i, t) in e.traders.iter_mut().enumerate() {
        t.place = if i < 3 {
            Place::Docked {
                system,
                world: w,
                until: 0,
            }
        } else {
            Place::Lost { system, until: 0 }
        };
        t.avoid.clear();
    }
    let (a, b) = (seat(e, 0), seat(e, 1));
    e.crews.rescued(a, b, 0);
    e.crews.rescued(b, a, 0);
    e.index_docked();
}

/// Trader `i`'s (slot, crew).
fn seat(e: &Economy, i: usize) -> (u32, u32) {
    (u32::try_from(i).unwrap_or(0), e.traders[i].crew)
}

fn aid(e: &Economy) -> u8 {
    e.reputation.known.aid
}

#[test]
fn witnessed_seen_by_crews_docked_there() {
    let mut e = setup();
    three_at(&mut e, 0);
    let (doer, watcher) = (e.traders[2].crew, seat(&e, 1));
    e.witnessed(2, 0, aid(&e));
    assert!(e.crews.opinion(watcher, doer) > 0);
}

#[test]
fn witnessed_not_seen_from_another_planet() {
    let mut e = setup();
    three_at(&mut e, 0);
    e.traders[1].place = Place::Docked {
        system: 0,
        world: 1,
        until: 0,
    };
    let (doer, watcher) = (e.traders[2].crew, seat(&e, 1));
    e.witnessed(2, 0, aid(&e));
    assert_eq!(e.crews.opinion(watcher, doer), 0);
}

#[test]
fn witnessed_trade_goes_unnoticed() {
    let mut e = setup();
    three_at(&mut e, 0);
    let before = e.crews.clone();
    e.witnessed(2, 0, e.reputation.known.trade);
    assert_eq!(e.crews, before);
}

#[test]
fn gossip_friends_swap_pirate_reports() {
    let mut e = setup();
    three_at(&mut e, 0);
    e.traders[1].avoid = vec![(9, 40)];
    e.gossip(0, 0);
    assert_eq!(e.traders[0].avoid, vec![(9, 40)]);
    assert_eq!(e.crews.stats.gossip, 1);
}

#[test]
fn gossip_strangers_share_nothing() {
    let mut e = setup();
    three_at(&mut e, 0);
    e.traders[2].avoid = vec![(9, 40)];
    e.gossip(0, 0);
    assert!(e.traders[0].avoid.is_empty());
    assert_eq!(e.crews.stats.gossip, 1, "only with the friend");
}

#[test]
fn gossip_one_sided_liking_shares_nothing() {
    let mut e = setup();
    three_at(&mut e, 0);
    let (a, c) = (seat(&e, 0), seat(&e, 2));
    e.crews.rescued(a, c, 0);
    e.traders[2].avoid = vec![(9, 40)];
    e.gossip(0, 0);
    assert!(e.traders[0].avoid.is_empty());
}

#[test]
fn gossip_takes_only_newer_boards() {
    let mut e = setup();
    three_at(&mut e, 0);
    let mut s = e.traders[0].memory[0].clone();
    s.board = [1, 0, 0, 0];
    s.day = 5;
    e.traders[0].memory = vec![s.clone()];
    let mut newer = s.clone();
    newer.board = [3, 1, 0, 0];
    newer.day = 9;
    e.traders[1].memory = vec![newer];
    e.gossip(0, 0);
    let w = s.world;
    assert_eq!(e.traders[0].board_of(w), Some(([3, 1, 0, 0], 9)));
    assert_eq!(
        e.traders[0].memory[0].day, 5,
        "the market sighting is its own"
    );
    assert_eq!(e.traders[1].board_of(w), Some(([3, 1, 0, 0], 9)));
    assert!(
        e.traders[1].heard_boards.is_empty(),
        "the older is not passed back"
    );
}

#[test]
fn hear_news_board_passed_by_a_new_sighting_is_dropped() {
    let mut e = setup();
    three_at(&mut e, 0);
    let mut s = e.traders[0].memory[0].clone();
    s.day = 5;
    e.traders[0].memory = vec![s.clone()];
    let mut newer = s.clone();
    newer.day = 9;
    e.traders[1].memory = vec![newer];
    e.gossip(0, 0);
    assert_eq!(e.traders[0].heard_boards.len(), 1);
    e.traders[0].memory[0].day = 12;
    e.traders[2].memory = Vec::new();
    let news = news_of(&e.traders[2]);
    e.traders[0].hear_news(&news, 12);
    assert!(e.traders[0].heard_boards.is_empty());
}

#[test]
fn gossip_does_not_pass_on_market_news() {
    let mut e = setup();
    three_at(&mut e, 0);
    let mut s = e.traders[1].memory[0].clone();
    s.world = 999;
    e.traders[1].memory.push(s);
    let before = e.traders[0].memory.len();
    e.gossip(0, 0);
    assert_eq!(e.traders[0].memory.len(), before);
}

#[test]
fn note_docked_long_list_drops_traders_that_left() {
    let mut e = setup();
    three_at(&mut e, 0);
    e.docked.0[0].extend([10, 11, 12, 13, 14]);
    e.traders[1].place = Place::Lost {
        system: 0,
        until: 0,
    };
    e.traders[3].place = e.traders[0].place.clone();
    e.note_docked(3, 0);
    assert_eq!(e.docked.0[0], vec![0, 2, 3]);
}

#[test]
fn note_docked_short_list_just_adds() {
    let mut e = setup();
    three_at(&mut e, 0);
    e.traders[3].place = e.traders[0].place.clone();
    e.note_docked(3, 0);
    e.note_docked(3, 0);
    assert_eq!(e.docked.0[0], vec![0, 1, 2, 3]);
}
