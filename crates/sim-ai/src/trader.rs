//! The NPC trader planner (DESIGN.md §5b-3). A docked trader plans its next
//! run from the markets it can see here and its own memory of markets it
//! has left: buy here and carry it to the market it remembers paying best
//! for the time it takes, adjusted for how old the memory is; or sell at
//! another planet of this system; or fly to a planet here where a run would
//! start better; or head empty to a remembered glut; or explore. It sees the
//! whole system's markets live but buys only at the planet it is at (§5f).
//!
//! Beliefs only (§16 item 3): this crate cannot name any ground-truth type.

use sim_beliefs::market;
use sim_beliefs::market::Demand;
use sim_beliefs::observe::{Cargo, LocalMarket, Sighting, expected_left, price_at, trust_pct};
use sim_beliefs::rng::RngStream;
use sim_beliefs::routes::{NO_ROUTE, Routes};
use sim_data::economy::{MAX_GOODS, MarketTuning, TraderTuning};

/// What a trader decided to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// Buy `qty` of `good` at `world`, then take it to `sell_at` in `system`
    /// (which may be the system it is in).
    Buy {
        world: u16,
        good: u8,
        qty: u32,
        sell_at: u16,
        system: u16,
    },
    /// Take the cargo it already holds to `sell_at` in `system`.
    Carry { sell_at: u16, system: u16 },
    /// Head empty to `world`, a market where a good is (or was) cheap.
    Fetch { world: u16, system: u16 },
    /// Go to a neighbouring system to see its markets.
    Explore { system: u16 },
    /// Nowhere to go (an isolated system); wait another dock period.
    Wait,
    /// Take contract `contract` from the board of the planet it is at
    /// (DESIGN.md §6b).
    Take { contract: u32 },
}

/// What a trader knows about itself.
#[derive(Debug, Clone, Copy)]
pub struct Me<'a> {
    /// A bulk freighter: carries only common goods, in a bigger hold.
    pub bulk: bool,
    pub credits: u64,
    /// The first lot in its hold, if any (planners carry one at a time).
    pub cargo: Option<Cargo>,
    /// Its sightings, oldest first.
    pub memory: &'a [Sighting],
    /// Systems it steers clear of until a day (raided there): (system,
    /// until day).
    pub avoid: &'a [(u16, u32)],
    /// Worlds that turned it away, until a day (DESIGN.md §5c): it plans
    /// no trade there.
    pub refused: &'a [(u16, u32)],
}

/// The best trade found so far: (score, plan).
type Best = Option<(u64, Plan)>;

/// Everything a docked trader plans from.
pub struct Outlook<'a> {
    pub here: u16,
    /// The planet it is at (the only one it can buy from).
    pub at: u16,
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

