//! The galaxy economy (DESIGN.md §5b): every world's people, industries and
//! market, and the NPC trade ships that carry goods between them along the
//! lanes. Worlds step daily; traders step hourly. Money and stock are whole
//! numbers (§16). No world or trader reads another's state except through
//! the trader's own sightings (beliefs only, §16 item 3).

pub use sim_beliefs::{chart, market};
mod hire;
mod jobs;
mod losses;
mod meetings;
pub mod orders;
mod planning;
mod player;
pub mod player_view;
mod routes;
pub mod trader;
pub mod trading;
pub mod view;
pub mod world;

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::economy::{MarketTuning, ProductionTuning, TraderTuning};

use crate::contracts::Contracts;
use crate::crews::Crews;
use crate::event::EventKind;
use crate::galaxy::Galaxy;
use crate::hash::StateHasher;
use crate::reputation::Reputation;
use crate::rng::{RngStream, StreamKey};
use chart::Chart;
pub use hire::{Delivery, Hire};
pub use routes::{Routes, routes_of};
use trader::{LocalMarket, Pilot, Place, Trader};
use trading::TradeNote;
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
    /// The hub world type (where ships arrive when no planet is chosen).
    hub_kind: Option<u8>,
    /// Goods bulk freighters carry (common tier), as a bitset.
    bulk_goods: u32,
    system_worlds: Vec<Vec<u16>>,
    neighbours: Vec<Vec<u16>>,
    /// Lanes out of each system: (other end, hours).
    lanes: Vec<Vec<(u16, u32)>>,
    /// Latest trades at each system, oldest first.
    pub recent: Vec<Vec<TradeNote>>,
    /// The trader the player commands, if any.
    pub player: Option<usize>,
    player_memory: u32,
    /// Days a raided trader remembers pirates at a system (pirate tuning).
    #[serde(default)]
    pub raid_memory_days: u32,
    /// Truth events (shortages, command-piloted traders' actions), drained
    /// into the log by the sim.
    #[serde(skip)]
    pub(crate) events: Vec<EventKind>,
    /// Traders that docked this hour, with the system:
    /// the sim hands their news to any faction hub there.
    #[serde(skip)]
    pub(crate) arrivals: Vec<(usize, u16)>,
    /// Traders that set out along a lane since the sim's raids last read
    /// the list (they clear it), as (trader, from, to): pirates on that
    /// lane may stop them. Includes departures ordered between hours.
    #[serde(skip)]
    pub(crate) departures: Vec<(usize, u16, u16)>,
    /// War goods hired freighters delivered, for the supply day to pay.
    #[serde(default)]
    pub(crate) deliveries: Vec<Delivery>,
    /// Contract rewards and bonds going back to factions (by index), for
    /// the sim to return to their treasuries.
    #[serde(skip)]
    pub(crate) refunds: Vec<(u8, u64)>,
    /// Work out the hour's plans on several threads. Results are identical
    /// either way (plans read only start-of-phase state); the headless
    /// sweep leaves it off because it already runs a sim per core.
    #[serde(skip)]
    pub parallel: bool,
    /// What factions and worlds think of every crew (DESIGN.md §5c).
    pub reputation: Reputation,
    /// Every world's contract board and the stranded crews (§6b).
    pub contracts: Contracts,
    /// Every crew's record and its opinions of the ships it has met.
    pub crews: Crews,
    /// The id the next new crew gets.
    pub(crate) next_crew: u32,
    /// Traders docked at each world (a cache, not state).
    #[serde(skip)]
    pub(crate) docked: meetings::DockIndex,
}

