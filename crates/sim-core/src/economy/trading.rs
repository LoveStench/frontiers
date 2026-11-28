//! What traders do at a market and on the lanes, for every pilot alike
//! (DESIGN.md §5b-4): the planner and the player's commands both go
//! through these functions, so the rules cannot drift apart.

use serde::{Deserialize, Serialize};

use super::chart::charted_path;
use super::market;
use super::trader::{Cargo, Pilot, Place, Plan};
use super::{Economy, local_markets};
use crate::event::EventKind;

/// Trades remembered per system for the market screen's traffic list.
pub const RECENT_TRADES: usize = 8;

/// One trade at a world, kept in its system's recent list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeNote {
    pub hour: u64,
    pub trader: u32,
    pub world: u16,
    pub good: u8,
    pub qty: u32,
    /// True when the trader sold to the world.
    pub sold: bool,
    pub price_before: u32,
    pub price_after: u32,
}

impl Economy {
    /// Hold capacity of trader `i`.
    pub(crate) fn capacity(&self, i: usize) -> u32 {
        if self.traders[i].bulk {
            self.trading.bulk_capacity
        } else {
            self.trading.capacity
        }
    }

    /// Arrives at the end of a route: charts the system; a planner-piloted
    /// trader sells what it can and waits a dock period before planning.
    pub(super) fn dock(&mut self, i: usize, system: u16, hour: u64) {
        self.traders[i].chart.add(system);
        self.arrivals.push((i, system));
        let until = match self.traders[i].pilot {
            Pilot::Planner => {
                self.sell_all(i, system, hour);
                hour + u64::from(self.trading.dock_hours)
            }
            Pilot::Commands => {
                self.events.push(EventKind::Arrived {
                    trader: u32::try_from(i).unwrap_or(u32::MAX),
                    system,
                });
                u64::MAX
            }
        };
        self.traders[i].place = Place::Docked { system, until };
    }

    /// A docked planner whose dock period is over sells any cargo it
    /// bought for a world in this same system (an in-system run).
    pub(super) fn finish_in_system_run(&mut self, i: usize, hour: u64) {
        let t = &self.traders[i];
        let Place::Docked { system, until } = t.place else {
            return;
        };
        let for_here = |c: &Cargo| self.world_system[usize::from(c.sell_at)] == system;
        if t.pilot == Pilot::Planner && hour >= until && t.hold.iter().any(for_here) {
            self.sell_all(i, system, hour);
        }
    }

    fn sell_all(&mut self, i: usize, system: u16, hour: u64) {
        let lots = self.traders[i].hold.clone();
        for c in lots {
            if let Some(w) = self.sale_world(system, c) {
                self.sell(i, w, c.good, c.qty, hour);
            }
        }
    }

    /// Where a planner sells lot `c` at `system`: its destination world if
    /// that is here and buying, otherwise the best-paying world here.
    pub(crate) fn sale_world(&self, system: u16, c: Cargo) -> Option<u16> {
        let g = usize::from(c.good);
        let here = &self.system_worlds[usize::from(system)];
        let buys = |w: &u16| self.worlds[usize::from(*w)].target(g) > 0;
        here.iter()
            .find(|w| **w == c.sell_at && buys(w))
            .or_else(|| {
                here.iter()
                    .filter(|w| buys(w))
                    .max_by_key(|w| self.worlds[usize::from(**w)].price[g])
            })
            .copied()
    }

    /// Sells `qty` of `good` from trader `i`'s hold to world `w`; returns
    /// the credits earned. The caller has checked the world buys it.
    pub(crate) fn sell(&mut self, i: usize, w: u16, good: u8, qty: u32, hour: u64) -> u64 {
        let g = usize::from(good);
        let world = &mut self.worlds[usize::from(w)];
        let before = world.price[g];
        let earned = market::sell_value(
            world.demand(g, &self.bases),
            world.stock[g],
            u64::from(qty),
            &self.market,
        );
        world.stock[g] += u64::from(qty);
        world.reprice(g, &self.bases, &self.market);
        let after = world.price[g];
        self.traders[i].credits += earned;
        self.traders[i].unload(good, qty);
        self.stats.traded_today += u64::from(qty);
        self.note(i, w, (good, qty, true), (before, after), hour);
        earned
    }

    /// Buys `qty` of `good` at world `w` for trader `i`; returns the cost.
    /// The caller has checked stock, hold room and credits.
    pub(crate) fn buy(
        &mut self,
        i: usize,
        (w, good, qty): (u16, u8, u32),
        sell_at: u16,
        hour: u64,
    ) -> u64 {
        let g = usize::from(good);
        let world = &mut self.worlds[usize::from(w)];
        let before = world.price[g];
        let cost = market::buy_cost(
            world.demand(g, &self.bases),
            world.stock[g],
            u64::from(qty),
            &self.market,
        );
        world.stock[g] -= u64::from(qty);
        world.reprice(g, &self.bases, &self.market);
        let after = world.price[g];
        let t = &mut self.traders[i];
        t.credits -= cost;
        t.load(good, qty, cost, sell_at);
        self.note(i, w, (good, qty, false), (before, after), hour);
        cost
    }

    /// What buying `qty` of `good` at world `w` costs now.
    pub(crate) fn buy_cost(&self, w: u16, good: u8, qty: u32) -> u64 {
        let g = usize::from(good);
        let world = &self.worlds[usize::from(w)];
        market::buy_cost(
            world.demand(g, &self.bases),
            world.stock[g],
            u64::from(qty),
            &self.market,
        )
    }

