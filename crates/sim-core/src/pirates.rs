//! Pirates (DESIGN.md §7b pirates; Stages 8c and 8e; physical pirates,
//! Draft 70). A clan is one or more ships with a haven on an independent
//! world in unclaimed space. It works one system near its haven at a time,
//! flying there along the lanes, and splits into packs, each on a lane out
//! of it (`packs`). A pack stops ships using its lane: by its temperament
//! the clan demands a toll (`toll`) or attacks, and the crew pays, runs,
//! dumps cargo and runs, or surrenders (`escape`). It fences loot at its
//! haven (the goods go on that market), pays its ships' upkeep from the
//! takings, buys more ships when rich and loses them when it cannot pay.
//! It goes back to ground that paid and tries new ground now and then.
//! Clans fight on contact and winners absorb losers; factions' fleets fight
//! them and sack their havens (`fight`).
//!
//! Every pirate ship is a full `Ship`, like a fleet's (one state, two
//! steppers, §16 item 2).

use serde::{Deserialize, Serialize};
use sim_beliefs::rng::{RngStream, StreamKey};
use sim_data::Content;
use sim_data::fleets::{PirateTuning, TemperDef};

use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::INDEPENDENT;
use crate::fleets::{FleetShip, Military};
use crate::hash::StateHasher;
use sim_beliefs::routes::NO_ROUTE;

pub use toll::Demand;

mod escape;
pub mod fight;
mod packs;
mod toll;

/// Never reuse or renumber.
const SUBSYSTEM_PIRATES: u32 = 10;

/// A trader's refusals as a clan remembers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub trader: u32,
    pub count: u32,
    /// The day of the last refusal (they fade from then).
    pub last: u32,
}

/// A pack: some of a clan's ships on one lane out of the system it works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    /// The neighbour the lane leads to.
    pub lane: u16,
    pub ships: u32,
    /// Busy with a ship it stopped until this hour.
    pub busy_until: u64,
}

/// One pirate clan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub id: u16,
    /// Its temperament (index in `PirateTuning::tempers`).
    pub temper: u8,
    /// The beaten faction its ships served, if any (§7b fates).
    pub origin: Option<u8>,
    /// The faction it holds a grudge against (it prefers that home region).
    pub against: Option<u8>,
    /// Its haven world, and that world's system.
    pub haven: u16,
    pub haven_system: u16,
    /// The system it works (on its way there until hour `hunting_from`),
    /// and the day it weighs moving on.
    pub system: u16,
    pub hunting_from: u64,
    pub move_day: u32,
    /// Credits taken since it last weighed moving on, and since it came
    /// here on day `stay_from`.
    pub takings: u64,
    pub stay_takings: u64,
    pub stay_from: u32,
    pub ships: Vec<FleetShip>,
    pub credits: u64,
    /// Days in a row it could not pay its ships.
    pub hungry_days: u32,
    /// Who has refused its tolls.
    pub refusals: Vec<Refusal>,
    pub packs: Vec<Pack>,
    /// Traders that paid it, safe from it until an hour: (trader, hour).
    pub passes: Vec<(u32, u64)>,
    /// Ships it saw use each lane out of `system` this stay: (neighbour,
    /// ships).
    pub seen: Vec<(u16, u32)>,
    /// What its last stays paid a day: (system, credits), oldest first.
    pub ledger: Vec<(u16, u64)>,
    /// Systems within reach of its haven (public geography).
    grounds: Vec<u16>,
}

impl Cell {
    /// How many ships it has.
    #[must_use]
    pub fn size(&self) -> u32 {
        u32::try_from(self.ships.len()).unwrap_or(u32::MAX)
    }

