//! The galaxy economy (DESIGN.md §5b): every world's people, industries and
//! market, and the NPC trade ships that carry goods between them along the
//! lanes. Worlds step daily; traders step hourly. Money and stock are whole
//! numbers (§16). No world or trader reads another's state except through
//! the trader's own sightings (beliefs only, §16 item 3).

pub mod market;
mod routes;
pub mod trader;
pub mod view;
pub mod world;

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::economy::{MarketTuning, ProductionTuning, TraderTuning};

use crate::galaxy::Galaxy;
use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};
pub use routes::Routes;
use trader::{Cargo, LocalMarket, Outlook, Place, Plan, Trader};
use world::{Rates, WorldEconomy};

/// Stream subsystem tags. Never reuse or renumber.
const SUBSYSTEM_ECONOMY: u32 = 7;
const SUBSYSTEM_TRADER: u32 = 8;

/// Galaxy-wide numbers the sweep and the god view read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    /// Units sold by traders today so far, and on the last full day.
    pub traded_today: u64,
    pub traded_yesterday: u64,
    /// Most units sold in any one day so far.
    pub peak_daily: u64,
    /// Worlds short of at least one need (as of the last day).
    pub shortage_worlds: u32,
    /// World-good pairs that have gone into shortage, ever.
    pub shortages_started: u64,
    pub people: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Economy {
    /// One per galaxy world, same order.
    pub worlds: Vec<WorldEconomy>,
    pub traders: Vec<Trader>,
    pub stats: Stats,
    pub day: u32,
    /// Bitset of goods each world is short of.
    short: Vec<u32>,
    rates: Vec<Rates>,
    bases: Vec<u32>,
    market: MarketTuning,
    production: ProductionTuning,
    trading: TraderTuning,
    routes: Routes,
    world_system: Vec<u16>,
    /// Goods bulk freighters carry (common tier), as a bitset.
    bulk_goods: u32,
    system_worlds: Vec<Vec<u16>>,
    neighbours: Vec<Vec<u16>>,
}

impl Economy {
    /// Populates every world and places the traders.
    #[must_use]
    pub fn new(galaxy: &Galaxy, content: &Content, seed: u64) -> Self {
        let e = &content.economy;
        let rates = Rates::for_types(&galaxy.world_types, e);
        let mut rng = RngStream::derive(seed, key(SUBSYSTEM_ECONOMY, 0));
        let worlds = populate(galaxy, &rates, &e.tuning.market, &mut rng);
        let mut economy = Self {
            worlds,
            traders: Vec::new(),
            stats: Stats::default(),
            day: 0,
            short: vec![0; galaxy.worlds.len()],
            rates,
            bases: e.goods.values().map(|g| g.base_price).collect(),
            market: e.tuning.market,
            production: e.tuning.production,
            trading: e.tuning.traders,
            routes: Routes::of(galaxy),
            world_system: galaxy.worlds.iter().map(|w| w.system).collect(),
            bulk_goods: e
                .goods
                .values()
                .enumerate()
                .filter(|(_, g)| g.tier == "common")
                .fold(0, |bits, (n, _)| bits | 1 << n),
            system_worlds: system_worlds(galaxy),
            neighbours: (0..galaxy.systems.len())
                .filter_map(|s| u16::try_from(s).ok())
                .map(|s| galaxy.lanes_of(s).map(|(o, _)| o).collect())
                .collect(),
        };
        let bases = economy.bases.clone();
        for w in &mut economy.worlds {
            w.reprice_all(&bases, &economy.market);
        }
        economy.place_traders(galaxy.systems.len(), seed, &mut rng);
        economy.stats.people = economy.worlds.iter().map(|w| w.people).sum();
        economy
    }

    fn place_traders(&mut self, systems: usize, seed: u64, rng: &mut RngStream) {
        let count = systems * self.trading.per_ten_systems as usize / 10;
        for id in 0..count {
            let system = u16::try_from(crate::galaxy::index(rng, systems)).unwrap_or(0);
            let until = rng.below(u64::from(self.trading.dock_hours) + 1);
            let mut t = Trader {
                bulk: rng.below(100) < u64::from(self.trading.bulk_pct),
                place: Place::Docked { system, until },
                hold: Vec::new(),
                credits: u64::from(self.trading.start_credits),
                memory: Vec::new(),
                rng: RngStream::derive(seed, key(SUBSYSTEM_TRADER, id as u64)),
            };
            let here = &self.system_worlds[usize::from(system)];
            t.observe(
                system,
                0,
                &local_markets(&self.worlds, here),
                self.trading.memory,
            );
            self.traders.push(t);
        }
    }

