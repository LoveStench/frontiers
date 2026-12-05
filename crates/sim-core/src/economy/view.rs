//! What the front end sees of the economy: every market and every trader,
//! as plain data for the dev god view. Built at most once per game hour.

use super::Economy;
use super::market::{self, Demand};
use super::player_view::PlayerView;
use super::trader::{Place, Trader};
use super::trading::with_standing;
use crate::economy::Stats;
use sim_data::economy::MarketTuning;

/// One world's market.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketView {
    pub people: u64,
    pub stock: Vec<u64>,
    /// Stock it wants of each good (0: it does not buy that good). It sells
    /// only stock above this.
    pub target: Vec<u64>,
    /// Goods it needs (rather than merely wants), as a bitset.
    pub needed: u32,
    pub prices: Vec<u32>,
    /// -1 falling, 0 steady, 1 rising (against last week).
    pub trend: Vec<i8>,
    /// Goods it is short of, made, and uses (needs or wants), as bitsets.
    pub short: u32,
    pub makes: u32,
    pub uses: u32,
}

/// One trade ship.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraderView {
    pub bulk: bool,
    /// The lane it is on (`from == to` while docked) and how far along, ‰.
    pub from: u16,
    pub to: u16,
    pub progress: u16,
    /// Where its route ends (its current system while docked).
    pub dest: u16,
    pub hold: Vec<CargoView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CargoView {
    pub good: u8,
    pub qty: u32,
    pub paid: u32,
    pub sell_at: u16,
    /// The price it remembers the buyer paying, and the day it saw it
    /// (none if it no longer remembers that market).
    pub seen: Option<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EconomyView {
    pub day: u32,
    pub markets: Vec<MarketView>,
    pub traders: Vec<TraderView>,
    pub stats: Stats,
    pub traders_idle: u32,
    /// Base price of each good and the market rules (public knowledge), so
    /// the front end can ask for quotes without game rules of its own.
    pub bases: Vec<u32>,
    pub market: MarketTuning,
    pub player: Option<PlayerView>,
    /// The price change (%) each world gives the player's crew, from its
    /// standing there (§5c; empty with no player): quotes include it.
    pub player_price_pct: Vec<i32>,
}

/// What a trade would come to at today's stock (§5b-3: priced at the stock
/// halfway through it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub total: u64,
    pub price_after: u32,
}

impl EconomyView {
    /// The economy as it stands at `hour`.
    #[must_use]
    pub fn of(e: &Economy, hour: u64) -> Self {
        let markets = (0..e.worlds.len()).map(|w| market_view(e, w)).collect();
        let traders: Vec<TraderView> = e.traders.iter().map(|t| trader_view(e, t, hour)).collect();
        let traders_idle = traders
            .iter()
            .filter(|t| t.from == t.to && t.hold.is_empty())
            .count();
        Self {
            day: e.day,
            markets,
            traders,
            stats: e.stats.clone(),
            traders_idle: u32::try_from(traders_idle).unwrap_or(u32::MAX),
            bases: e.bases.clone(),
            market: e.market,
            player: e.player.map(|i| PlayerView::of(e, i)),
            player_price_pct: e.player.map_or_else(Vec::new, |i| price_pcts(e, i)),
        }
    }

    /// The quote for buying (or selling) `qty` of good `g` at world `w`;
    /// `None` for an unknown world or good. It does not check whether the
    /// trade is allowed; the order does that.
    #[must_use]
    pub fn quote(&self, w: usize, g: usize, qty: u32, sell: bool) -> Option<Quote> {
        let m = self.markets.get(w)?;
        let (stock, target) = (*m.stock.get(g)?, *m.target.get(g)?);
        let demand = Demand {
            base: *self.bases.get(g)?,
            target,
            need: m.needed & 1 << g != 0,
        };
        let qty64 = u64::from(qty);
        let pct = self.player_price_pct.get(w).copied().unwrap_or(0);
        let (total, after) = if sell {
            let after = stock.saturating_add(qty64);
            let posted = market::sell_value(demand, stock, qty64, &self.market);
            (with_standing(posted, -pct), after)
        } else {
            let after = stock.saturating_sub(qty64);
            let posted = market::buy_cost(demand, stock, qty64, &self.market);
            (with_standing(posted, pct), after)
        };
        Some(Quote {
            total,
            price_after: market::price(demand, after, &self.market),
        })
    }
}

/// The price change (%) each world gives trader `i`'s crew.
fn price_pcts(e: &Economy, i: usize) -> Vec<i32> {
    let crew = e.traders[i].crew;
    (0..e.worlds.len())
        .map(|w| {
            e.reputation
                .price_pct(crew, u16::try_from(w).unwrap_or(u16::MAX))
        })
        .collect()
}

fn bits(n: usize, set: impl Fn(usize) -> bool) -> u32 {
    (0..n).filter(|&g| set(g)).fold(0, |b, g| b | 1 << g)
}

fn market_view(e: &Economy, w: usize) -> MarketView {
    let world = &e.worlds[w];
    let r = e.rates_of(w);
    let n = world.stock.len();
    let trend = (0..n)
        .map(|g| {
            let before = world.last_week.get(g).copied().unwrap_or(world.price[g]);
            market::trend(world.price[g], before, e.market.trend_pct)
        })
        .collect();
    MarketView {
        people: world.people,
        stock: world.stock.clone(),
        target: world.target.clone(),
        needed: world.needed,
        prices: world.price.clone(),
        trend,
        short: e.shortages(w),
        makes: bits(n, |g| r.makes[g] > 0),
        uses: bits(n, |g| r.needs[g] + r.wants[g] > 0),
    }
}

fn trader_view(e: &Economy, t: &Trader, hour: u64) -> TraderView {
    let (from, to, progress, dest) = match &t.place {
        Place::Docked { system, .. } | Place::Lost { system, .. } => (*system, *system, 0, *system),
        Place::Travelling {
            from,
            to,
            depart,
            arrive,
            rest,
            ..
        } => {
            let span = arrive.saturating_sub(*depart).max(1);
            let done = hour.saturating_sub(*depart).min(span);
            let progress = u16::try_from(done * 1000 / span).unwrap_or(1000);
            (*from, *to, progress, rest.last().copied().unwrap_or(*to))
        }
    };
    let hold = t.hold.iter().map(|c| CargoView {
        good: c.good,
        qty: c.qty,
        paid: c.paid,
        sell_at: c.sell_at,
        seen: seen_price(e, t, c.sell_at, usize::from(c.good)),
    });
    TraderView {
        bulk: t.bulk,
        from,
        to,
        progress,
        dest,
        hold: hold.collect(),
    }
}

/// The price the trader saw world `w` pay for good `g`, and when.
fn seen_price(e: &Economy, t: &Trader, w: u16, g: usize) -> Option<(u32, u32)> {
    let s = t.memory.iter().find(|s| s.world == w)?;
    let demand = Demand {
        base: e.bases[g],
        target: u64::from(s.target[g]),
        need: s.needed & 1 << g != 0,
    };
    let price = market::price(demand, u64::from(s.stock[g]), &e.market);
    Some((price, s.day))
}

#[cfg(test)]
mod tests;