    /// A clan of `ships` with no haven yet (see `settle`).
    fn new(id: u16, temper: u8, (origin, against): (Option<u8>, Option<u8>)) -> Self {
        Self {
            id,
            temper,
            origin,
            against,
            haven: 0,
            haven_system: 0,
            system: 0,
            hunting_from: 0,
            move_day: 0,
            takings: 0,
            stay_takings: 0,
            stay_from: 0,
            ships: Vec::new(),
            credits: 0,
            hungry_days: 0,
            refusals: Vec::new(),
            packs: Vec::new(),
            passes: Vec::new(),
            seen: Vec::new(),
            ledger: Vec::new(),
            grounds: Vec::new(),
        }
    }

    /// Takes in `credits` from a ship it stopped.
    fn take(&mut self, credits: u64) {
        self.credits += credits;
        self.takings += credits;
        self.stay_takings += credits;
    }

    /// Sets off for `system` at `hour`, arriving `hours` later: a new stay.
    fn go(&mut self, system: u16, hour: u64, hours: u32) {
        self.system = system;
        self.hunting_from = hour + u64::from(hours);
        self.stay_from = u32::try_from(self.hunting_from / 24).unwrap_or(u32::MAX);
        self.takings = 0;
        self.stay_takings = 0;
        self.seen.clear();
        self.packs.clear();
    }

    /// Writes down what this stay paid a day, keeping the last `most`.
    fn remember_stay(&mut self, today: u32, most: u32) {
        let days = u64::from(today.saturating_sub(self.stay_from).max(1));
        let system = self.system;
        self.ledger.retain(|l| l.0 != system);
        self.ledger.push((system, self.stay_takings / days));
        let most = usize::try_from(most).unwrap_or(usize::MAX);
        if self.ledger.len() > most {
            self.ledger.remove(0);
        }
    }

    fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(
            u64::from(self.id) << 48 | u64::from(self.haven) << 32 | u64::from(self.system),
        );
        let origin = u64::from(self.origin.unwrap_or(u8::MAX));
        h.write_u64(origin << 40 | u64::from(self.temper) << 32 | u64::from(self.hungry_days));
        h.write_u64(self.credits);
        h.write_u64(u64::from(self.move_day) << 32 | u64::from(self.stay_from));
        h.write_u64(self.takings);
        h.write_u64(self.stay_takings);
        h.write_u64(self.hunting_from);
        for r in &self.refusals {
            h.write_u64(u64::from(r.trader) << 32 | u64::from(r.count));
            h.write_u64(u64::from(r.last));
        }
        for p in &self.packs {
            h.write_u64(u64::from(p.lane) << 32 | u64::from(p.ships));
            h.write_u64(p.busy_until);
        }
        for &(t, until) in &self.passes {
            h.write_u64(u64::from(t));
            h.write_u64(until);
        }
        for &(lane, n) in &self.seen {
            h.write_u64(u64::from(lane) << 32 | u64::from(n));
        }
        for &(s, paid) in &self.ledger {
            h.write_u64(u64::from(s));
            h.write_u64(paid);
        }
        for s in &self.ships {
            h.write_u64(u64::from(s.class));
            s.ship.hash_into(h);
        }
    }
}

/// A remnant clan to be formed from a beaten faction.
pub struct Remnant {
    pub origin: u8,
    pub against: Option<u8>,
    /// Its temperament's id.
    pub temper: String,
    pub ships: Vec<FleetShip>,
    pub credits: u64,
}

/// What the pirates' day reads besides its own state.
pub struct Ground<'a> {
    pub economy: &'a Economy,
    pub control: &'a [u8],
    /// The faction whose home region each system is in (public geography).
    pub homes: &'a [Option<u8>],
    pub factions: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pirates {
    pub tuning: PirateTuning,
    starve_days: u32,
    /// One ship's price: its class's build goods at base prices.
    pub ship_price: u64,
    pub cells: Vec<Cell>,
    /// Clans formed so far, and the day the last one formed.
    formed: u32,
    last_formed: u32,
    /// A toll demand waiting for a commanded trader's answer.
    pub demand: Option<Demand>,
    /// Duels fought so far (each gets its own random stream).
    duels: u64,
    seed: u64,
    rng: RngStream,
}