    /// The markets at a system, as a docked trader sees them.
    #[must_use]
    pub fn local(&self, system: u16) -> Vec<LocalMarket<'_>> {
        let here = self
            .system_worlds
            .get(usize::from(system))
            .map_or(&[][..], Vec::as_slice);
        local_markets(&self.worlds, here)
    }

    /// One strategic hour: every trader moves, docks or plans.
    pub fn step_hour(&mut self, hour: u64) {
        for i in 0..self.traders.len() {
            self.step_trader(i, hour);
        }
    }

    fn step_trader(&mut self, i: usize, hour: u64) {
        match &mut self.traders[i].place {
            Place::Travelling {
                from,
                to,
                depart,
                arrive,
                rest,
            } if hour >= *arrive => {
                if rest.is_empty() {
                    let at = *to;
                    self.dock(i, at, hour);
                } else {
                    let next = rest.remove(0);
                    *arrive = hour + u64::from(self.routes.hours(*to, next));
                    (*from, *to, *depart) = (*to, next, hour);
                }
            }
            Place::Docked { system, until } if hour >= *until => {
                let at = *system;
                self.plan(i, at, hour);
            }
            _ => {}
        }
    }

    /// Arrives at `system`: sells any cargo, looks at the markets, waits.
    fn dock(&mut self, i: usize, system: u16, hour: u64) {
        self.sell(i, system);
        let here = &self.system_worlds[usize::from(system)];
        let local = local_markets(&self.worlds, here);
        self.traders[i].observe(system, self.day, &local, self.trading.memory);
        self.traders[i].place = Place::Docked {
            system,
            until: hour + u64::from(self.trading.dock_hours),
        };
    }

    /// Sells every lot here that some world buys; lots nobody here buys
    /// stay in the hold.
    fn sell(&mut self, i: usize, system: u16) {
        let lots = self.traders[i].hold.clone();
        for c in lots {
            self.sell_lot(i, system, c);
        }
    }

    /// Sells lot `c` at its destination world if it is here and buying,
    /// otherwise at the best-paying world here that buys it.
    fn sell_lot(&mut self, i: usize, system: u16, c: Cargo) {
        let g = usize::from(c.good);
        let here = &self.system_worlds[usize::from(system)];
        let buys = |w: &u16| self.worlds[usize::from(*w)].target(g) > 0;
        let buyer = here
            .iter()
            .find(|w| **w == c.sell_at && buys(w))
            .or_else(|| {
                here.iter()
                    .filter(|w| buys(w))
                    .max_by_key(|w| self.worlds[usize::from(**w)].price[g])
            })
            .copied();
        let Some(w) = buyer else { return };
        let world = &mut self.worlds[usize::from(w)];
        let qty = u64::from(c.qty);
        let earned = market::sell_value(
            world.demand(g, &self.bases),
            world.stock[g],
            qty,
            &self.market,
        );
        world.stock[g] += qty;
        world.reprice(g, &self.bases, &self.market);
        self.traders[i].credits += earned;
        self.traders[i].unload(c.good, c.qty);
        self.stats.traded_today += qty;
    }

    fn plan(&mut self, i: usize, system: u16, hour: u64) {
        let here = &self.system_worlds[usize::from(system)];
        let local = local_markets(&self.worlds, here);
        let outlook = Outlook {
            here: system,
            day: self.day,
            local: &local,
            neighbours: &self.neighbours[usize::from(system)],
            routes: &self.routes,
            tuning: &self.trading,
            bulk_goods: self.bulk_goods,
            bases: &self.bases,
            market: &self.market,
        };
        let plan = self.traders[i].plan(&outlook);
        drop(local);
        let dest = match plan {
            Plan::Buy {
                world,
                good,
                qty,
                sell_at,
                system: to,
            } => {
                self.buy(i, (world, good, qty), sell_at);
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
        self.travel(i, system, dest, hour);
    }

    /// Buys up to `qty` of `good` at `world`, as much as the credits cover.
    fn buy(&mut self, i: usize, (w, good, qty): (u16, u8, u32), sell_at: u16) {
        let g = usize::from(good);
        let world = &mut self.worlds[usize::from(w)];
        let demand = world.demand(g, &self.bases);
        let credits = self.traders[i].credits;
        let mut qty = u64::from(qty);
        let mut cost = market::buy_cost(demand, world.stock[g], qty, &self.market);
        while cost > credits && qty > 0 {
            qty = qty * 9 / 10;
            cost = market::buy_cost(demand, world.stock[g], qty, &self.market);
        }
        if qty == 0 {
            return;
        }
        world.stock[g] -= qty;
        world.reprice(g, &self.bases, &self.market);
        let t = &mut self.traders[i];
        t.credits -= cost;
        t.load(good, u32::try_from(qty).unwrap_or(u32::MAX), cost, sell_at);
    }

    /// Sets off along the route to `dest`, or waits a dock period.
    fn travel(&mut self, i: usize, from: u16, dest: Option<u16>, hour: u64) {
        let path = dest.map(|d| self.routes.path(from, d)).unwrap_or_default();
        let Some((&to, rest)) = path.split_first() else {
            let until = hour + u64::from(self.trading.dock_hours.max(1));
            self.traders[i].place = Place::Docked {
                system: from,
                until,
            };
            return;
        };
        self.traders[i].place = Place::Travelling {
            from,
            to,
            depart: hour,
            arrive: hour + u64::from(self.routes.hours(from, to)),
            rest: rest.to_vec(),
        };
    }

    /// One economy day: every world produces and consumes; stats roll over.
    pub fn step_day(&mut self) {
        for w in &mut self.worlds {
            let r = &self.rates[usize::from(w.kind)];
            w.step_day(r, &self.market, &self.production);
        }
        for w in &mut self.worlds {
            w.reprice_all(&self.bases, &self.market);
        }
        if self.day.is_multiple_of(7) {
            for w in &mut self.worlds {
                w.last_week.clone_from(&w.price);
            }
        }
        self.count_shortages();
        let s = &mut self.stats;
        s.traded_yesterday = s.traded_today;
        s.peak_daily = s.peak_daily.max(s.traded_today);
        s.traded_today = 0;
        s.people = self.worlds.iter().map(|w| w.people).sum();
        self.day += 1;
    }

    fn count_shortages(&mut self) {
        let mut worlds = 0;
        for (i, w) in self.worlds.iter().enumerate() {
            let r = &self.rates[usize::from(w.kind)];
            let now: u32 = (0..w.stock.len())
                .filter(|&g| w.short_of(r, g, &self.market))
                .fold(0, |bits, g| bits | 1 << g);
            self.stats.shortages_started += u64::from((now & !self.short[i]).count_ones());
            self.short[i] = now;
            worlds += u32::from(now != 0);
        }
        self.stats.shortage_worlds = worlds;
    }

    /// Goods world `w` is short of, as a bitset by good index.
    #[must_use]
    pub fn shortages(&self, w: usize) -> u32 {
        self.short.get(w).copied().unwrap_or(0)
    }

    /// Today's price of every good at world `w`.
    #[must_use]
    pub fn prices(&self, w: usize) -> Vec<u32> {
        self.worlds[w].price.clone()
    }

    /// The rates for world `w`'s type.
    #[must_use]
    pub fn rates_of(&self, w: usize) -> &Rates {
        &self.rates[usize::from(self.worlds[w].kind)]
    }

    /// The system each world is in.
    #[must_use]
    pub fn world_system(&self, w: usize) -> u16 {
        self.world_system[w]
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.day));
        for w in &self.worlds {
            w.hash_into(h);
        }
        for t in &self.traders {
            t.hash_into(h);
        }
        let s = &self.stats;
        for v in [
            s.traded_today,
            s.traded_yesterday,
            s.peak_daily,
            s.shortages_started,
            s.people,
        ] {
            h.write_u64(v);
        }
        h.write_u64(u64::from(s.shortage_worlds));
    }
}

