//! Converts the economy view into Godot values for the galaxy god view.
//! Holds no game rules.

use godot::prelude::*;
use sim_core::economy::view::{CargoView, EconomyView, MarketView, TraderView};

/// `{day, stats, markets, traders}`.
/// - stats: `{traded_yesterday, peak_daily, shortage_worlds, worlds, people,
///   traders, traders_idle}`.
/// - market (one per world, galaxy order): `{people, stock, target, needed,
///   prices, trend, short, makes, uses}`; per-good arrays in goods order;
///   `target` is the stock it keeps (it sells only above it; 0: it does not
///   buy); `needed`, `short`, `makes` and `uses` are bitsets by good index.
/// - trader: `{bulk, from, to, progress, dest, cargo}`; `progress` is ‰ along
///   the lane `from` -> `to` (`from == to` while docked); `cargo` is `{}` or
///   `{good, qty, paid, sell_at, seen_price, seen_day}` (`seen_*` -1 if the
///   trader no longer remembers the buyer).
#[must_use]
pub fn economy(e: &EconomyView) -> VarDictionary {
    let markets: VarArray = e.markets.iter().map(|m| market(m).to_variant()).collect();
    let traders: VarArray = e.traders.iter().map(|t| trader(t).to_variant()).collect();
    let s = &e.stats;
    let stats = vdict! {
        "traded_yesterday" => to_i64(s.traded_yesterday),
        "peak_daily" => to_i64(s.peak_daily),
        "shortage_worlds" => i64::from(s.shortage_worlds),
        "worlds" => to_i64(e.markets.len() as u64),
        "people" => to_i64(s.people),
        "traders" => to_i64(e.traders.len() as u64),
        "traders_idle" => i64::from(e.traders_idle),
    };
    vdict! {
        "day" => i64::from(e.day),
        "stats" => &stats.to_variant(),
        "markets" => &markets.to_variant(),
        "traders" => &traders.to_variant(),
    }
}

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// One world's market (the same fields as in `economy`).
pub fn market(m: &MarketView) -> VarDictionary {
    let stock: PackedInt64Array = m.stock.iter().map(|s| to_i64(*s)).collect();
    let prices: PackedInt64Array = m.prices.iter().map(|p| i64::from(*p)).collect();
    let trend: PackedInt64Array = m.trend.iter().map(|t| i64::from(*t)).collect();
    let target: PackedInt64Array = m.target.iter().map(|s| to_i64(*s)).collect();
    vdict! {
        "people" => to_i64(m.people),
        "stock" => &stock.to_variant(),
        "target" => &target.to_variant(),
        "needed" => i64::from(m.needed),
        "prices" => &prices.to_variant(),
        "trend" => &trend.to_variant(),
        "short" => i64::from(m.short),
        "makes" => i64::from(m.makes),
        "uses" => i64::from(m.uses),
    }
}

fn trader(t: &TraderView) -> VarDictionary {
    // The god view shows the first lot; NPC traders carry one at a time.
    let first = t.hold.first().map_or_else(VarDictionary::new, cargo);
    vdict! {
        "bulk" => t.bulk,
        "from" => i64::from(t.from),
        "to" => i64::from(t.to),
        "progress" => i64::from(t.progress),
        "dest" => i64::from(t.dest),
        "cargo" => &first.to_variant(),
    }
}

fn cargo(c: &CargoView) -> VarDictionary {
    let (seen_price, seen_day) = c
        .seen
        .map_or((-1, -1), |(p, d)| (i64::from(p), i64::from(d)));
    vdict! {
        "good" => i64::from(c.good),
        "qty" => i64::from(c.qty),
        "paid" => i64::from(c.paid),
        "sell_at" => i64::from(c.sell_at),
        "seen_price" => seen_price,
        "seen_day" => seen_day,
    }
}
