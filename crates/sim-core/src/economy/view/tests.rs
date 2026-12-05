use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::economy::orders::Order;
use crate::galaxy::Galaxy;

fn setup() -> Economy {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(1), &c);
    Economy::new(&galaxy, &c, 1)
}

/// The player, and a world in their system with spare of some good.
fn spare(e: &Economy) -> (usize, u16, u8) {
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    let view = EconomyView::of(e, 0);
    let sys = view.player.as_ref().and_then(|v| v.docked).unwrap_or(0);
    for (w, m) in view.markets.iter().enumerate() {
        if e.world_system(w) != sys {
            continue;
        }
        if let Some(g) = (0..m.stock.len()).find(|&g| m.stock[g] > m.target[g] + 20) {
            return (
                p,
                u16::try_from(w).unwrap_or(0),
                u8::try_from(g).unwrap_or(0),
            );
        }
    }
    panic!("nothing spare");
}

/// The player, and a world in their system with a good it buys.
fn bought_here(e: &Economy) -> (usize, u16, u8) {
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    let sys = EconomyView::of(e, 0)
        .player
        .and_then(|v| v.docked)
        .unwrap_or(0);
    for w in (0..e.worlds.len()).filter(|&w| e.world_system(w) == sys) {
        let world = &e.worlds[w];
        if let Some(g) = (0..world.stock.len()).find(|&g| world.target(g) > 0) {
            return (
                p,
                u16::try_from(w).unwrap_or(0),
                u8::try_from(g).unwrap_or(0),
            );
        }
    }
    panic!("nothing bought here");
}

#[test]
fn quote_buy_matches_what_the_trade_costs() {
    let mut e = setup();
    let (p, w, g) = spare(&e);
    let q = EconomyView::of(&e, 0).quote(usize::from(w), usize::from(g), 20, false);
    let credits = e.traders[p].credits;
    assert_eq!(
        e.order(
            p,
            Order::Buy {
                world: w,
                good: g,
                qty: 20
            },
            0
        ),
        Ok(())
    );
    let q = q.unwrap_or_else(|| panic!("no quote"));
    assert_eq!(q.total, credits - e.traders[p].credits);
    assert_eq!(
        q.price_after,
        e.worlds[usize::from(w)].price[usize::from(g)]
    );
}

#[test]
fn quote_sell_matches_what_the_trade_earns() {
    let mut e = setup();
    let (p, w, g) = bought_here(&e);
    e.traders[p].load(g, 20, 0, crate::economy::orders::NO_WORLD);
    let q = EconomyView::of(&e, 0).quote(usize::from(w), usize::from(g), 20, true);
    let credits = e.traders[p].credits;
    assert_eq!(
        e.order(
            p,
            Order::Sell {
                world: w,
                good: g,
                qty: 20
            },
            0
        ),
        Ok(())
    );
    let q = q.unwrap_or_else(|| panic!("no quote"));
    assert_eq!(q.total, e.traders[p].credits - credits);
    assert_eq!(
        q.price_after,
        e.worlds[usize::from(w)].price[usize::from(g)]
    );
}

#[test]
fn quote_bigger_buy_raises_the_price_after() {
    let e = setup();
    let (_, w, g) = spare(&e);
    let view = EconomyView::of(&e, 0);
    let small = view.quote(usize::from(w), usize::from(g), 1, false);
    let big = view.quote(usize::from(w), usize::from(g), 20, false);
    let (small, big) = (
        small.unwrap_or_else(|| panic!()),
        big.unwrap_or_else(|| panic!()),
    );
    assert!(big.price_after >= small.price_after);
}

#[test]
fn quote_unknown_world_or_good_is_none() {
    let e = setup();
    let view = EconomyView::of(&e, 0);
    assert_eq!(view.quote(usize::MAX, 0, 1, false), None);
    assert_eq!(view.quote(0, 200, 1, false), None);
}

/// Sets the player's standing at world `w` to `v`.
fn stand(e: &mut Economy, p: usize, w: u16, v: i32) {
    let crew = e.traders[p].crew;
    e.reputation.worlds[usize::from(w)].set(crew, v);
}

#[test]
fn quote_buy_unwelcome_matches_what_the_trade_costs() {
    let mut e = setup();
    let (p, w, g) = spare(&e);
    stand(&mut e, p, w, -150);
    let neutral = EconomyView::of(&setup(), 0)
        .quote(usize::from(w), usize::from(g), 20, false)
        .map(|q| q.total);
    let q = EconomyView::of(&e, 0).quote(usize::from(w), usize::from(g), 20, false);
    let credits = e.traders[p].credits;
    let order = Order::Buy {
        world: w,
        good: g,
        qty: 20,
    };
    assert_eq!(e.order(p, order, 0), Ok(()));
    let q = q.unwrap_or_else(|| panic!("no quote"));
    assert_eq!(q.total, credits - e.traders[p].credits);
    assert!(Some(q.total) > neutral);
}

#[test]
fn quote_sell_kin_matches_what_the_trade_earns() {
    let mut e = setup();
    let (p, w, g) = bought_here(&e);
    stand(&mut e, p, w, 900);
    e.traders[p].load(g, 20, 0, crate::economy::orders::NO_WORLD);
    let q = EconomyView::of(&e, 0).quote(usize::from(w), usize::from(g), 20, true);
    let credits = e.traders[p].credits;
    let order = Order::Sell {
        world: w,
        good: g,
        qty: 20,
    };
    assert_eq!(e.order(p, order, 0), Ok(()));
    let q = q.unwrap_or_else(|| panic!("no quote"));
    assert_eq!(q.total, e.traders[p].credits - credits);
}

#[test]
fn view_without_standing_quotes_posted_prices() {
    let e = setup();
    let view = EconomyView::of(&e, 0);
    assert!(view.player_price_pct.iter().all(|&p| p == 0));
    assert_eq!(view.player_price_pct.len(), e.worlds.len());
}
