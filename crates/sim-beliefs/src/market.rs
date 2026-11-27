//! Market prices (DESIGN.md §5b): local supply sets the price. A market
//! wants `target` units in stock; its price is the base price scaled by
//! target / stock, held within the floor and ceiling. Trades are priced at
//! the stock halfway through the trade, so one big trade moves the price
//! against the trader (no single trader moves it far). Integers only.
//!
//! A good the market needs (rather than merely wants) may climb to the
//! higher need ceiling.
//!
//! These are the rules every trader uses, NPC or player (§16 item 4).

use sim_data::economy::MarketTuning;

/// How a market wants a good: the base price, the stock it wants, and
/// whether it needs it (higher ceiling) or merely wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Demand {
    pub base: u32,
    pub target: u64,
    pub need: bool,
}

/// The unit price at `stock`. A market that wants none prices at the floor.
#[must_use]
pub fn price(d: Demand, stock: u64, m: &MarketTuning) -> u32 {
    let (base, target) = (u64::from(d.base), d.target);
    let floor = (base * u64::from(m.price_floor_pct) / 100).max(1);
    let top = if d.need {
        m.need_ceiling_pct
    } else {
        m.price_ceiling_pct
    };
    let ceiling = base * u64::from(top) / 100;
    if target == 0 {
        return clamp_u32(floor);
    }
    let raw = base.saturating_mul(target) / stock.max(1);
    clamp_u32(raw.clamp(floor, ceiling.max(floor)))
}

fn clamp_u32(v: u64) -> u32 {
    u32::try_from(v).unwrap_or(u32::MAX)
}

/// What buying `qty` units costs, priced at the stock halfway through.
#[must_use]
pub fn buy_cost(d: Demand, stock: u64, qty: u64, m: &MarketTuning) -> u64 {
    let mid = stock.saturating_sub(qty / 2);
    u64::from(price(d, mid, m)) * qty
}

/// What selling `qty` units earns, priced at the stock halfway through.
#[must_use]
pub fn sell_value(d: Demand, stock: u64, qty: u64, m: &MarketTuning) -> u64 {
    let mid = stock.saturating_add(qty / 2);
    u64::from(price(d, mid, m)) * qty
}

/// -1 falling, 0 steady, 1 rising: `now` against `before` with a `pct` band.
#[must_use]
pub fn trend(now: u32, before: u32, pct: u32) -> i8 {
    let (now, before) = (u64::from(now), u64::from(before));
    let band = before * u64::from(pct) / 100;
    if now > before + band {
        1
    } else if now + band < before {
        -1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> MarketTuning {
        MarketTuning {
            cover_days: 20,
            storage_days: 60,
            price_floor_pct: 25,
            price_ceiling_pct: 400,
            need_ceiling_pct: 1000,
            trend_pct: 3,
            shortage_days: 3,
        }
    }

    fn want(base: u32, target: u64) -> Demand {
        Demand {
            base,
            target,
            need: false,
        }
    }

    #[test]
    fn price_at_target_is_base() {
        assert_eq!(price(want(40, 1000), 1000, &m()), 40);
    }

    #[test]
    fn price_half_stock_doubles() {
        assert_eq!(price(want(40, 1000), 500, &m()), 80);
    }

    #[test]
    fn price_empty_market_hits_ceiling() {
        assert_eq!(price(want(40, 1000), 0, &m()), 160);
    }

    #[test]
    fn price_needed_good_climbs_to_the_need_ceiling() {
        let need = Demand {
            need: true,
            ..want(40, 1000)
        };
        assert_eq!(price(need, 0, &m()), 400);
        assert_eq!(price(need, 1000, &m()), 40);
    }

    #[test]
    fn price_glut_hits_floor() {
        assert_eq!(price(want(40, 1000), 1_000_000, &m()), 10);
    }

    #[test]
    fn price_market_that_wants_none_is_floor() {
        assert_eq!(price(want(40, 0), 0, &m()), 10);
    }

    #[test]
    fn price_cheap_good_floor_is_at_least_one() {
        assert_eq!(price(want(1, 10), 1_000_000, &m()), 1);
    }

    #[test]
    fn price_huge_target_does_not_overflow() {
        assert_eq!(price(want(u32::MAX, u64::MAX), 1, &m()), u32::MAX);
    }

    #[test]
    fn buy_cost_includes_slippage() {
        // Buying 500 of 1000 prices at stock 750: 40 * 1000 / 750 = 53.
        assert_eq!(buy_cost(want(40, 1000), 1000, 500, &m()), 53 * 500);
    }

    #[test]
    fn sell_value_includes_slippage() {
        // Selling 500 into 1000 prices at stock 1250: 40 * 1000 / 1250 = 32.
        assert_eq!(sell_value(want(40, 1000), 1000, 500, &m()), 32 * 500);
    }

    #[test]
    fn trend_bands() {
        assert_eq!(trend(104, 100, 3), 1);
        assert_eq!(trend(103, 100, 3), 0);
        assert_eq!(trend(96, 100, 3), -1);
        assert_eq!(trend(0, 0, 3), 0);
    }
}
