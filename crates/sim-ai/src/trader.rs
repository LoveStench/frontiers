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
                    .then(|| self.best_buy(o, &self.views(o, on_sale), on_sale))
                    .flatten();
                better(here, self.best_in_system(o, on_sale))
            }
            .or_else(|| self.best_fetch(o, &self.views(o, self.carried(o)))),
        };
        match best {
            Some((_, plan)) => plan,
            None if o.neighbours.is_empty() => Plan::Wait,
            None => {
                let i = usize::try_from(rng.below(o.neighbours.len() as u64)).unwrap_or(0);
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
    /// Only goods in `on_sale` are looked at: no other good can be bought
    /// here, so the result is the same as looking at every good.
    fn best_buy(&self, o: &Outlook, views: &[View], on_sale: u32) -> Best {
        let goods = o.local.first().map_or(0, |m| m.prices.len()).min(MAX_GOODS);
        let candidates: Vec<usize> = (0..goods).filter(|&g| on_sale & 1 << g != 0).collect();
        let top = best_expected(&candidates, views);
        let margin = 100 + u64::from(o.tuning.min_margin_pct);
        let nearest = views.iter().map(|v| v.trip).min().unwrap_or(0);
        let mut best: Option<(Score, Plan)> = None;
        for m in o.local {
            for &g in &candidates {
                let buy = u64::from(m.prices[g]);
                if top[g] <= buy * margin || (self.bulk && o.bulk_goods & 1 << g == 0) {
                    continue;
                }
                let qty = self.affordable(m, g, o.tuning);
                if qty == 0 {
                    continue;
                }
                let extra = o.hours_to_planet(m.world);
                // No view can beat the best price, in full, at the nearest:
                // skip the good if even that would not beat the best run.
                let most = (top[g] - buy * 100) * u64::from(qty);
                let bound = Score::new(most, nearest + extra);
                if best.is_some_and(|(b, _)| !bound.beats(b)) {
                    continue;
                }
                for v in views {
                    let expect = v.expect[g];
                    let units = qty.min(v.room[g]);
                    if units == 0 || expect <= buy * margin {
                        continue;
                    }
                    let hours = v.trip + extra;
                    let score = Score::new((expect - buy * 100) * u64::from(units), hours);
                    if best.is_none_or(|(b, _)| score.beats(b)) {
                        let to = (v.sighting.world, v.sighting.system);
                        best = Some((score, o.start_run(m.world, (g, units), to)));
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
        for m in o.local {
            let hours = o.planet_trip() + o.hours_to_planet(m.world);
            for g in (0..MAX_GOODS).filter(|&g| on_sale & 1 << g != 0) {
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
        for s in self.memory.iter().filter(|s| s.system != o.here) {
            let hours = o.routes.hours(o.here, s.system);
            if hours != NO_ROUTE && !self.avoids(s.system, o.day) {
                out.push(View::of(s, hours, o, goods));
            }
        }
        out
    }

    /// Whether it steers clear of `system` on `day`.
    fn avoids(&self, system: u16, day: u32) -> bool {
        self.avoid
            .iter()
            .any(|&(s, until)| s == system && until > day)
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

/// The best remembered price of each candidate good (trust applied), to
/// skip goods nowhere pays more for.
fn best_expected(candidates: &[usize], views: &[View]) -> [u64; MAX_GOODS] {
    let mut top = [0u64; MAX_GOODS];
    for &g in candidates {
        top[g] = views.iter().map(|v| v.expect[g]).max().unwrap_or(0);
    }
    top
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
