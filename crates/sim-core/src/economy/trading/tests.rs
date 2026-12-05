use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::economy::orders::{Order, OrderError};
use crate::galaxy::Galaxy;

fn setup() -> Economy {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(2), &c);
    Economy::new(&galaxy, &c, 2)
}

/// Faction `id`'s index as the economy numbers them (content id order).
fn faction(id: &str) -> usize {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    c.factions
        .keys()
        .position(|k| k == id)
        .unwrap_or_else(|| panic!("no faction {id}"))
}

/// A good world 0 buys.
fn bought(e: &Economy) -> u8 {
    let g = (0..e.bases.len()).find(|&g| e.worlds[0].target(g) > 0);
    u8::try_from(g.unwrap_or_else(|| panic!("world 0 buys nothing"))).unwrap_or(0)
}

/// Trader 0 (a planner) docked at world 0, with `qty` of a good world 0
/// buys aboard: (trader, world, good).
fn loaded(e: &mut Economy, qty: u32) -> (usize, u16, u8) {
    let system = e.world_system[0];
    let g = bought(e);
    e.traders[0].place = Place::Docked {
        system,
        world: 0,
        until: 0,
    };
    e.traders[0].load(g, qty, u64::from(qty) * 10, 0);
    (0, 0, g)
}

#[test]
fn with_standing_moves_credits_by_the_pct() {
    assert_eq!(with_standing(1000, 0), 1000);
    assert_eq!(with_standing(1000, 10), 1100);
    assert_eq!(with_standing(1000, -6), 940);
}

#[test]
fn with_standing_never_goes_below_zero() {
    assert_eq!(with_standing(1000, -150), 0);
}

#[test]
fn sell_is_a_trade_deed_the_world_sees_at_once() {
    let mut e = setup();
    let (i, w, g) = loaded(&mut e, 10);
    let crew = e.traders[i].crew;
    e.sell(i, w, g, 10, 0);
    // An independent world weighs trade above 0 (reputation.toml).
    assert!(e.reputation.worlds[usize::from(w)].get(crew) > 0);
}

#[test]
fn sell_to_a_world_short_of_a_need_is_aid() {
    let mut plain = setup();
    let (i, w, g) = loaded(&mut plain, 10);
    plain.sell(i, w, g, 10, 0);
    let mut aided = setup();
    loaded(&mut aided, 10);
    aided.short[0] |= 1 << g;
    aided.worlds[0].needed |= 1 << g;
    aided.sell(i, w, g, 10, 0);
    let crew = aided.traders[i].crew;
    let k = usize::from(w);
    assert!(aided.reputation.worlds[k].get(crew) > plain.reputation.worlds[k].get(crew));
}

#[test]
fn buy_cost_is_dearer_when_unwelcome() {
    let mut e = setup();
    let (i, w, g) = loaded(&mut e, 0);
    let posted = e.buy_cost(i, w, g, 10);
    let crew = e.traders[i].crew;
    e.reputation.worlds[usize::from(w)].set(crew, -150);
    let pct = e.reputation.price_pct(crew, w);
    assert!(pct > 0);
    assert_eq!(e.buy_cost(i, w, g, 10), with_standing(posted, pct));
}

#[test]
fn sell_earns_more_when_welcome() {
    let mut plain = setup();
    let (i, w, g) = loaded(&mut plain, 10);
    let neutral = plain.sell(i, w, g, 10, 0);
    let mut kin = setup();
    loaded(&mut kin, 10);
    let crew = kin.traders[i].crew;
    kin.reputation.worlds[usize::from(w)].set(crew, 900);
    assert!(neutral > 0);
    assert!(kin.sell(i, w, g, 10, 0) > neutral);
}

#[test]
fn dock_at_a_refusing_world_sells_nothing_and_remembers() {
    let mut e = setup();
    let (i, w, _) = loaded(&mut e, 10);
    let crew = e.traders[i].crew;
    e.reputation.worlds[usize::from(w)].set(crew, -900);
    let system = e.world_system[usize::from(w)];
    e.dock(i, system, w, 0);
    assert_eq!(e.traders[i].held(), 10);
    assert!(e.traders[i].refused_at(w, e.day));
}

#[test]
fn dock_tells_deeds_done_in_space_for_factions_to_hear() {
    let mut e = setup();
    let (i, w, _) = loaded(&mut e, 0);
    let tribute = e.reputation.known.pay_tribute;
    e.tell(i, tribute);
    let system = e.world_system[usize::from(w)];
    e.dock(i, system, w, 0);
    assert!(e.traders[i].told.is_empty());
    let fed = faction("federation");
    e.reputation.hear(fed, w, e.day + 1);
    // The Federation frowns on paying pirates (factions.toml).
    assert!(e.reputation.factions[fed].get(e.traders[i].crew) < 0);
}

#[test]
fn tell_moves_the_crews_alignment() {
    let mut e = setup();
    let defy = e.reputation.known.defy;
    e.tell(0, defy);
    assert!(e.traders[0].alignment[0] > 0);
}

#[test]
fn order_buy_at_a_refusing_world_is_refused() {
    let mut e = setup();
    let p = e.player.unwrap_or_else(|| panic!("no player"));
    let Place::Docked { world, .. } = e.traders[p].place else {
        panic!("player not docked");
    };
    let crew = e.traders[p].crew;
    e.reputation.worlds[usize::from(world)].set(crew, -800);
    let order = Order::Buy {
        world,
        good: 0,
        qty: 1,
    };
    assert_eq!(e.order(p, order, 0), Err(OrderError::Refused));
}