fn key(subsystem: u32, index: u64) -> StreamKey {
    StreamKey { subsystem, index }
}

/// Every galaxy world's economy, with a population drawn from its type's range.
fn populate(
    galaxy: &Galaxy,
    rates: &[Rates],
    m: &MarketTuning,
    rng: &mut RngStream,
) -> Vec<WorldEconomy> {
    galaxy
        .worlds
        .iter()
        .map(|w| {
            let r = &rates[usize::from(w.kind)];
            let people = u64::from(crate::galaxy::range(rng, r.population)) * 1000;
            WorldEconomy::new(w.kind, people, r, m)
        })
        .collect()
}

/// Borrowed views of the markets of the worlds in `here`.
fn local_markets<'a>(worlds: &'a [WorldEconomy], here: &[u16]) -> Vec<LocalMarket<'a>> {
    here.iter()
        .map(|&w| {
            let world = &worlds[usize::from(w)];
            LocalMarket {
                world: w,
                prices: &world.price,
                target: &world.target,
                stock: &world.stock,
                use_per_day: &world.use_per_day,
                needed: world.needed,
            }
        })
        .collect()
}

fn system_worlds(galaxy: &Galaxy) -> Vec<Vec<u16>> {
    let mut out = vec![Vec::new(); galaxy.systems.len()];
    for (i, w) in galaxy.worlds.iter().enumerate() {
        if let Ok(i) = u16::try_from(i) {
            out[usize::from(w.system)].push(i);
        }
    }
    out
}

#[cfg(test)]
mod tests;