impl Economy {
    /// Populates every world and places the traders.
    #[must_use]
    pub fn new(galaxy: &Galaxy, content: &Content, seed: u64) -> Self {
        let e = &content.economy;
        let (rates, worlds, mut rng) = first_worlds(galaxy, content, seed);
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
            routes: routes_of(galaxy),
            world_system: galaxy.worlds.iter().map(|w| w.system).collect(),
            hub_kind: hub_kind(galaxy),
            bulk_goods: common_goods(content),
            system_worlds: system_worlds(galaxy),
            neighbours: neighbours(galaxy),
            lanes: lanes_out(galaxy),
            recent: vec![Vec::new(); galaxy.systems.len()],
            player: None,
            player_memory: e.tuning.player.memory,
            raid_memory_days: content.fleets.pirates.avoid_days,
            events: Vec::new(),
            arrivals: Vec::new(),
            departures: Vec::new(),
            deliveries: Vec::new(),
            refunds: Vec::new(),
            parallel: false,
            reputation: Reputation::of_content(content, galaxy.worlds.len(), seed),
            contracts: Contracts::of_content(content, seed),
            crews: Crews::of_content(content, seed),
            docked: meetings::DockIndex::default(),
            next_crew: 0,
        };
        economy.reprice_all();
        economy.place_traders(galaxy, seed, &mut rng);
        economy
    }

    /// Every world's prices from its stock, and the people counted.
    fn reprice_all(&mut self) {
        for w in &mut self.worlds {
            w.reprice_all(&self.bases, &self.market);
        }
        self.stats.people = self.worlds.iter().map(|w| w.people).sum();
    }

    /// Places the NPC traders, then the player's.
    fn place_traders(&mut self, galaxy: &Galaxy, seed: u64, rng: &mut RngStream) {
        let systems = galaxy.systems.len();
        let count = systems * self.trading.per_ten_systems as usize / 10;
        for id in 0..count {
            let system = u16::try_from(crate::galaxy::index(rng, systems)).unwrap_or(0);
            let until = rng.below(u64::from(self.trading.dock_hours) + 1);
            let world = self.port(system);
            let mut t = Trader {
                pilot: Pilot::Planner,
                bulk: rng.below(100) < u64::from(self.trading.bulk_pct),
                place: Place::Docked {
                    system,
                    world,
                    until,
                },
                hold: Vec::new(),
                credits: u64::from(self.trading.start_credits),
                memory: Vec::new(),
                memory_cap: self.trading.memory,
                avoid: Vec::new(),
                last_raid: None,
                hire: None,
                chart: Chart::all(systems),
                rng: RngStream::derive(seed, key(SUBSYSTEM_TRADER, id as u64)),
                crew: self.new_crew(self.traders.len(), system),
                alignment: [0, 0],
                refused: Vec::new(),
                told: Vec::new(),
                job: None,
                heard_boards: Vec::new(),
            };
            let here = &self.system_worlds[usize::from(system)];
            t.observe(
                system,
                0,
                &local_markets(&self.worlds, &self.short, here),
                self.trading.memory,
            );
            self.traders.push(t);
        }
        self.add_player(galaxy, seed);
    }

    /// A new crew's id, for trader slot `slot`, its record founded today
    /// at `home`.
    pub(crate) fn new_crew(&mut self, slot: usize, home: u16) -> u32 {
        let id = self.next_crew;
        self.next_crew += 1;
        let slot = u32::try_from(slot).unwrap_or(u32::MAX);
        self.crews.found(id, (slot, home), self.day);
        id
    }

    /// Trader `i` did a deed tagged `tag` in space today: its alignment
    /// moves, and it tells of it at the next world it docks at.
    pub fn tell(&mut self, i: usize, tag: u8) {
        let day = self.day;
        let t = &mut self.traders[i];
        self.reputation.align(&mut t.alignment, tag);
        t.told.push((tag, day));
    }

    /// The worlds of `system`.
    #[must_use]
    pub fn worlds_of(&self, system: u16) -> &[u16] {
        self.system_worlds
            .get(usize::from(system))
            .map_or(&[][..], Vec::as_slice)
    }

    /// The markets at a system, as a docked trader sees them.
    #[must_use]
    pub fn local(&self, system: u16) -> Vec<LocalMarket<'_>> {
        let here = self
            .system_worlds
            .get(usize::from(system))
            .map_or(&[][..], Vec::as_slice);
        local_markets(&self.worlds, &self.short, here)
    }

    /// One strategic hour: every trader moves, docks or plans.
    pub fn step_hour(&mut self, hour: u64) {
        self.step_moves(hour);
        self.step_plans(hour);
    }

    /// Phase 1 of the hour: every trader under way moves on, in index
    /// order; those reaching the end of their route dock (and planners sell).
    pub(crate) fn step_moves(&mut self, hour: u64) {
        self.arrivals.clear();
        for i in 0..self.traders.len() {
            if let Place::Travelling {
                to,
                arrive,
                rest,
                land,
                ..
            } = &self.traders[i].place
                && hour >= *arrive
            {
                let (at, land) = (*to, *land);
                if rest.is_empty() {
                    self.dock(i, at, land, hour);
                } else {
                    self.next_hop(i, at, hour);
                }
            }
        }
    }

    /// Passes through `at` (charting it) onto the next lane of the route.
    fn next_hop(&mut self, i: usize, at: u16, hour: u64) {
        let Place::Travelling { rest, land, .. } = &mut self.traders[i].place else {
            return;
        };
        let land = *land;
        let next = rest.remove(0);
        let rest = std::mem::take(rest);
        let hours = self.lane_hours(at, next);
        self.departures.push((i, at, next));
        let t = &mut self.traders[i];
        t.chart.add(at);
        t.place = Place::Travelling {
            from: at,
            to: next,
            depart: hour,
            arrive: hour + u64::from(hours),
            rest,
            land,
        };
    }

    /// One economy day: every world produces and consumes; stats roll over.
    pub fn step_day(&mut self) {
        let (rates, market, production, bases) =
            (&self.rates, &self.market, &self.production, &self.bases);
        // Each world's day depends only on itself, so on the planning pool
        // when parallel; identical results either way.
        let one = |w: &mut WorldEconomy| {
            w.step_day(&rates[usize::from(w.kind)], market, production);
            w.reprice_all(bases, market);
        };
        match planning::pool().filter(|_| self.parallel) {
            Some(pool) => pool.install(|| {
                use rayon::prelude::*;
                self.worlds.par_iter_mut().for_each(one);
            }),
            None => self.worlds.iter_mut().for_each(one),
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
        self.crews.daily(self.day);
        self.day += 1;
    }

    /// Works out each world's shortages for the day and logs every shortage
    /// that began or ended (truth events; news of them travels by sightings).
    fn count_shortages(&mut self) {
        let mut worlds = 0;
        for (i, w) in self.worlds.iter().enumerate() {
            let r = &self.rates[usize::from(w.kind)];
            let now: u32 = (0..w.stock.len())
                .filter(|&g| w.short_of(r, g, &self.market))
                .fold(0, |bits, g| bits | 1 << g);
            let was = self.short[i];
            self.stats.shortages_started += u64::from((now & !was).count_ones());
            log_shortage_changes(&mut self.events, i, was, now);
            self.short[i] = now;
            worlds += u32::from(now != 0);
        }
        self.stats.shortage_worlds = worlds;
    }

    /// Whether each world's people are dying of hunger or thirst (food and
    /// water met below the population's decline line), by world index.
    #[must_use]
    pub fn hungry_worlds(&self) -> Vec<bool> {
        let line = self.production.met_for_decline_pct;
        self.worlds.iter().map(|w| w.fed_pct < line).collect()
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

    /// The system of every world, by world index (public geography).
    #[must_use]
    pub fn system_count(&self) -> usize {
        self.system_worlds.len()
    }

    /// Each world's system, by world index.
    #[must_use]
    pub fn world_systems(&self) -> &[u16] {
        &self.world_system
    }

    /// Sets the outside order for good `g` at world `w` (a shipyard's
    /// outstanding needs) and reprices it.
    pub fn set_order(&mut self, w: usize, g: usize, units: u64) {
        let world = &mut self.worlds[w];
        world.set_order(g, units);
        world.reprice(g, &self.bases, &self.market);
    }

    /// Each good's base price (public knowledge).
    #[must_use]
    pub fn bases(&self) -> &[u32] {
        &self.bases
    }

    /// Travel times between systems (public geography).
    #[must_use]
    pub fn routes(&self) -> &Routes {
        &self.routes
    }

    /// Hours along the quickest lanes from system `a` to `b` (`NO_ROUTE`
    /// if none). For tools; planners use the routes their charts allow.
    #[must_use]
    pub fn route_hours(&self, a: u16, b: u16) -> u32 {
        self.routes.hours(a, b)
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.day));
        for list in &self.recent {
            for n in list {
                h.write_u64(n.hour);
                h.write_u64(u64::from(n.trader) << 32 | u64::from(n.qty));
                h.write_u64(u64::from(n.world) << 32 | u64::from(n.good) << 1 | u64::from(n.sold));
                h.write_u64(u64::from(n.price_before) << 32 | u64::from(n.price_after));
            }
        }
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
        h.write_u64(u64::from(self.next_crew));
        self.reputation.hash_into(h);
        self.contracts.hash_into(h);
        self.crews.hash_into(h);
    }
}

