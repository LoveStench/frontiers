//! NPC trade ships (DESIGN.md §5b: physical transport). A trader docks,
//! sells, looks at the markets in that system, remembers what it saw, then
//! plans its next run from that memory: buy here, carry it to the market it
//! remembers paying best for the time it takes, adjusted for how old the
//! memory is.
//!
//! Beliefs only (§16 item 3): planning sees a `LocalMarket` slice (the
//! system it is docked at) and its own `memory`, nothing else. The memory
//! is the first piece of the belief store; news and sharing come in Stage 8.

use serde::{Deserialize, Serialize};
use sim_data::economy::{MAX_GOODS, MarketTuning, TraderTuning};

use super::market::{self, Demand};

use super::chart::Chart;
use super::routes::{NO_ROUTE, Routes};
use crate::hash::StateHasher;
use crate::rng::RngStream;

/// One market the trader saw on the dock: its stock of each good, the stock
/// it wanted (0 where it was not buying), and which goods it needs. From
/// these and the public price rule the trader estimates what the market will
/// pay by the time it gets there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sighting {
    pub world: u16,
    pub system: u16,
    pub day: u32,
    pub stock: Vec<u32>,
    pub target: Vec<u32>,
    pub needed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cargo {
    pub good: u8,
    pub qty: u32,
    /// Credits paid per unit.
    pub paid: u32,
    /// The world it is taking the cargo to.
    pub sell_at: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// At a system until hour `until`.
    Docked { system: u16, until: u64 },
    /// On the lane `from` -> `to`, arriving at hour `arrive`; `rest` is the
    /// rest of the route after `to`.
    Travelling {
        from: u16,
        to: u16,
        depart: u64,
        arrive: u64,
        rest: Vec<u16>,
    },
}

/// A market the docked trader can see right now (borrowed from the world,
/// so building one costs nothing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalMarket<'a> {
    pub world: u16,
    /// Price of each good (what buying one costs, and what selling earns).
    pub prices: &'a [u32],
    /// Stock the market wants of each good (0: it does not buy that good).
    pub target: &'a [u64],
    pub stock: &'a [u64],
    /// The market's own daily use of each good.
    pub use_per_day: &'a [u64],
    /// Goods it needs (rather than merely wants), as a bitset.
    pub needed: u32,
}

impl LocalMarket<'_> {
    /// Whether the market buys good `g`.
    #[must_use]
    pub fn buys(&self, g: usize) -> bool {
        self.target.get(g).is_some_and(|t| *t > 0)
    }

    /// Units of good `g` it will sell: only stock above what it wants to
    /// hold, so a world never sells what it needs.
    #[must_use]
    pub fn for_sale(&self, g: usize) -> u64 {
        self.stock[g].saturating_sub(self.target[g])
    }
}

/// What a trader decided to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// Buy `qty` of `good` at `world`, then take it to `sell_at` in `system`.
    Buy {
        world: u16,
        good: u8,
        qty: u32,
        sell_at: u16,
        system: u16,
    },
    /// Take the cargo it already holds to `sell_at` in `system`.
    Carry { sell_at: u16, system: u16 },
    /// Head empty to a remembered market where a good was cheap.
    Fetch { system: u16 },
    /// Go to a neighbouring system to see its markets.
    Explore { system: u16 },
    /// Nowhere to go (an isolated system); wait another dock period.
    Wait,
}

/// What decides a trader's moves (DESIGN.md §16 item 4: the player is a
/// trader with a different input source, never a special case).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pilot {
    /// The NPC planner: plans from its sightings after each dock period.
    Planner,
    /// Orders from outside (the player's UI, or a scripted bot). Waits
    /// docked until ordered; never sells or plans on its own.
    Commands,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trader {
    pub pilot: Pilot,
    /// A bulk freighter: carries only common goods, in a bigger hold.
    pub bulk: bool,
    pub place: Place,
    /// Lots carried, at most one per good; their units never exceed the
    /// hold's capacity.
    pub hold: Vec<Cargo>,
    pub credits: u64,
    pub memory: Vec<Sighting>,
    /// Most sightings it keeps.
    pub memory_cap: u32,
    pub chart: Chart,
    pub rng: RngStream,
}

/// The best trade found so far: (score, plan).
type Best = Option<(u64, Plan)>;

/// Everything a docked trader plans from.
pub struct Outlook<'a> {
    pub here: u16,
    pub day: u32,
    pub local: &'a [LocalMarket<'a>],
    pub neighbours: &'a [u16],
    pub routes: &'a Routes,
    pub tuning: &'a TraderTuning,
    /// Goods bulk freighters carry, as a bitset by good index.
    pub bulk_goods: u32,
    /// Base prices and the market rules (public knowledge).
    pub bases: &'a [u32],
    pub market: &'a MarketTuning,
}