impl Pirates {
    /// No clans yet (they form on the first day); `bases` are the goods'
    /// base prices in content order.
    #[must_use]
    pub fn new(content: &Content, seed: u64, bases: &[u32]) -> Self {
        let t = &content.fleets.pirates;
        let goods: Vec<&String> = content.economy.goods.keys().collect();
        let ship_price = content.fleets.classes.get(&t.class).map_or(0, |c| {
            c.build
                .iter()
                .filter_map(|(g, n)| {
                    let i = goods.iter().position(|k| *k == g)?;
                    Some(u64::from(*n) * u64::from(bases.get(i).copied().unwrap_or(0)))
                })
                .sum()
        });
        Self {
            tuning: t.clone(),
            starve_days: content.fleets.tuning.starve_days,
            ship_price,
            cells: Vec::new(),
            formed: 0,
            last_formed: 0,
            demand: None,
            duels: 0,
            seed,
            rng: RngStream::derive(
                seed,
                StreamKey {
                    subsystem: SUBSYSTEM_PIRATES,
                    index: 0,
                },
            ),
        }
    }

    /// Pirate ships in all clans.
    #[must_use]
    pub fn ships(&self) -> u32 {
        self.cells.iter().map(Cell::size).sum()
    }

    /// Clan `c`'s temperament.
    #[must_use]
    pub fn temper(&self, c: usize) -> Option<&TemperDef> {
        self.tuning.tempers.get(usize::from(self.cells[c].temper))
    }

    /// Clan `id`'s name (names repeat once every one is used).
    #[must_use]
    pub fn clan_name(&self, id: u16) -> &str {
        let n = self.tuning.names.len().max(1);
        self.tuning
            .names
            .get(usize::from(id) % n)
            .map_or("Pirate", String::as_str)
    }

    /// The class pirate ships are (index in `Military::classes`).
    fn class(&self, m: &Military) -> u16 {
        let i = m.class_ids.iter().position(|c| *c == self.tuning.class);
        i.and_then(|i| u16::try_from(i).ok()).unwrap_or(0)
    }

    /// The day: new clans form, each pays its upkeep, buys or loses ships
    /// and moves on when its wait is over; clans that meet fight; clans
    /// with no ships are gone; the rest spread their packs over the lanes.
    pub fn day(&mut self, g: &Ground, m: &mut Military, events: &mut Vec<EventKind>) {
        self.form(g, m, events);
        let today = g.economy.day;
        for c in 0..self.cells.len() {
            self.upkeep(c, m, today);
            if today >= self.cells[c].move_day && !self.stays(c, today) {
                self.move_on(c, g, today);
            }
        }
        self.meet(g, m, events);
        self.bury(events);
        let hour = u64::from(today) * 24;
        for c in 0..self.cells.len() {
            self.cells[c].passes.retain(|p| p.1 > hour);
            self.deploy(c, g.economy);
        }
    }

    /// Clan `c` waits on where it is if its takings there paid its ships
    /// twice over.
    fn stays(&mut self, c: usize, today: u32) -> bool {
        let stay = u64::from(self.tuning.stay_days);
        let cell = &mut self.cells[c];
        let cost = u64::from(cell.size()) * self.tuning.upkeep_per_ship * stay;
        let pays = cell.takings >= 2 * cost && cost > 0;
        if pays {
            cell.move_day = today + self.tuning.stay_days;
        }
        cell.takings = 0;
        pays
    }

    /// Clan `c` writes down what its stay paid and flies on: back to the
    /// ground that paid best, or now and then somewhere new.
    fn move_on(&mut self, c: usize, g: &Ground, today: u32) {
        let packs = self.tuning.packs;
        let cell = &mut self.cells[c];
        cell.remember_stay(today, packs.ledger_max);
        let hated: Vec<u16> = cell
            .grounds
            .iter()
            .copied()
            .filter(|&s| {
                let home = g.homes.get(usize::from(s)).copied().flatten();
                home.is_some() && home == cell.against
            })
            .collect();
        let next = sim_ai::pirate::ground::choose_ground(
            cell.haven_system,
            (&cell.grounds, &hated),
            &cell.ledger,
            packs.explore_pct,
            &mut self.rng,
        );
        let hours = g.economy.routes().hours(cell.system, next);
        let hours = if hours == NO_ROUTE { 0 } else { hours };
        cell.go(next, u64::from(today) * 24, hours);
        cell.move_day = cell.stay_from + self.tuning.stay_days;
    }

