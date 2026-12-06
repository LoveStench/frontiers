//! Unit tests for the planner's offer filtering (the faster planner's
//! helpers). Whole plans are tested in `sim-core`'s economy tests.

use super::*;

const BASES: [u32; 2] = [10, 20];

fn market() -> MarketTuning {
    MarketTuning {
        cover_days: 10,
        storage_days: 20,
        price_floor_pct: 50,
        price_ceiling_pct: 300,
        need_ceiling_pct: 500,
        trend_pct: 0,
        shortage_days: 5,
    }
}

fn tuning() -> TraderTuning {
    TraderTuning {
        per_ten_systems: 1,
        capacity: 100,
        bulk_pct: 0,
        bulk_capacity: 200,
        start_credits: 0,
        dock_hours: 2,
        flight_hours: 3,
        memory: 16,
        stale_pct_per_day: 0,
        min_margin_pct: 10,
        explore_pct: 0,
    }
}

/// Systems 0 - 1 - 2 in a line, 10 hours a lane.
fn line() -> Routes {
    let hours = vec![0, 10, 20, 10, 0, 10, 20, 10, 0];
    let next = vec![0, 1, 1, 0, 1, 2, 1, 1, 2];
    Routes::from_tables(3, hours, next)
}

/// World `world` in `system`, seen on `day`, holding `stock` of good 0
/// and wanting `target` of it (good 1: none).
fn seen(world: u16, system: u16, day: u32, (stock, target): (u32, u32)) -> Sighting {
    Sighting {
        world,
        system,
        day,
        stock: vec![stock, 0],
        target: vec![target, 0],
        needed: 0,
        people: 0,
        short: 0,
        met_pct: 100,
        influence: Vec::new(),
        forces: Vec::new(),
        board: [0; 4],
    }
}

/// The per-good columns of a planet here.
struct Stall {
    prices: [u32; 2],
    target: [u64; 2],
    stock: [u64; 2],
}

impl Stall {
    fn view(&self, world: u16) -> LocalMarket<'_> {
        LocalMarket {
            world,
            prices: &self.prices,
            target: &self.target,
            stock: &self.stock,
            use_per_day: &[0, 0],
            needed: 0,
            people: 0,
            short: 0,
            met_pct: 100,
            influence: &[],
            forces: &[],
            board: [0; 4],
        }
    }
}

/// Selling good 0 at 10 (50 spare), good 1 not at all.
fn seller() -> Stall {
    Stall {
        prices: [10, 20],
        target: [0, 0],
        stock: [50, 0],
    }
}

/// Planning in system 0 on day 10.
fn outlook<'a>(
    local: &'a [LocalMarket<'a>],
    routes: &'a Routes,
    (t, m): (&'a TraderTuning, &'a MarketTuning),
) -> Outlook<'a> {
    Outlook {
        here: 0,
        at: 0,
        day: 10,
        local,
        neighbours: &[1],
        routes,
        tuning: t,
        bulk_goods: 0b1,
        bases: &BASES,
        market: m,
    }
}

fn me(memory: &[Sighting]) -> Me<'_> {
    Me {
        bulk: false,
        credits: 1_000,
        cargo: None,
        memory,
        avoid: &[],
        refused: &[],
    }
}

#[test]
fn goods_in_lists_set_goods_lowest_first() {
    let goods: Vec<usize> = goods_in(0b1010_0001).collect();
    assert_eq!(goods, vec![0, 5, 7]);
}

#[test]
fn goods_in_empty_set_is_empty() {
    assert_eq!(goods_in(0).count(), 0);
}

#[test]
fn goods_in_full_set_lists_every_good() {
    let goods: Vec<usize> = goods_in(u32::MAX).collect();
    assert_eq!(goods, (0..32).collect::<Vec<_>>());
}

#[test]
fn dearest_here_ignores_planets_with_no_room() {
    let roomy = Stall {
        prices: [12, 20],
        target: [100, 0],
        stock: [50, 0],
    };
    let full = Stall {
        prices: [40, 20],
        target: [100, 0],
        stock: [100, 0],
    };
    let local = [roomy.view(0), full.view(1)];
    let (routes, t, m) = (line(), tuning(), market());
    let dearest = dearest_here(&outlook(&local, &routes, (&t, &m)), 0b11);
    assert_eq!(dearest[0], 12);
    assert_eq!(dearest[1], 0);
}