/// Each world type's rates, every world populated, and the economy's RNG
/// stream after populating them.
fn first_worlds(
    galaxy: &Galaxy,
    content: &Content,
    seed: u64,
) -> (Vec<Rates>, Vec<WorldEconomy>, RngStream) {
    let e = &content.economy;
    let rates = Rates::for_types(&galaxy.world_types, e);
    let mut rng = RngStream::derive(seed, key(SUBSYSTEM_ECONOMY, 0));
    let worlds = populate(galaxy, &rates, &e.tuning.market, &mut rng);
    (rates, worlds, rng)
}

/// The hub world type's index, if the galaxy has one.
fn hub_kind(galaxy: &Galaxy) -> Option<u8> {
    let k = galaxy
        .world_types
        .iter()
        .position(|t| t == sim_data::galaxy::HUB_TYPE);
    k.and_then(|k| u8::try_from(k).ok())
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

/// Borrowed views of the markets of the worlds in `here`, as anyone docked
/// there sees them (`short` is each world's shortage bitset).
fn local_markets<'a>(
    worlds: &'a [WorldEconomy],
    short: &[u32],
    here: &[u16],
) -> Vec<LocalMarket<'a>> {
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
                people: world.people,
                short: short.get(usize::from(w)).copied().unwrap_or(0),
                met_pct: world.met_pct,
                influence: &world.influence,
                forces: &world.forces,
                board: [0; crate::contracts::KINDS],
            }
        })
        .collect()
}