impl Trader {
    /// Remembers today's prices at every local market, keeping the newest
    /// `memory` sightings.
    pub fn observe(&mut self, here: u16, day: u32, local: &[LocalMarket], memory: u32) {
        for m in local {
            // Replaces any older sighting of this world, reusing its buffers;
            // the new one goes last, as memory order breaks ties in planning.
            let (mut stock, mut target) = match self.memory.iter().position(|s| s.world == m.world)
            {
                Some(i) => {
                    let old = self.memory.remove(i);
                    (old.stock, old.target)
                }
                None => (Vec::new(), Vec::new()),
            };
            let small = |v: &u64| u32::try_from(*v).unwrap_or(u32::MAX);
            stock.clear();
            stock.extend(m.stock.iter().map(small));
            target.clear();
            target.extend(m.target.iter().map(small));
            self.memory.push(Sighting {
                world: m.world,
                system: here,
                day,
                stock,
                target,
                needed: m.needed,
            });
        }
        let keep = usize::try_from(memory).unwrap_or(usize::MAX);
        while self.memory.len() > keep {
            let oldest = (0..self.memory.len()).min_by_key(|&i| self.memory[i].day);
            if let Some(i) = oldest {
                self.memory.remove(i);
            }
        }
    }

    /// Units in the hold, all goods together.
    #[must_use]
    pub fn held(&self) -> u32 {
        self.hold.iter().map(|c| c.qty).sum()
    }

    /// Adds `qty` units of `good` bought for `cost` credits in all, merging
    /// with a lot of the same good (paid becomes the average per unit).
    pub fn load(&mut self, good: u8, qty: u32, cost: u64, sell_at: u16) {
        if qty == 0 {
            return;
        }
        match self.hold.iter_mut().find(|c| c.good == good) {
            Some(c) => {
                let total = u64::from(c.paid) * u64::from(c.qty) + cost;
                c.qty += qty;
                c.paid = u32::try_from(total / u64::from(c.qty)).unwrap_or(u32::MAX);
                c.sell_at = sell_at;
            }
            None => self.hold.push(Cargo {
                good,
                qty,
                paid: u32::try_from(cost / u64::from(qty)).unwrap_or(u32::MAX),
                sell_at,
            }),
        }
    }

    /// Takes up to `qty` units of `good` out of the hold; returns how many.
    pub fn unload(&mut self, good: u8, qty: u32) -> u32 {
        let Some(i) = self.hold.iter().position(|c| c.good == good) else {
            return 0;
        };
        let taken = qty.min(self.hold[i].qty);
        self.hold[i].qty -= taken;
        if self.hold[i].qty == 0 {
            self.hold.remove(i);
        }
        taken
    }

    /// Decides the next run from the local markets and memory only.
    pub fn plan(&mut self, o: &Outlook) -> Plan {
        let explore = self.rng.below(100) < u64::from(o.tuning.explore_pct);
        let best = match self.hold.first().copied() {
            Some(c) => self.best_sale(&self.views(o, 1 << c.good), c),
            None if explore => None,
            None => self
                .best_buy(o, &self.views(o, self.buyable_here(o)))
                .or_else(|| self.best_fetch(o, &self.views(o, u32::MAX))),
        };
        match best {
            Some((_, plan)) => plan,
            None if o.neighbours.is_empty() => Plan::Wait,
            None => {
                let i = usize::try_from(self.rng.below(o.neighbours.len() as u64)).unwrap_or(0);
                Plan::Explore {
                    system: o.neighbours[i],
                }
            }
        }
    }

    /// The remembered market elsewhere that pays best per hour for `c`.
    fn best_sale(&self, views: &[View], c: Cargo) -> Best {
        let mut best: Option<(Score, Plan)> = None;
        for v in views {
            let g = usize::from(c.good);
            let expect = v.expect[g];
            if expect == 0 {
                continue;
            }
            let units = c.qty.min(v.room[g]).max(1);
            let score = Score::new(expect * u64::from(units), v.trip);
            if best.is_none_or(|(b, _)| score.beats(b)) {
                let plan = Plan::Carry {
                    sell_at: v.sighting.world,
                    system: v.sighting.system,
                };
                best = Some((score, plan));
            }
        }
        best.map(|(s, p)| (s.value(), p))
    }

