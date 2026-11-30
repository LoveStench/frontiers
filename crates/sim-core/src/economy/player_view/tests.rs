use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::economy::orders::Order;
use crate::galaxy::Galaxy;

fn setup() -> (Galaxy, Economy) {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let e = Economy::new(&galaxy, &c, 1);
    (galaxy, e)
}

fn player(e: &Economy) -> usize {
    e.player.unwrap_or_else(|| panic!("no player"))
}

#[test]
fn player_view_at_start_is_docked_with_credits_and_charts() {
    let (g, e) = setup();
    let v = PlayerView::of(&e, player(&e));
    let t = &e.traders[player(&e)];
    assert!(v.docked.is_some());
    assert_eq!(v.from, v.to);
    assert_eq!(v.credits, t.credits);
    assert_eq!(v.capacity, e.trading.capacity);
    assert_eq!(v.charted.len(), g.systems.len());
    let charted = v.charted.iter().filter(|c| **c).count();
    assert_eq!(charted, t.chart.count() as usize);
    assert!(v.memory.is_empty() && v.hold.is_empty());
}

#[test]
fn player_view_hours_to_its_own_system_is_zero() {
    let (_, e) = setup();
    let v = PlayerView::of(&e, player(&e));
    let here = usize::from(v.docked.unwrap_or(0));
    assert_eq!(v.hours_to[here], 0);
}

/// Sets the player off to a charted neighbour; returns (from, to).
fn depart(e: &mut Economy) -> (u16, u16) {
    let p = player(e);
    let from = PlayerView::of(e, p).docked.unwrap_or(0);
    let to = e.lanes[usize::from(from)]
        .iter()
        .map(|(o, _)| *o)
        .find(|o| e.traders[p].chart.contains(*o))
        .unwrap_or_else(|| panic!("no charted neighbour"));
    assert_eq!(
        e.order(
            p,
            Order::TravelTo {
                system: to,
                world: None,
            },
            0
        ),
        Ok(())
    );
    (from, to)
}

#[test]
fn player_view_under_way_shows_the_lane_and_no_traffic() {
    let (_, mut e) = setup();
    let (from, to) = depart(&mut e);
    let v = PlayerView::of(&e, player(&e));
    assert_eq!((v.docked, v.from, v.to), (None, from, to));
    assert!(v.arrive > v.depart);
    assert!(v.traffic.is_empty());
}

#[test]
fn player_view_remembers_the_markets_left_behind_with_full_trust() {
    let (_, mut e) = setup();
    let (from, _) = depart(&mut e);
    let v = PlayerView::of(&e, player(&e));
    assert!(!v.memory.is_empty());
    for m in &v.memory {
        assert_eq!((m.system, m.age_days, m.trust_pct), (from, 0, 100));
        assert_eq!(m.prices, e.worlds[usize::from(m.world)].price);
    }
}

#[test]
fn player_view_estimate_assumes_markets_kept_using_stock() {
    let (_, mut e) = setup();
    depart(&mut e);
    e.day += 30;
    let v = PlayerView::of(&e, player(&e));
    let m = &v.memory[0];
    assert_eq!(m.age_days, 30);
    assert!(m.trust_pct < 100);
    let buys = (0..m.prices.len()).filter(|g| m.buys & 1 << g != 0);
    for g in buys {
        assert!(m.estimate[g] >= m.prices[g], "good {g}");
    }
}

#[test]
fn player_view_traffic_lists_trades_at_the_docked_system() {
    let (_, mut e) = setup();
    let p = player(&e);
    let sys = PlayerView::of(&e, p).docked.unwrap_or(0);
    let w = (0..e.worlds.len())
        .find(|&w| e.world_system(w) == sys)
        .unwrap_or(0);
    let world = &e.worlds[w];
    let g = (0..world.stock.len()).find(|&g| world.stock[g] > world.target(g));
    let g = u8::try_from(g.unwrap_or_else(|| panic!("nothing spare"))).unwrap_or(0);
    let w = u16::try_from(w).unwrap_or(0);
    assert_eq!(
        e.order(
            p,
            Order::Buy {
                world: w,
                good: g,
                qty: 1
            },
            3
        ),
        Ok(())
    );
    let v = PlayerView::of(&e, p);
    let last = v
        .traffic
        .last()
        .copied()
        .unwrap_or_else(|| panic!("no traffic"));
    assert_eq!((last.hour, last.world, last.good, last.qty), (3, w, g, 1));
}

#[test]
fn player_view_without_raids_has_none() {
    let (_, e) = setup();
    let v = PlayerView::of(&e, player(&e));
    assert_eq!(v.last_raid, None);
    assert!(v.pirates_seen.is_empty());
}

#[test]
fn player_view_shows_last_raid_and_remembered_pirates() {
    let (_, mut e) = setup();
    let p = player(&e);
    e.day = 100;
    e.traders[p].load(0, 40, 400, 0);
    let until = 100 + e.raid_memory_days;
    e.traders[p].raided(50, (3, 2_405), (100, until));
    e.traders[p].avoid.push((4, 100));
    let v = PlayerView::of(&e, p);
    let raid = v.last_raid.unwrap_or_else(|| panic!("no raid"));
    assert_eq!((raid.hour, raid.system, raid.paid), (2_405, 3, 200));
    assert_eq!(raid.taken, vec![(0, 20)]);
    assert_eq!(
        v.pirates_seen,
        vec![(3, 100, until)],
        "expired system 4 left out"
    );
}
