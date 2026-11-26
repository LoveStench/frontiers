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
use sim_data::economy::{MarketTuning, TraderTuning};

use super::market::{self, Demand};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trader {
    /// A bulk freighter: carries only common goods, in a bigger hold.
    pub bulk: bool,
    pub place: Place,
    pub cargo: Option<Cargo>,
    pub credits: u64,
    pub memory: Vec<Sighting>,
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
            self.memory.retain(|s| s.world != m.world);
            let small = |v: &u64| u32::try_from(*v).unwrap_or(u32::MAX);
            self.memory.push(Sighting {
                world: m.world,
                system: here,
                day,
                stock: m.stock.iter().map(small).collect(),
                target: m.target.iter().map(small).collect(),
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

    /// Decides the next run from the local markets and memory only.
    pub fn plan(&mut self, o: &Outlook) -> Plan {
        let explore = self.rng.below(100) < u64::from(o.tuning.explore_pct);
        let best = match self.cargo {
            Some(c) => self.best_sale(o, c),
            None if explore => None,
            None => self.best_buy(o).or_else(|| self.best_fetch(o)),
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
    fn best_sale(&self, o: &Outlook, c: Cargo) -> Best {
        let mut best: Option<(Score, Plan)> = None;
        for v in self.views(o) {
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
    fn best_buy(&self, o: &Outlook) -> Best {
        let views = self.views(o);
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
                for v in &views {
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
    fn best_fetch(&self, o: &Outlook) -> Best {
        let views = self.views(o);
        let goods = views.first().map_or(0, |v| v.expect.len());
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
                let Some((buy, units)) = self.source(s, d, g, o) else {
                    continue;
                };
                if d.expect[g] <= buy * margin {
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

    /// What good `g` cost at remembered market `s` and how many units
    /// a run to `d` could carry, if `s` had any.
    fn source(&self, s: &View, d: &View, g: usize, o: &Outlook) -> Option<(u64, u32)> {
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
        let units = hold.min(stock).min(d.room[g]).min(afford);
        (units > 0).then_some((buy, units))
    }

    /// Each remembered market elsewhere that can be reached, with its trip
    /// hours and what it is expected to pay and take on arrival.
    fn views<'a>(&'a self, o: &Outlook) -> Vec<View<'a>> {
        self.memory
            .iter()
            .filter(|s| s.system != o.here)
            .filter_map(|s| {
                let hours = o.routes.hours(o.here, s.system);
                (hours != NO_ROUTE).then(|| View::of(s, hours, o))
            })
            .collect()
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
        if let Some(c) = self.cargo {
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
    let age = o.day.saturating_sub(s.day);
    100 - age.saturating_mul(o.tuning.stale_pct_per_day).min(50)
}

/// A remembered market seen from here: per good, the expected price on
/// arrival (x trust %, so in hundredths) and how much it is expected to take.
struct View<'a> {
    sighting: &'a Sighting,
    trip: u64,
    expect: Vec<u64>,
    room: Vec<u32>,
}

impl<'a> View<'a> {
    /// Assumes the market has kept using each good at its usual rate (its
    /// wanted stock over the cover days) since it was seen.
    fn of(s: &'a Sighting, hours: u32, o: &Outlook) -> Self {
        let days = u64::from(o.day.saturating_sub(s.day)) + u64::from(hours) / 24;
        let trust = u64::from(trust(s, o));
        let cover = u64::from(o.market.cover_days.max(1));
        let mut expect = Vec::with_capacity(s.stock.len());
        let mut room = Vec::with_capacity(s.stock.len());
        for g in 0..s.stock.len() {
            let target = u64::from(s.target[g]);
            if target == 0 {
                expect.push(0);
                room.push(0);
                continue;
            }
            let left = u64::from(s.stock[g]).saturating_sub(target / cover * days);
            let demand = Demand {
                base: o.bases[g],
                target,
                need: s.needed & 1 << g != 0,
            };
            expect.push(u64::from(market::price(demand, left, o.market)) * trust);
            room.push(u32::try_from(target.saturating_sub(left)).unwrap_or(u32::MAX));
        }
        Self {
            sighting: s,
            trip: u64::from(hours) + u64::from(o.tuning.dock_hours).max(1),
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
