//! Unit tests for what factions post.

use sim_beliefs::belief::Heard;

use super::*;

/// Systems 0 - 1 - 2 in a line, 10 hours a lane.
fn line() -> Routes {
    let hours = vec![0, 10, 20, 10, 0, 10, 20, 10, 0];
    let next = vec![0, 1, 1, 0, 1, 2, 1, 1, 2];
    Routes::from_tables(3, hours, next)
}

/// Worlds 0..6: two per system (0, 1 in system 0, and so on).
const SYSTEMS: [u16; 6] = [0, 0, 1, 1, 2, 2];

/// World `world` seen on `day`, held by faction `holder` (700 influence),
/// short of good 0 by `lacks`.
fn seen(world: u16, day: u32, holder: usize, lacks: u32) -> Sighting {
    let mut influence = vec![0; 3];
    influence[holder] = 700;
    Sighting {
        world,
        system: SYSTEMS[usize::from(world)],
        day,
        stock: vec![100 - lacks, 0],
        target: vec![100, 0],
        needed: 1,
        people: 0,
        short: 1,
        met_pct: 100,
        influence,
        forces: vec![0; 3],
        board: [0; 4],
    }
}

fn heard(world: u16, began: bool) -> Heard {
    Heard {
        world,
        good: 0,
        began,
        seen_day: 50,
        learned_day: 55,
    }
}

fn poster<'a>(b: &'a Beliefs, routes: &'a Routes, banned: &'a [u32]) -> Poster<'a> {
    Poster {
        me: 0,
        hub: 0,
        beliefs: b,
        affinity: &[0, -50, 20],
        banned,
        control: 600,
        routes,
        world_system: &SYSTEMS,
        day: 100,
    }
}

fn beliefs(worlds: &[Sighting]) -> Beliefs {
    let mut b = Beliefs::new(6);
    for s in worlds {
        b.worlds[usize::from(s.world)] = Some(s.clone());
    }
    b
}

#[test]
fn big_delivery_nearest_own_short_world_outside_hub() {
    let mut b = beliefs(&[seen(1, 90, 0, 40), seen(2, 90, 0, 30), seen(4, 90, 0, 60)]);
    b.heard = vec![heard(1, true), heard(4, true), heard(2, true)];
    let routes = line();
    let got = big_delivery(&poster(&b, &routes, &[0; 3]), &|_, _| false);
    assert_eq!(got, Some((2, 0, 30)));
}

#[test]
fn big_delivery_shortage_heard_over_is_skipped() {
    let mut b = beliefs(&[seen(2, 90, 0, 30)]);
    b.heard = vec![heard(2, true), heard(2, false)];
    let routes = line();
    assert_eq!(
        big_delivery(&poster(&b, &routes, &[0; 3]), &|_, _| false),
        None
    );
}

#[test]
fn big_delivery_rival_world_or_posted_is_skipped() {
    let mut b = beliefs(&[seen(2, 90, 1, 30), seen(3, 90, 0, 30)]);
    b.heard = vec![heard(2, true), heard(3, true)];
    let routes = line();
    let p = poster(&b, &routes, &[0; 3]);
    assert_eq!(big_delivery(&p, &|w, _| w == 3), None);
}

#[test]
fn scout_target_nearest_stale_or_unknown_world_not_its_own() {
    let b = beliefs(&[seen(2, 95, 1, 0), seen(3, 10, 1, 0), seen(4, 0, 0, 0)]);
    let routes = line();
    assert_eq!(
        scout_target(&poster(&b, &routes, &[0; 3]), 60),
        Some((1, 3))
    );
}

#[test]
fn scout_target_ignores_hub_system_and_fresh_news() {
    let all: Vec<Sighting> = (0..6).map(|w| seen(w, 99, 1, 0)).collect();
    let b = beliefs(&all);
    let routes = line();
    assert_eq!(scout_target(&poster(&b, &routes, &[0; 3]), 60), None);
}

#[test]
fn smuggle_target_nearest_disliked_holder_that_bans() {
    let b = beliefs(&[seen(2, 90, 2, 0), seen(4, 90, 1, 0)]);
    let routes = line();
    let banned = [0, 0b100, 0b10];
    assert_eq!(smuggle_target(&poster(&b, &routes, &banned)), Some((4, 2)));
}

#[test]
fn smuggle_target_none_where_rival_bans_nothing() {
    let b = beliefs(&[seen(4, 90, 1, 0)]);
    let routes = line();
    assert_eq!(smuggle_target(&poster(&b, &routes, &[0; 3])), None);
}