impl Me<'_> {
    /// Decides the next run from the local markets and memory only.
    pub fn plan(&self, rng: &mut RngStream, o: &Outlook) -> Plan {
        self.plan_scored(rng, o).0
    }

    /// As `plan`, with what the run is expected to make per trip hour (in
    /// hundredths of a credit; 0 for exploring or waiting), so a contract
    /// can be weighed against it.
    pub fn plan_scored(&self, rng: &mut RngStream, o: &Outlook) -> (Plan, u64) {
        let explore = rng.below(100) < u64::from(o.tuning.explore_pct);
        let best = match self.cargo {
            Some(c) => better(
                self.best_sale(&self.views(o, 1 << c.good), c),
                best_sale_here(o, c),
            ),
            None if explore => None,
            None => {
                let on_sale = self.buyable_here(o);
                // Nothing on sale here: no buy-here run, so no views.
                let here = (on_sale != 0)
                    .then(|| self.best_buy(o, &self.offers(o, on_sale)))
                    .flatten();
                better(here, self.best_in_system(o, on_sale))
            }
            .or_else(|| self.best_fetch(o, &self.views(o, self.carried(o)))),
        };
        match best {
            Some((score, plan)) => (plan, score),
            None if o.neighbours.is_empty() => (Plan::Wait, 0),
            None => {
                let i = usize::try_from(rng.below(o.neighbours.len() as u64)).unwrap_or(0);
                let system = o.neighbours[i];
                (Plan::Explore { system }, 0)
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
    fn best_buy(&self, o: &Outlook, offers: &Offers) -> Best {
        let margin = 100 + u64::from(o.tuning.min_margin_pct);
        let mut best: Option<(Score, Plan)> = None;
        for m in o.local {
            let extra = o.hours_to_planet(m.world);
            for lot in &offers.lots {
                let buy = u64::from(m.prices[lot.good]);
                if lot.top <= buy * margin {
                    continue;
                }
                let qty = self.affordable(m, lot.good, o.tuning);
                if qty == 0 {
                    continue;
                }
                // No offer can beat the best price, in full, at the nearest:
                // skip the good if even that would not beat the best run.
                let most = (lot.top - buy * 100) * u64::from(qty);
                let bound = Score::new(most, offers.nearest + extra);
                if best.is_some_and(|(b, _)| !bound.beats(b)) {
                    continue;
                }
                let worth = &offers.all[lot.from..lot.to];
                for v in worth.iter().filter(|v| v.expect > buy * margin) {
                    let units = qty.min(v.room);
                    let profit = (v.expect - buy * 100) * u64::from(units);
                    let score = Score::new(profit, v.trip + extra);
                    if best.is_none_or(|(b, _)| score.beats(b)) {
                        let to = (v.world, v.system);
                        best = Some((score, o.start_run(m.world, (lot.good, units), to)));
                    }
                }
            }
        }
        best.map(|(s, p)| (s.value(), p))
    }

    /// The best run that buys at one world here and sells at another in
    /// the same system, at today's prices, after the flight between them.
    /// Only goods in `on_sale` (see `buyable_here`) can start one.
    fn best_in_system(&self, o: &Outlook, on_sale: u32) -> Best {
        if o.local.len() < 2 || on_sale == 0 {
            return None;
        }
        let margin = 100 + u64::from(o.tuning.min_margin_pct);
        let mut best: Option<(Score, Plan)> = None;
        let dearest = dearest_here(o, on_sale);
        for m in o.local {
            let hours = o.planet_trip() + o.hours_to_planet(m.world);
            for g in goods_in(on_sale) {
                if dearest[g] * 100 <= u64::from(m.prices[g]) * margin {
                    continue;
                }
                let qty = self.affordable(m, g, o.tuning);
                if qty == 0 {
                    continue;
                }
                let buy = u64::from(m.prices[g]);
                for n in o.local.iter().filter(|n| n.world != m.world) {
                    let sell = u64::from(n.prices[g]);
                    let room = n.target[g].saturating_sub(n.stock[g]);
                    let units = u64::from(qty).min(room);
                    if units == 0 || sell * 100 <= buy * margin {
                        continue;
                    }
                    let score = Score::new((sell - buy) * 100 * units, hours);
                    if best.is_none_or(|(b, _)| score.beats(b)) {
                        let units = u32::try_from(units).unwrap_or(0);
                        best = Some((score, o.start_run(m.world, (g, units), (n.world, o.here))));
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
                            world: s.sighting.world,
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
        // Sized once: views are large, so growing the list would copy them.
        let mut out = Vec::with_capacity(self.memory.len());
        out.extend(self.reachable(o).map(|r| View::of(&r, o, goods)));
        out
    }

    /// Each remembered market elsewhere that can be reached.
    fn reachable<'a>(&'a self, o: &Outlook) -> impl Iterator<Item = Reach<'a>> {
        let elsewhere = self.memory.iter().filter(|s| s.system != o.here);
        elsewhere.filter_map(move |s| {
            let hours = o.routes.hours(o.here, s.system);
            let go =
                hours != NO_ROUTE && !self.avoids(s.system, o.day) && !self.refuses(s.world, o.day);
            go.then(|| Reach::of(s, hours, o))
        })
    }

    /// What remembered markets would pay for each good in `on_sale`, leaving
    /// out every offer that could not make the least margin even on the
    /// cheapest lot here: no buy-here run can use one.
    fn offers(&self, o: &Outlook, on_sale: u32) -> Offers {
        let margin = 100 + u64::from(o.tuning.min_margin_pct);
        let mut reach = Vec::with_capacity(self.memory.len());
        reach.extend(self.reachable(o));
        let mut out = Offers {
            nearest: reach.iter().map(|r| r.trip).min().unwrap_or(0),
            all: Vec::with_capacity(reach.len() * 4),
            lots: Vec::with_capacity(MAX_GOODS),
        };
        for good in goods_in(on_sale) {
            let selling = o.local.iter().filter(|m| m.for_sale(good) > 0);
            let Some(cheapest) = selling.map(|m| u64::from(m.prices[good])).min() else {
                continue;
            };
            let from = out.all.len();
            let least = cheapest * margin;
            out.all
                .extend(reach.iter().filter_map(|r| r.offer(good, least, o)));
            let top = out.all[from..].iter().map(|v| v.expect).max();
            let to = out.all.len();
            out.lots.extend(top.map(|top| Lot {
                good,
                top,
                from,
                to,
            }));
        }
        out
    }

    /// Whether it steers clear of `system` on `day`.
    fn avoids(&self, system: u16, day: u32) -> bool {
        self.avoid
            .iter()
            .any(|&(s, until)| s == system && until > day)
    }

    /// Whether it remembers world `world` turning it away on `day`.
    fn refuses(&self, world: u16, day: u32) -> bool {
        self.refused
            .iter()
            .any(|&(w, until)| w == world && until > day)
    }

    /// Goods some market here has surplus of and this ship may carry, as a
    /// bitset: the only goods a buy-here run can start with.
    #[must_use]
    pub fn buyable_here(&self, o: &Outlook) -> u32 {
        let goods = o.local.first().map_or(0, |m| m.prices.len()).min(MAX_GOODS);
        (0..goods)
            .filter(|&g| !self.bulk || o.bulk_goods & 1 << g != 0)
            .filter(|&g| o.local.iter().any(|m| m.for_sale(g) > 0))
            .fold(0, |mask, g| mask | 1 << g)
    }

    /// Goods this ship may carry, as a bitset (bulk freighters: common only).
    fn carried(&self, o: &Outlook) -> u32 {
        if self.bulk { o.bulk_goods } else { u32::MAX }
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
}

impl Outlook<'_> {
    /// Hours to fly to another planet of this system and dock there.
    fn planet_trip(&self) -> u64 {
        u64::from(self.tuning.flight_hours.max(1)) + u64::from(self.tuning.dock_hours)
    }

    /// Hours before it can buy at `world` here: 0 at the planet it is at.
    fn hours_to_planet(&self, world: u16) -> u64 {
        if world == self.at {
            0
        } else {
            self.planet_trip()
        }
    }

    /// The plan that starts a run buying `units` of good `g` at `world`
    /// here for planet `to`: buy now, or fly to `world` first.
    fn start_run(&self, world: u16, (g, units): (usize, u32), to: (u16, u16)) -> Plan {
        if world != self.at {
            return Plan::Fetch {
                world,
                system: self.here,
            };
        }
        Plan::Buy {
            world,
            good: u8::try_from(g).unwrap_or(0),
            qty: units,
            sell_at: to.0,
            system: to.1,
        }
    }
}

/// The best-paying other planet of this system for cargo `c`.
fn best_sale_here(o: &Outlook, c: Cargo) -> Best {
    let g = usize::from(c.good);
    o.local
        .iter()
        .filter(|m| m.world != o.at && m.buys(g))
        .map(|m| {
            let room = m.target[g].saturating_sub(m.stock[g]).max(1);
            let units = u64::from(c.qty).min(room);
            let score = Score::new(u64::from(m.prices[g]) * 100 * units, o.planet_trip());
            let plan = Plan::Carry {
                sell_at: m.world,
                system: o.here,
            };
            (score.value(), plan)
        })
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
}

/// The higher-scoring of two runs (the first on a tie).
fn better(a: Best, b: Best) -> Best {
    match (a, b) {
        (Some(x), Some(y)) if y.0 > x.0 => Some(y),
        (Some(x), _) => Some(x),
        (None, y) => y,
    }
}

/// How far a sighting is trusted (%): less as it ages, never below half.
fn trust(s: &Sighting, o: &Outlook) -> u32 {
    trust_pct(o.day.saturating_sub(s.day), o.tuning.stale_pct_per_day)
}

/// The goods in a bitset, lowest first.
fn goods_in(mut set: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let g = (set != 0).then(|| set.trailing_zeros() as usize)?;
        set &= set - 1;
        Some(g)
    })
}

/// The most any planet here with room pays for each good in `goods`.
fn dearest_here(o: &Outlook, goods: u32) -> [u64; MAX_GOODS] {
    let mut out = [0; MAX_GOODS];
    for g in goods_in(goods) {
        let roomy = o.local.iter().filter(|m| m.target[g] > m.stock[g]);
        out[g] = roomy.map(|m| u64::from(m.prices[g])).max().unwrap_or(0);
    }
    out
}

/// A remembered market that can be reached from here.
struct Reach<'a> {
    sighting: &'a Sighting,
    /// Hours to get there and dock.
    trip: u64,
    /// Days since it was seen, on arrival.
    days: u64,
    /// How far the sighting is trusted (%).
    trust: u64,
}

impl<'a> Reach<'a> {
    fn of(s: &'a Sighting, hours: u32, o: &Outlook) -> Self {
        Self {
            sighting: s,
            trip: u64::from(hours) + u64::from(o.tuning.dock_hours).max(1),
            days: u64::from(o.day.saturating_sub(s.day)) + u64::from(hours) / 24,
            trust: u64::from(trust(s, o)),
        }
    }

    /// The stock of good `g` it is expected to hold on arrival, assuming it
    /// has kept using the good at its usual rate (its wanted stock over the
    /// cover days) since it was seen.
    fn left(&self, g: usize, o: &Outlook) -> u64 {
        let cover = u64::from(o.market.cover_days.max(1));
        expected_left(self.sighting, g, self.days, cover)
    }

    /// The price (x trust %) it is expected to pay for good `g` with `left`
    /// in stock.
    fn expect(&self, (g, left): (usize, u64), o: &Outlook) -> u64 {
        u64::from(price_at(self.sighting, g, left, o.bases, o.market)) * self.trust
    }

    /// What it would pay for good `g`, if more than `least` and it has room.
    fn offer(&self, g: usize, least: u64, o: &Outlook) -> Option<Offer> {
        let s = self.sighting;
        let target = u64::from(s.target.get(g).copied().unwrap_or(0));
        if target == 0 {
            return None;
        }
        let left = self.left(g, o);
        let room = target.saturating_sub(left);
        if room == 0 || self.certainly_under(least, (g, left), o) {
            return None;
        }
        let expect = self.expect((g, left), o);
        (expect > least).then(|| Offer {
            world: s.world,
            system: s.system,
            trip: self.trip,
            expect,
            room: u32::try_from(room).unwrap_or(u32::MAX),
        })
    }

    /// Whether `expect` is sure to be `least` or less, found without
    /// working out the price (which divides): the price is at most the
    /// larger of the floor and base x target / stock.
    fn certainly_under(&self, least: u64, (g, left): (usize, u64), o: &Outlook) -> bool {
        let base = u64::from(o.bases[g]);
        let floor = (base * u64::from(o.market.price_floor_pct) / 100).max(1);
        let wanted = u128::from(base * u64::from(self.sighting.target[g]));
        floor * self.trust <= least
            && wanted * u128::from(self.trust) <= u128::from(least) * u128::from(left.max(1))
    }
}

/// What a remembered market would pay for one good on arrival.
struct Offer {
    world: u16,
    system: u16,
    trip: u64,
    /// The expected price (x trust %, so in hundredths).
    expect: u64,
    /// Units it is expected to take.
    room: u32,
}

/// The offers for one good: `Offers::all[from..to]`, and the best of them.
struct Lot {
    good: usize,
    top: u64,
    from: usize,
    to: usize,
}

/// Offers worth buying for, good by good.
struct Offers {
    all: Vec<Offer>,
    lots: Vec<Lot>,
    /// The shortest trip to any remembered market.
    nearest: u64,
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
    fn of(r: &Reach<'a>, o: &Outlook, only: u32) -> Self {
        let s = r.sighting;
        let goods = s.stock.len().min(MAX_GOODS);
        let mut expect = [0; MAX_GOODS];
        let mut room = [0; MAX_GOODS];
        for g in 0..goods {
            let target = u64::from(s.target[g]);
            if target == 0 || only & 1 << g == 0 {
                continue;
            }
            let left = r.left(g, o);
            expect[g] = r.expect((g, left), o);
            room[g] = u32::try_from(target.saturating_sub(left)).unwrap_or(u32::MAX);
        }
        Self {
            sighting: s,
            trip: r.trip,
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

#[cfg(test)]
mod tests;
