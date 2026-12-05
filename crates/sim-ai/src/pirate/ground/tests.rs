use sim_beliefs::rng::StreamKey;

use super::*;

fn rng() -> RngStream {
    RngStream::derive(
        7,
        StreamKey {
            subsystem: 99,
            index: 1,
        },
    )
}

#[test]
fn pick_lanes_busiest_first() {
    let seen = [(4, 2), (6, 9), (5, 1)];
    assert_eq!(pick_lanes(&[4, 5, 6], &seen, 2, &mut rng()), vec![6, 4]);
}

#[test]
fn pick_lanes_never_more_than_there_are_lanes() {
    let picked = pick_lanes(&[4, 5], &[], 5, &mut rng());
    assert_eq!(picked.len(), 2);
    assert!(picked.contains(&4) && picked.contains(&5));
}

#[test]
fn pick_lanes_no_lanes_or_packs_is_empty() {
    assert!(pick_lanes(&[], &[], 3, &mut rng()).is_empty());
    assert!(pick_lanes(&[1, 2], &[], 0, &mut rng()).is_empty());
}

#[test]
fn pick_lanes_unseen_ties_vary_with_the_stream() {
    let mut r = rng();
    let firsts: Vec<u16> = (0..40)
        .map(|_| pick_lanes(&[1, 2, 3], &[], 1, &mut r)[0])
        .collect();
    for lane in [1, 2, 3] {
        assert!(firsts.contains(&lane), "lane {lane} never picked");
    }
}

#[test]
fn choose_ground_returns_to_the_best_paying_stay() {
    let paid = [(1, 50), (2, 400), (3, 100)];
    let mut r = rng();
    let back = (0..100)
        .filter(|_| choose_ground(0, (&[0, 1, 2, 3], &[]), &paid, 25, &mut r) == 2)
        .count();
    // 75% return, plus a quarter of the explorations landing there.
    assert!((70..95).contains(&back), "{back}");
}

#[test]
fn choose_ground_never_explores_at_zero() {
    let paid = [(3, 10)];
    let mut r = rng();
    for _ in 0..50 {
        assert_eq!(choose_ground(0, (&[0, 3], &[]), &paid, 0, &mut r), 3);
    }
}

#[test]
fn choose_ground_without_paying_stays_explores() {
    let paid = [(3, 0)];
    let mut r = rng();
    let picks: Vec<u16> = (0..50)
        .map(|_| choose_ground(0, (&[0, 1, 3], &[]), &paid, 0, &mut r))
        .collect();
    assert!(picks.contains(&0) && picks.contains(&1));
}

#[test]
fn choose_ground_ignores_stays_out_of_reach() {
    let paid = [(9, 1_000)];
    let mut r = rng();
    for _ in 0..30 {
        assert_ne!(choose_ground(0, (&[0, 1], &[]), &paid, 0, &mut r), 9);
    }
}