#[test]
fn dearest_here_skips_goods_outside_the_set() {
    let roomy = Stall {
        prices: [12, 20],
        target: [100, 0],
        stock: [50, 0],
    };
    let local = [roomy.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    assert_eq!(
        dearest_here(&outlook(&local, &routes, (&t, &m)), 0b10)[0],
        0
    );
}

#[test]
fn reach_of_counts_the_trip_with_docking() {
    let s = seen(5, 1, 10, (50, 100));
    let (routes, t, m) = (line(), tuning(), market());
    let r = Reach::of(&s, 10, &outlook(&[], &routes, (&t, &m)));
    assert_eq!((r.trip, r.days, r.trust), (12, 0, 100));
}

#[test]
fn reach_left_assumes_the_market_kept_using_the_good() {
    // Seen 20 days ago wanting 100 over 10 cover days: 10 used a day.
    let s = seen(5, 1, 0, (300, 100));
    let (routes, t, m) = (line(), tuning(), market());
    let o = Outlook {
        day: 20,
        ..outlook(&[], &routes, (&t, &m))
    };
    assert_eq!(Reach::of(&s, 10, &o).left(0, &o), 100);
}

#[test]
fn reach_offer_gives_price_room_and_trip() {
    let s = seen(5, 1, 10, (50, 100));
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let offer = Reach::of(&s, 10, &o).offer(0, 1_100, &o);
    let got = offer.map(|v| (v.world, v.system, v.trip, v.expect, v.room));
    // 10 x 100 / 50 = 20 a unit, x 100% trust.
    assert_eq!(got, Some((5, 1, 12, 2_000, 50)));
}

#[test]
fn reach_offer_none_where_the_good_is_not_wanted() {
    let s = seen(5, 1, 10, (50, 0));
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    assert!(Reach::of(&s, 10, &o).offer(0, 0, &o).is_none());
}

#[test]
fn reach_offer_none_where_there_is_no_room() {
    let s = seen(5, 1, 10, (100, 100));
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    assert!(Reach::of(&s, 10, &o).offer(0, 0, &o).is_none());
}

#[test]
fn reach_offer_none_at_or_below_the_least() {
    let s = seen(5, 1, 10, (50, 100));
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    assert!(Reach::of(&s, 10, &o).offer(0, 2_000, &o).is_none());
}

#[test]
fn reach_certainly_under_when_glutted_down_to_the_floor() {
    // 10 x 100 / 99 = 10 a unit, at or under 11 once x 100% trust.
    let s = seen(5, 1, 10, (99, 100));
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    assert!(Reach::of(&s, 10, &o).certainly_under(1_100, (0, 99), &o));
}

#[test]
fn reach_certainly_under_never_drops_an_offer_over_the_least() {
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    for target in [1, 7, 100, 1_000] {
        let s = seen(5, 1, 10, (0, target));
        let r = Reach::of(&s, 10, &o);
        for left in 0..400 {
            for least in [0, 499, 500, 1_100, 2_000, 9_999] {
                if r.certainly_under(least, (0, left), &o) {
                    let expect = r.expect((0, left), &o);
                    assert!(expect <= least, "{target} {left} {least}: {expect}");
                }
            }
        }
    }
}

#[test]
fn reachable_skips_this_system_and_avoided_ones() {
    let memory = [
        seen(1, 0, 10, (0, 100)),
        seen(5, 1, 10, (0, 100)),
        seen(9, 2, 10, (0, 100)),
    ];
    let avoid = [(2, 30)];
    let trader = Me {
        avoid: &avoid,
        ..me(&memory)
    };
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let worlds: Vec<u16> = trader.reachable(&o).map(|r| r.sighting.world).collect();
    assert_eq!(worlds, vec![5]);
}

#[test]
fn offers_keep_only_what_beats_the_cheapest_lot_here() {
    // System 1 pays 20 a unit, system 2 pays 10 (no better than buying).
    let memory = [seen(5, 1, 10, (50, 100)), seen(9, 2, 10, (99, 100))];
    let stall = seller();
    let local = [stall.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let offers = me(&memory).offers(&o, 0b1);
    let kept: Vec<u16> = offers.all.iter().map(|v| v.world).collect();
    assert_eq!(kept, vec![5]);
    let lots: Vec<_> = offers
        .lots
        .iter()
        .map(|l| (l.good, l.top, l.from, l.to))
        .collect();
    assert_eq!(lots, vec![(0, 2_000, 0, 1)]);
}

#[test]
fn offers_nearest_is_the_shortest_trip_to_any_memory() {
    // The near market pays nothing worth carrying to, but is still nearest.
    let memory = [seen(5, 1, 10, (99, 100)), seen(9, 2, 10, (50, 100))];
    let stall = seller();
    let local = [stall.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    let offers = me(&memory).offers(&outlook(&local, &routes, (&t, &m)), 0b1);
    assert_eq!(offers.nearest, 12);
    assert_eq!(offers.all.len(), 1);
}

#[test]
fn offers_no_lot_for_a_good_nothing_here_sells() {
    let memory = [seen(5, 1, 10, (50, 100))];
    let stall = seller();
    let local = [stall.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    let offers = me(&memory).offers(&outlook(&local, &routes, (&t, &m)), 0b10);
    assert!(offers.lots.is_empty() && offers.all.is_empty());
}

#[test]
fn offers_none_without_memory() {
    let stall = seller();
    let local = [stall.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    let offers = me(&[]).offers(&outlook(&local, &routes, (&t, &m)), 0b1);
    assert!(offers.lots.is_empty());
    assert_eq!(offers.nearest, 0);
}

#[test]
fn reachable_skips_worlds_that_turned_it_away() {
    let memory = vec![seen(5, 1, 10, (0, 100)), seen(9, 2, 10, (0, 100))];
    let refused = [(9, 30)];
    let trader = Me {
        refused: &refused,
        ..me(&memory)
    };
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let worlds: Vec<u16> = trader.reachable(&o).map(|r| r.sighting.world).collect();
    assert_eq!(worlds, vec![5]);
}

#[test]
fn reachable_tries_a_world_again_once_the_refusal_is_over() {
    let memory = vec![seen(9, 2, 10, (0, 100))];
    let refused = [(9, 0)];
    let trader = Me {
        refused: &refused,
        ..me(&memory)
    };
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    assert_eq!(trader.reachable(&o).count(), 1);
}