    /// Removes clans with no ships left.
    fn bury(&mut self, events: &mut Vec<EventKind>) {
        for cell in self.cells.iter().filter(|c| c.ships.is_empty()) {
            events.push(EventKind::PirateCellGone { cell: cell.id });
        }
        self.cells.retain(|c| !c.ships.is_empty());
    }

    /// Clan `c` pays its ships (or goes hungry and loses one every
    /// `starve_days`), then buys a ship if it has twice the price spare
    /// and its takings here would pay the bigger clan's upkeep twice over
    /// (so it grows only as far as its prey carries it).
    fn upkeep(&mut self, c: usize, m: &mut Military, today: u32) {
        let class = self.class(m);
        let grows = self.takings_carry(c, today, self.cells[c].size() + 1);
        let cell = &mut self.cells[c];
        let cost = u64::from(cell.size()) * self.tuning.upkeep_per_ship;
        if cell.credits >= cost {
            cell.credits -= cost;
            cell.hungry_days = 0;
        } else {
            cell.credits = 0;
            cell.hungry_days += 1;
            if cell.hungry_days.is_multiple_of(self.starve_days.max(1)) {
                cell.ships.pop();
            }
        }
        if grows
            && cell.credits > 2 * self.ship_price
            && cell.size() < self.tuning.ships_max
            && let Some(ship) = m.new_ship(class)
        {
            cell.credits -= self.ship_price;
            cell.ships.push(ship);
        }
    }

    /// Whether clan `c`'s takings a day this stay (over at least
    /// `stay_days`) pay `ships` ships' upkeep twice over.
    fn takings_carry(&self, c: usize, today: u32, ships: u32) -> bool {
        let cell = &self.cells[c];
        let days = today
            .saturating_sub(cell.stay_from)
            .max(self.tuning.stay_days);
        let daily = cell.stay_takings / u64::from(days.max(1));
        daily >= 2 * u64::from(ships) * self.tuning.upkeep_per_ship
    }

    /// Forms the starting clans on the first day, then one at a time,
    /// `respawn_days` apart, while fewer than `cells` remain.
    fn form(&mut self, g: &Ground, m: &mut Military, events: &mut Vec<EventKind>) {
        let (cells, respawn) = (self.tuning.cells, self.tuning.respawn_days);
        let today = g.economy.day;
        while self.innate() < cells as usize
            && (self.formed < cells || today >= self.last_formed + respawn)
        {
            let Some(cell) = self.new_cell(g, m) else {
                return;
            };
            events.push(EventKind::PirateCellFormed {
                cell: cell.id,
                haven: cell.haven,
            });
            self.cells.push(cell);
            self.formed += 1;
            self.last_formed = today;
        }
    }

    /// Clans that are not a beaten faction's remnants.
    fn innate(&self) -> usize {
        self.cells.iter().filter(|c| c.origin.is_none()).count()
    }

    /// Forms a remnant clan of a beaten faction (with fresh ships if none
    /// are left to it); false if there is no haven for it.
    pub fn remnant(
        &mut self,
        r: Remnant,
        (economy, control): (&Economy, &[u8]),
        m: &mut Military,
    ) -> bool {
        let Some(haven) = self.find_haven(economy, control) else {
            return false;
        };
        let class = self.class(m);
        let mut ships = r.ships;
        if ships.is_empty() {
            ships.extend((0..self.tuning.start_ships).filter_map(|_| m.new_ship(class)));
        }
        let temper = self.tuning.tempers.iter().position(|t| t.id == r.temper);
        let id = u16::try_from(self.formed).unwrap_or(u16::MAX);
        let temper = temper.and_then(|t| u8::try_from(t).ok()).unwrap_or(0);
        let mut cell = Cell::new(id, temper, (Some(r.origin), r.against));
        cell.ships = ships;
        cell.credits = r.credits.max(self.ship_price);
        settle(&mut cell, haven, self.tuning.raid_reach_hours, economy);
        self.formed += 1;
        self.cells.push(cell);
        true
    }

