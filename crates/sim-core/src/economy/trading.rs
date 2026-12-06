//! What traders do at a market and on the lanes, for every pilot alike
//! (DESIGN.md §5b-4): the planner and the player's commands both go
//! through these functions, so the rules cannot drift apart.

use serde::{Deserialize, Serialize};

use super::chart::charted_path;
use super::market;
use super::orders::NO_WORLD;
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

    /// The planet a ship arrives at when none was chosen: the system's hub
    /// world (the most populous, if several), else its most populous world.
    pub(crate) fn port(&self, system: u16) -> u16 {
        let here = self.system_worlds.get(usize::from(system));
        let rank = |w: &u16| {
            let world = &self.worlds[usize::from(*w)];
            let hub = Some(world.kind) == self.hub_kind;
            (hub, world.people, std::cmp::Reverse(*w))
        };
        here.and_then(|worlds| worlds.iter().copied().max_by_key(rank))
            .unwrap_or(NO_WORLD)
    }

    /// Arrives at the end of a route, at planet `land` (the port if it is
    /// not one of this system's): charts the system and tells of its deeds
    /// in space; a planner-piloted trader sells what it can (unless the
    /// planet turns it away) and waits a dock period before planning.
    pub(super) fn dock(&mut self, i: usize, system: u16, land: u16, hour: u64) {
        let world = if self.world_system.get(usize::from(land)) == Some(&system) {
            land
        } else {
            self.port(system)
        };
        self.traders[i].chart.add(system);
        self.tell_deeds(i, world);
        self.turn_away(i, world);
        // A hop between planets of one system brings no news to it.
        if !matches!(self.traders[i].place, Place::Travelling { from, to, .. } if from == to) {
            self.arrivals.push((i, system));
        }
        self.progress_job(i, (system, world), hour);
        let until = match self.traders[i].pilot {
            Pilot::Planner => {
                self.sell_all(i, world, hour);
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
        self.traders[i].place = Place::Docked {
            system,
            world,
            until,
        };
        self.note_docked(i, world);
        self.gossip(i, world);
    }

    pub(super) fn sell_all(&mut self, i: usize, world: u16, hour: u64) {
        if self.blockaded(i, world) || self.refuses(i, world) {
            return;
        }
        let lots = self.traders[i].hold.clone();
        for c in lots {
            if self.sells_at(world, c) && !self.keeps(i, world, c.good) {
                self.sell(i, world, c.good, c.qty, hour);
            }
        }
    }

    /// Whether a planner at planet `world` sells lot `c` there: the planet
    /// buys it, and the lot is not bound for another planet of this system.
    pub(crate) fn sells_at(&self, world: u16, c: Cargo) -> bool {
        let w = usize::from(world);
        let bound = self.world_system.get(usize::from(c.sell_at));
        let onward = c.sell_at != world && bound == Some(&self.world_system[w]);
        !onward && self.worlds[w].target(usize::from(c.good)) > 0
    }

    /// Sells `qty` of `good` from trader `i`'s hold to world `w`; returns
    /// the credits earned. The caller has checked the world buys it.
    pub(crate) fn sell(&mut self, i: usize, w: u16, good: u8, qty: u32, hour: u64) -> u64 {
        let g = usize::from(good);
        let paid = self.traders[i].paid_for(good);
        let pct = self.standing_pct(i, w);
        let aid = self.relieves(w, g);
        let world = &mut self.worlds[usize::from(w)];
        let before = world.price[g];
        let posted = market::sell_value(
            world.demand(g, &self.bases),
            world.stock[g],
            u64::from(qty),
            &self.market,
        );
        let earned = with_standing(posted, -pct);
        if self.reputation.owner(w) == crate::factions::INDEPENDENT {
            let share = earned * u64::from(self.contracts.tuning.board.purse_pct) / 100;
            world.purse += share;
        }
        world.stock[g] += u64::from(qty);
        world.reprice(g, &self.bases, &self.market);
        let after = world.price[g];
        self.traders[i].credits += earned;
        self.traders[i].unload(good, qty);
        self.stats.traded_today += u64::from(qty);
        self.note(i, w, (good, qty, true), (before, after), hour);
        self.settle_hire(i, (w, good), (qty, paid, earned));
        self.record(i, w, self.reputation.known.trade);
        if aid {
            self.record(i, w, self.reputation.known.aid);
        }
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
        let cost = self.buy_cost(i, w, good, qty);
        let world = &mut self.worlds[usize::from(w)];
        let before = world.price[g];
        world.stock[g] -= u64::from(qty);
        world.reprice(g, &self.bases, &self.market);
        let after = world.price[g];
        let t = &mut self.traders[i];
        t.credits -= cost;
        t.load(good, qty, cost, sell_at);
        self.note(i, w, (good, qty, false), (before, after), hour);
        self.record(i, w, self.reputation.known.trade);
        cost
    }

    /// What buying `qty` of `good` at world `w` costs trader `i` now (the
    /// posted cost, moved by its standing there).
    pub(crate) fn buy_cost(&self, i: usize, w: u16, good: u8, qty: u32) -> u64 {
        let g = usize::from(good);
        let world = &self.worlds[usize::from(w)];
        let posted = market::buy_cost(
            world.demand(g, &self.bases),
            world.stock[g],
            u64::from(qty),
            &self.market,
        );
        with_standing(posted, self.standing_pct(i, w))
    }

    /// The price change (%) world `w` gives trader `i`'s crew.
    fn standing_pct(&self, i: usize, w: u16) -> i32 {
        self.reputation.price_pct(self.traders[i].crew, w)
    }

    /// Whether world `w` turns trader `i`'s crew away.
    pub(crate) fn refuses(&self, i: usize, w: u16) -> bool {
        self.reputation.refuses(self.traders[i].crew, w)
    }

    /// Whether selling good `g` to world `w` relieves it: it needs the good
    /// and is short of it (an `aid` deed, §5c).
    fn relieves(&self, w: u16, g: usize) -> bool {
        let k = usize::from(w);
        let short = self.short.get(k).copied().unwrap_or(0);
        g < 32 && (short & self.worlds[k].needed) >> g & 1 == 1
    }

    /// Trader `i`'s crew did a deed tagged `tag` at world `w` today.
    pub(super) fn record(&mut self, i: usize, w: u16, tag: u8) {
        let day = self.day;
        let t = &mut self.traders[i];
        self.reputation.deed(t.crew, tag, w, day);
        self.reputation.align(&mut t.alignment, tag);
        self.witnessed(i, w, tag);
    }

    /// Trader `i`, docking at world `w`, tells of what it did in space.
    fn tell_deeds(&mut self, i: usize, w: u16) {
        let day = self.day;
        let t = &mut self.traders[i];
        let told: Vec<u8> = t.told.drain(..).map(|(tag, _)| tag).collect();
        for tag in told {
            self.reputation.tell(self.traders[i].crew, tag, w, day);
            self.witnessed(i, w, tag);
        }
    }

    /// If world `w` turns trader `i` away, the trader remembers it.
    fn turn_away(&mut self, i: usize, w: u16) {
        if self.refuses(i, w) {
            let (today, keep) = (self.day, self.reputation.tuning.refused_days);
            self.traders[i].turned_away(w, today, today.saturating_add(keep));
        }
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
        while qty > 0 && self.buy_cost(i, w, good, qty) > credits {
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

    /// A planner takes the contract it chose and plans its first step next
    /// hour. If another crew took it first this hour, it plans again.
    fn take_planned(&mut self, i: usize, contract: u32, hour: u64) {
        let _ = self.take(i, contract, hour);
        if let Place::Docked { until, .. } = &mut self.traders[i].place {
            *until = hour + 1;
        }
    }

    /// Acts on trader `i`'s plan: buys (unless the planet turns it away),
    /// then sets off (or waits).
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
                if qty > 0 && !self.refuses(i, world) {
                    self.buy(i, (world, good, qty), sell_at, hour);
                }
                Some((to, sell_at))
            }
            Plan::Carry {
                sell_at,
                system: to,
            } => {
                for c in &mut self.traders[i].hold {
                    c.sell_at = sell_at;
                }
                Some((to, sell_at))
            }
            Plan::Fetch { world, system: to } => Some((to, world)),
            Plan::Explore { system: to } => Some((to, NO_WORLD)),
            Plan::Wait => {
                self.unload_hire(i, hour);
                None
            }
            Plan::Take { contract } => return self.take_planned(i, contract, hour),
        };
        if !dest.is_some_and(|d| self.set_off(i, system, d, hour)) {
            let wait = hour + u64::from(self.trading.dock_hours.max(1));
            if let Place::Docked { until, .. } = &mut self.traders[i].place {
                *until = wait;
            }
        }
    }

    /// Sets trader `i` (docked in `system`) off for planet `land` of system
    /// `to`; false if it is there already or there is no route.
    fn set_off(&mut self, i: usize, system: u16, (to, land): (u16, u16), hour: u64) -> bool {
        if to != system {
            let Some(path) = self.route(i, system, to) else {
                return false;
            };
            self.depart(i, system, (&path, land), hour);
            return true;
        }
        let at = match self.traders[i].place {
            Place::Docked { world, .. } => world,
            Place::Travelling { .. } | Place::Lost { .. } => return false,
        };
        let known = self.world_system.get(usize::from(land)) == Some(&system);
        if known && land != at {
            self.fly(i, system, land, hour);
        }
        known && land != at
    }

    /// Flies between two planets of `system` (§5f).
    pub(crate) fn fly(&mut self, i: usize, system: u16, land: u16, hour: u64) {
        self.traders[i].place = Place::Travelling {
            from: system,
            to: system,
            depart: hour,
            arrive: hour + u64::from(self.trading.flight_hours.max(1)),
            rest: Vec::new(),
            land,
        };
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

    /// Leaves `from` along `path` (non-empty) for planet `land` at its end,
    /// first writing down the markets there as it last saw them.
    pub(crate) fn depart(&mut self, i: usize, from: u16, (path, land): (&[u16], u16), hour: u64) {
        let here = &self.system_worlds[usize::from(from)];
        let mut local = local_markets(&self.worlds, &self.short, here);
        for m in &mut local {
            m.board = self.contracts.board(m.world);
        }
        let cap = self.traders[i].memory_cap;
        self.traders[i].observe(from, self.day, &local, cap);
        let Some((&to, rest)) = path.split_first() else {
            return;
        };
        self.departures.push((i, from, to));
        self.traders[i].place = Place::Travelling {
            from,
            to,
            depart: hour,
            arrive: hour + u64::from(self.lane_hours(from, to)),
            rest: rest.to_vec(),
            land,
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

/// `credits` moved by `pct` % (positive: more).
pub(crate) fn with_standing(credits: u64, pct: i32) -> u64 {
    let factor = u64::try_from(100 + i64::from(pct)).unwrap_or(0);
    credits.saturating_mul(factor) / 100
}

#[cfg(test)]
mod tests;
