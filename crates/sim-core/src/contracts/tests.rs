use sim_data::Content;

use super::*;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn board() -> Contracts {
    Contracts::of_content(&content(), 1)
}

fn scout(at: u16) -> Offer {
    Offer {
        id: 99,
        task: Task::Scout {
            system: 3,
            world: 7,
        },
        at,
        at_system: 0,
        reward: 100,
        bond: 0,
        posted: 0,
        deadline: 10,
    }
}

fn delivery(to: u16, good: u8) -> Offer {
    Offer {
        task: Task::Deliver {
            good,
            qty: 5,
            to,
            to_system: 0,
        },
        ..scout(to)
    }
}

#[test]
fn post_gives_rising_ids_and_counts_kind() {
    let mut b = board();
    assert_eq!(b.post(scout(1), Payer::World(1), false), 0);
    assert_eq!(b.post(delivery(1, 0), Payer::World(1), false), 1);
    assert_eq!(b.stats.posted, [1, 1, 0, 0]);
}

#[test]
fn get_and_remove_find_by_id() {
    let mut b = board();
    for _ in 0..3 {
        b.post(scout(1), Payer::World(1), false);
    }
    assert!(b.remove(1).is_some());
    assert_eq!(b.get(2).map(|c| c.offer.id), Some(2));
    assert!(b.get(1).is_none());
    assert!(b.remove(1).is_none());
}

#[test]
fn open_at_skips_taken_and_other_planets() {
    let mut b = board();
    let a = b.post(scout(1), Payer::World(1), false);
    let taken = b.post(scout(1), Payer::World(1), false);
    b.post(scout(2), Payer::World(2), false);
    if let Some(c) = b.get_mut(taken) {
        c.taker = Some(Taker { trader: 0, crew: 0 });
    }
    let open: Vec<u32> = b.open_at(&[1]).map(|c| c.offer.id).collect();
    assert_eq!(open, vec![a]);
}

#[test]
fn count_at_keeps_big_and_local_apart() {
    let mut b = board();
    b.post(scout(1), Payer::Faction(0), true);
    b.post(delivery(1, 0), Payer::World(1), false);
    assert_eq!(b.count_at(1, true, None), 1);
    assert_eq!(b.count_at(1, false, None), 1);
    assert_eq!(b.count_at(1, false, Some(1)), 0);
    assert_eq!(b.count_by(0, 1), 1);
}

#[test]
fn delivery_open_matches_world_and_good() {
    let mut b = board();
    b.post(delivery(4, 2), Payer::World(4), false);
    assert!(b.delivery_open(4, 2));
    assert!(!b.delivery_open(4, 3));
    assert!(!b.delivery_open(5, 2));
}

#[test]
fn banned_goods_follow_faction_content() {
    let c = content();
    let arms = c.economy.goods.keys().position(|g| g == "arms");
    let b = Contracts::new(&c, &["federation".to_owned(), "nobody".to_owned()], 1);
    assert_eq!(arms.map(|g| b.banned[0] >> g & 1), Some(1));
    assert_eq!(b.banned[1], 0);
}

#[test]
fn chance_extremes_never_and_always() {
    let mut b = board();
    assert!((0..50).all(|_| !b.chance(0)));
    assert!((0..50).all(|_| b.chance(100)));
}

#[test]
fn board_counts_untaken_contracts_at_the_world_by_kind() {
    let mut b = board();
    b.post(scout(1), Payer::World(1), false);
    b.post(delivery(1, 0), Payer::World(1), false);
    let taken = b.post(delivery(1, 1), Payer::World(1), false);
    b.post(scout(2), Payer::World(2), false);
    if let Some(c) = b.get_mut(taken) {
        c.taker = Some(Taker { trader: 0, crew: 0 });
    }
    assert_eq!(b.board(1), [1, 1, 0, 0]);
    assert_eq!(b.board(5), [0; KINDS]);
}