    /// The most profitable buy-here, sell-there run per hour it remembers.
    fn best_buy(&self, o: &Outlook, views: &[View]) -> Best {
        let goods = o.local.first().map_or(0, |m| m.prices.len());
        // The best remembered price for each good (trust applied), to skip
        // goods nowhere pays more for.
        let top: Vec<u64> = (0..goods)
            .map(|g| views.iter().map(|v| v.expect[g]).max().unwrap_or(0))
            .collect();
        let margin = 100 + u64::from(o.tuning.min_margin_pct);
        let mut best: Option<(Score, Plan)> = None;
        for m in o.local {
            for g in 0..goods {
                let buy = u64::from(m.prices[g]);
                if top[g] <= buy * margin || (self.bulk && o.bulk_goods & 1 << g == 0) {
                    continue;
                }
                let qty = self.affordable(m, g, o.tuning);
                if qty == 0 {
                    continue;
                }
                for v in views {
                    let expect = v.expect[g];
                    let units = qty.min(v.room[g]);
                    if units == 0 || expect <= buy * margin {
                        continue;
                    }
                    let score = Score::new((expect - buy * 100) * u64::from(units), v.trip);
                    if best.is_none_or(|(b, _)| score.beats(b)) {
                        let plan = Plan::Buy {
                            world: m.world,
                            good: u8::try_from(g).unwrap_or(0),
                            qty: units,
                            sell_at: v.sighting.world,
                            system: v.sighting.system,
                        };
                        best = Some((score, plan));
                    }
                }
            }
        }
        best.map(|(s, p)| (s.value(), p))
    }

    /// When nothing here is worth buying: the best run that starts by
    /// heading empty to a remembered market that had a good cheap, then
    /// carries it to the best remembered buyer.
    fn best_fetch(&self, o: &Outlook, views: &[View]) -> Best {
        let goods = views.first().map_or(0, |v| v.goods);
        let margin = 100 + u64::from(o.tuning.min_margin_pct);
        let mut best: Option<(Score, Plan)> = None;
        for g in (0..goods).filter(|g| !self.bulk || o.bulk_goods & 1 << g != 0) {
            let Some(d) = views.iter().max_by_key(|v| v.expect[g]) else {
                continue;
            };
            // Nothing can be bought below the floor, so skip goods no
            // remembered buyer pays the floor plus the margin for.
            let floor = u64::from(o.bases[g]) * u64::from(o.market.price_floor_pct);
            if d.expect[g] <= floor * margin / 100 {
                continue;
            }
            for s in views
                .iter()
                .filter(|s| s.sighting.world != d.sighting.world)
            {
                let Some((buy, most)) = self.source(s, g, o) else {
                    continue;
                };
                let units = most.min(d.room[g]);
                if units == 0 || d.expect[g] <= buy * margin {
                    continue;
                }
                let onward = o.routes.hours(s.sighting.system, d.sighting.system);
                let hours = s.trip + u64::from(onward) + u64::from(o.tuning.dock_hours);
                let score = Score::new((d.expect[g] - buy * 100) * u64::from(units), hours);
                if best.is_none_or(|(b, _)| score.beats(b)) {
                    best = Some((
                        score,
                        Plan::Fetch {
                            system: s.sighting.system,
                        },
                    ));
                }
            }
        }
        best.map(|(s, p)| (s.value(), p))
    }

    /// What good `g` cost at remembered market `s` and the most units a run
    /// could buy there (hold, surplus, credits), if `s` had any to sell.
    fn source(&self, s: &View, g: usize, o: &Outlook) -> Option<(u64, u32)> {
        let stock = s.sighting.stock[g];
        if stock <= s.sighting.target[g] {
            return None;
        }
        let demand = Demand {
            base: o.bases[g],
            target: u64::from(s.sighting.target[g]),
            need: s.sighting.needed & 1 << g != 0,
        };
        let buy = u64::from(market::price(demand, u64::from(stock), o.market));
        let hold = if self.bulk {
            o.tuning.bulk_capacity
        } else {
            o.tuning.capacity
        };
        let afford = u32::try_from(self.credits / buy.max(1)).unwrap_or(u32::MAX);
        Some((buy, hold.min(stock).min(afford)))
    }