    /// The planner's buy size at today's stock: `qty`, no more than the
    /// world still has spare (other traders may have bought since the plan
    /// was made), cut by tenths until it is affordable.
    pub(crate) fn buyable(&self, i: usize, w: u16, good: u8, qty: u32) -> u32 {
        let world = &self.worlds[usize::from(w)];
        let g = usize::from(good);
        let spare = world.stock[g].saturating_sub(world.target(g));
        let qty = qty.min(u32::try_from(spare).unwrap_or(u32::MAX));
        self.affordable(i, w, good, qty)
    }

    /// The planner's buy size: `qty`, cut by tenths until it is affordable.
    pub(crate) fn affordable(&self, i: usize, w: u16, good: u8, qty: u32) -> u32 {
        let credits = self.traders[i].credits;
        let mut qty = qty;
        while qty > 0 && self.buy_cost(w, good, qty) > credits {
            qty = qty * 9 / 10;
        }
        qty
    }

    fn note(
        &mut self,
        i: usize,
        w: u16,
        (good, qty, sold): (u8, u32, bool),
        (price_before, price_after): (u32, u32),
        hour: u64,
    ) {
        let list = &mut self.recent[usize::from(self.world_system[usize::from(w)])];
        if list.len() == RECENT_TRADES {
            list.remove(0);
        }
        list.push(TradeNote {
            hour,
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            world: w,
            good,
            qty,
            sold,
            price_before,
            price_after,
        });
    }

    /// Acts on trader `i`'s plan: buys, then sets off (or waits).
    pub(super) fn carry_out(&mut self, i: usize, system: u16, plan: Plan, hour: u64) {
        let dest = match plan {
            Plan::Buy {
                world,
                good,
                qty,
                sell_at,
                system: to,
            } => {
                let qty = self.buyable(i, world, good, qty);
                if qty > 0 {
                    self.buy(i, (world, good, qty), sell_at, hour);
                }
                Some(to)
            }
            Plan::Carry {
                sell_at,
                system: to,
            } => {
                for c in &mut self.traders[i].hold {
                    c.sell_at = sell_at;
                }
                Some(to)
            }
            Plan::Fetch { system: to } | Plan::Explore { system: to } => Some(to),
            Plan::Wait => None,
        };
        // A run within this system stays docked for a dock period.
        let path = dest
            .filter(|&d| d != system)
            .and_then(|d| self.route(i, system, d));
        match path {
            Some(path) => self.depart(i, system, &path, hour),
            None => {
                let until = hour + u64::from(self.trading.dock_hours.max(1));
                self.traders[i].place = Place::Docked { system, until };
            }
        }
    }

    /// The route trader `i` would fly from `from` to `to`, by its chart.
    pub(crate) fn route(&self, i: usize, from: u16, to: u16) -> Option<Vec<u16>> {
        let chart = &self.traders[i].chart;
        if chart.is_full() {
            Some(self.routes.path(from, to)).filter(|p| !p.is_empty())
        } else {
            charted_path(chart, &self.lanes, from, to)
        }
    }

    /// Hours along the lane from `a` to `b` (`NO_ROUTE` if none).
    pub(crate) fn lane_hours(&self, a: u16, b: u16) -> u32 {
        self.lanes[usize::from(a)]
            .iter()
            .find(|(o, _)| *o == b)
            .map_or(super::routes::NO_ROUTE, |(_, h)| *h)
    }

    /// Leaves `from` along `path` (non-empty), first writing down the
    /// markets there as it last saw them.
    pub(crate) fn depart(&mut self, i: usize, from: u16, path: &[u16], hour: u64) {
        let here = &self.system_worlds[usize::from(from)];
        let local = local_markets(&self.worlds, &self.short, here);
        let cap = self.traders[i].memory_cap;
        self.traders[i].observe(from, self.day, &local, cap);
        let Some((&to, rest)) = path.split_first() else {
            return;
        };
        self.departures.push((i, from));
        self.traders[i].place = Place::Travelling {
            from,
            to,
            depart: hour,
            arrive: hour + u64::from(self.lane_hours(from, to)),
            rest: rest.to_vec(),
        };
    }
}

impl Economy {
    /// A conqueror strips `pct` % of every good world `w` has in stock;
    /// returns the stripped goods' value at the world's prices.
    pub fn strip(&mut self, w: usize, pct: u32) -> u64 {
        let Some(world) = self.worlds.get_mut(w) else {
            return 0;
        };
        let mut value = 0u64;
        for g in 0..world.stock.len() {
            let units = world.stock[g] * u64::from(pct.min(100)) / 100;
            world.stock[g] -= units;
            value = value.saturating_add(units * u64::from(world.price[g]));
            world.reprice(g, &self.bases, &self.market);
        }
        value
    }

    /// Sells up to `qty` of good `g` from world `w`'s surplus (stock above
    /// what it keeps for itself) to an outside buyer such as a faction's
    /// shipyard or a fleet, spending at most `budget` credits, priced by the
    /// public rule. Returns (units, credits).
    pub fn sell_surplus(&mut self, w: usize, g: usize, qty: u64, budget: u64) -> (u64, u64) {
        let world = &self.worlds[w];
        let mut units = qty.min(world.stock[g].saturating_sub(world.own_target(g)));
        let cost = |u: u64| {
            market::buy_cost(
                world.demand(g, &self.bases),
                world.stock[g],
                u,
                &self.market,
            )
        };
        while units > 0 && cost(units) > budget {
            units = units * budget / cost(units).max(1);
        }
        let paid = cost(units);
        let world = &mut self.worlds[w];
        world.stock[g] -= units;
        world.reprice(g, &self.bases, &self.market);
        self.stats.traded_today += units;
        (units, paid)
    }
}