/// Logs a `ShortageBegan` or `ShortageEnded` for each good whose bit
/// differs between `was` and `now` at world `w`.
fn log_shortage_changes(events: &mut Vec<EventKind>, w: usize, was: u32, now: u32) {
    let world = u16::try_from(w).unwrap_or(u16::MAX);
    for g in (0..32u8).filter(|g| (was ^ now) >> g & 1 == 1) {
        events.push(if now >> g & 1 == 1 {
            EventKind::ShortageBegan { world, good: g }
        } else {
            EventKind::ShortageEnded { world, good: g }
        });
    }
}

/// Goods of the common tier (what bulk freighters carry), as a bitset.
fn common_goods(content: &Content) -> u32 {
    content
        .economy
        .goods
        .values()
        .enumerate()
        .filter(|(_, g)| g.tier == "common")
        .fold(0, |bits, (n, _)| bits | 1 << n)
}

fn neighbours(galaxy: &Galaxy) -> Vec<Vec<u16>> {
    lanes_out(galaxy)
        .iter()
        .map(|l| l.iter().map(|(o, _)| *o).collect())
        .collect()
}

/// Lanes out of each system: (other end, hours).
fn lanes_out(galaxy: &Galaxy) -> Vec<Vec<(u16, u32)>> {
    (0..galaxy.systems.len())
        .filter_map(|s| u16::try_from(s).ok())
        .map(|s| galaxy.lanes_of(s).collect())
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