    /// Each remembered market elsewhere that can be reached, with its trip
    /// hours and what it is expected to pay and take on arrival. Only the
    /// goods in the bitset `goods` are worked out; the rest read as 0.
    fn views<'a>(&'a self, o: &Outlook, goods: u32) -> Vec<View<'a>> {
        self.memory
            .iter()
            .filter(|s| s.system != o.here)
            .filter_map(|s| {
                let hours = o.routes.hours(o.here, s.system);
                (hours != NO_ROUTE).then(|| View::of(s, hours, o, goods))
            })
            .collect()
    }

    /// Goods some market here has surplus of and this ship may carry, as a
    /// bitset: the only goods a buy-here run can start with.
    pub(super) fn buyable_here(&self, o: &Outlook) -> u32 {
        let goods = o.local.first().map_or(0, |m| m.prices.len()).min(MAX_GOODS);
        (0..goods)
            .filter(|&g| !self.bulk || o.bulk_goods & 1 << g != 0)
            .filter(|&g| o.local.iter().any(|m| m.for_sale(g) > 0))
            .fold(0, |mask, g| mask | 1 << g)
    }

    /// Units of good `g` it can buy at `m` (hold, stock on sale, credits).
    fn affordable(&self, m: &LocalMarket, g: usize, t: &TraderTuning) -> u32 {
        let price = u64::from(m.prices[g].max(1));
        let hold = if self.bulk {
            t.bulk_capacity
        } else {
            t.capacity
        };
        let qty = u64::from(hold).min(m.for_sale(g)).min(self.credits / price);
        u32::try_from(qty).unwrap_or(0)
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.pilot == Pilot::Commands));
        h.write_u64(u64::from(self.chart.count()));
        h.write_u64(u64::from(self.bulk));
        match &self.place {
            Place::Docked { system, until } => {
                h.write_u64(u64::from(*system));
                h.write_u64(*until);
            }
            Place::Travelling {
                from,
                to,
                arrive,
                rest,
                ..
            } => {
                h.write_u64(u64::from(*from) << 16 | u64::from(*to));
                h.write_u64(*arrive);
                h.write_u64(rest.len() as u64);
            }
        }
        for c in &self.hold {
            h.write_u64(u64::from(c.good) << 48 | u64::from(c.qty) << 16 | u64::from(c.sell_at));
            h.write_u64(u64::from(c.paid));
        }
        h.write_u64(self.credits);
        h.write_u64(self.memory.len() as u64);
        self.rng.hash_into(h);
    }
}

/// How far a sighting is trusted (%): less as it ages, never below half.
fn trust(s: &Sighting, o: &Outlook) -> u32 {
    trust_pct(o.day.saturating_sub(s.day), o.tuning.stale_pct_per_day)
}

/// How far a sighting `age_days` old is trusted (%), never below half.
#[must_use]
pub fn trust_pct(age_days: u32, stale_pct_per_day: u32) -> u32 {
    100 - age_days.saturating_mul(stale_pct_per_day).min(50)
}

/// The stock of good `g` a market seen in `s` is expected to hold `days`
/// later, assuming it kept using its wanted stock over `cover` days.
#[must_use]
pub fn expected_left(s: &Sighting, g: usize, days: u64, cover: u64) -> u64 {
    let target = u64::from(s.target[g]);
    u64::from(s.stock[g]).saturating_sub(target / cover.max(1) * days)
}

/// The public price rule applied to stock `left` of good `g` at the market
/// seen in `s`.
#[must_use]
pub fn price_at(s: &Sighting, g: usize, left: u64, bases: &[u32], m: &MarketTuning) -> u32 {
    let demand = Demand {
        base: bases[g],
        target: u64::from(s.target[g]),
        need: s.needed & 1 << g != 0,
    };
    market::price(demand, left, m)
}

/// A remembered market seen from here: per good, the expected price on
/// arrival (x trust %, so in hundredths) and how much it is expected to take.
/// Fixed-size per-good arrays (lint caps goods at `MAX_GOODS`), so building
/// the views for a plan allocates once rather than twice per market.
struct View<'a> {
    sighting: &'a Sighting,
    trip: u64,
    goods: usize,
    expect: [u64; MAX_GOODS],
    room: [u32; MAX_GOODS],
}

impl<'a> View<'a> {
    /// Assumes the market has kept using each good at its usual rate (its
    /// wanted stock over the cover days) since it was seen.
    fn of(s: &'a Sighting, hours: u32, o: &Outlook, only: u32) -> Self {
        let days = u64::from(o.day.saturating_sub(s.day)) + u64::from(hours) / 24;
        let trust = u64::from(trust(s, o));
        let cover = u64::from(o.market.cover_days.max(1));
        let goods = s.stock.len().min(MAX_GOODS);
        let mut expect = [0; MAX_GOODS];
        let mut room = [0; MAX_GOODS];
        for g in 0..goods {
            let target = u64::from(s.target[g]);
            if target == 0 || only & 1 << g == 0 {
                continue;
            }
            let left = expected_left(s, g, days, cover);
            expect[g] = u64::from(price_at(s, g, left, o.bases, o.market)) * trust;
            room[g] = u32::try_from(target.saturating_sub(left)).unwrap_or(u32::MAX);
        }
        Self {
            sighting: s,
            trip: u64::from(hours) + u64::from(o.tuning.dock_hours).max(1),
            goods,
            expect,
            room,
        }
    }
}

/// Profit (in hundredths of a credit) per trip hour, kept as a fraction so
/// comparing two needs no division.
#[derive(Clone, Copy)]
struct Score {
    profit: u64,
    hours: u64,
}

impl Score {
    fn new(profit: u64, hours: u64) -> Self {
        Self {
            profit,
            hours: hours.max(1),
        }
    }

    fn beats(self, other: Self) -> bool {
        u128::from(self.profit) * u128::from(other.hours)
            > u128::from(other.profit) * u128::from(self.hours)
    }

    fn value(self) -> u64 {
        self.profit / self.hours
    }
}