    /// A new clan with a haven on an independent world in a system no
    /// faction holds any world in and no other clan uses (else any
    /// independent world in such a system), if there is one. Temperaments
    /// and grudges go round in turn, so the first clans differ.
    fn new_cell(&mut self, g: &Ground, m: &mut Military) -> Option<Cell> {
        let haven = self.find_haven(g.economy, g.control)?;
        let class = self.class(m);
        let ships = (0..self.tuning.start_ships)
            .filter_map(|_| m.new_ship(class))
            .collect();
        let turn = |n: usize| usize::try_from(self.formed).unwrap_or(0) % n.max(1);
        let temper = u8::try_from(turn(self.tuning.tempers.len())).unwrap_or(0);
        let against = (g.factions > 0)
            .then(|| u8::try_from(turn(usize::from(g.factions))).ok())
            .flatten();
        let id = u16::try_from(self.formed).unwrap_or(u16::MAX);
        let mut cell = Cell::new(id, temper, (None, against));
        cell.ships = ships;
        cell.credits = self.ship_price;
        settle(&mut cell, haven, self.tuning.raid_reach_hours, g.economy);
        Some(cell)
    }

    /// A random haven world (see `new_cell`).
    fn find_haven(&mut self, economy: &Economy, control: &[u8]) -> Option<u16> {
        let systems = economy.world_systems();
        let held =
            |s: u16| (0..control.len()).any(|x| systems[x] == s && control[x] != INDEPENDENT);
        let used = |s: u16| self.cells.iter().any(|c| c.haven_system == s);
        let free: Vec<usize> = (0..control.len())
            .filter(|&x| control[x] == INDEPENDENT && !used(systems[x]))
            .collect();
        let wild: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&x| !held(systems[x]))
            .collect();
        let pool = if wild.is_empty() { &free } else { &wild };
        let i = usize::try_from(self.rng.below(pool.len() as u64)).ok()?;
        pool.get(i).and_then(|&x| u16::try_from(x).ok())
    }

    /// Writes nothing until a clan has formed (a run shorter than a day,
    /// like the ship golden test, keeps its hash).
    pub fn hash_into(&self, h: &mut StateHasher) {
        if self.formed == 0 {
            return;
        }
        h.write_u64(u64::from(self.formed) << 32 | u64::from(self.last_formed));
        h.write_u64(self.duels);
        h.write_u64(self.demand.as_ref().map_or(u64::MAX, |d| d.toll));
        for c in &self.cells {
            c.hash_into(h);
        }
    }
}

/// Puts goods on the market at `haven`; returns their value there.
fn fence(haven: u16, taken: &[(u8, u32)], economy: &mut Economy) -> u64 {
    let world = &mut economy.worlds[usize::from(haven)];
    let mut value = 0;
    for &(g, units) in taken {
        let g = usize::from(g);
        world.stock[g] += u64::from(units);
        value += u64::from(units) * u64::from(world.price[g]);
    }
    value
}

/// Makes `haven` the clan's haven (it starts working its system at once)
/// and works out its hunting grounds.
fn settle(cell: &mut Cell, haven: u16, reach: u32, economy: &Economy) {
    let system = economy.world_systems()[usize::from(haven)];
    cell.haven = haven;
    cell.haven_system = system;
    cell.go(system, u64::from(economy.day) * 24, 0);
    cell.move_day = economy.day;
    cell.grounds =
        sim_ai::pirate::hunting_grounds(system, reach, economy.routes(), economy.system_count());
}

#[cfg(test)]
mod tests;
