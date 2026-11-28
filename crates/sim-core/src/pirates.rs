//! Pirates (DESIGN.md §7b pirates; Stage 8c basics). A few innate cells,
//! each with a haven on an independent world in unclaimed space. A cell
//! lies in wait in a system near its haven and raids trade ships leaving
//! it; it fences the loot at its haven (the goods go on that market), pays
//! its ships' upkeep from the takings, buys more ships when rich and loses
//! them when it cannot pay. Clans, tolls and factions hunting them come in
//! Stage 8d.
//!
//! Pirate ships are counted, not stepped: nothing fights them yet. When
//! they do, each materialises from its class like a fleet ship.

use serde::{Deserialize, Serialize};
use sim_beliefs::rng::{RngStream, StreamKey};
use sim_data::Content;
use sim_data::fleets::PirateTuning;

use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::INDEPENDENT;
use crate::hash::StateHasher;

/// Never reuse or renumber.
const SUBSYSTEM_PIRATES: u32 = 10;

/// One pirate cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub id: u16,
    /// Its haven world, and that world's system.
    pub haven: u16,
    pub haven_system: u16,
    /// Where it lies in wait, and until which day.
    pub system: u16,
    pub move_day: u32,
    pub ships: u32,
    pub credits: u64,
    /// Days in a row it could not pay its ships.
    pub hungry_days: u32,
    /// Systems within reach of its haven (public geography, fixed).
    grounds: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pirates {
    pub tuning: PirateTuning,
    ships_max: u32,
    starve_days: u32,
    /// One ship's price: its class's build goods at base prices.
    pub ship_price: u64,
    pub cells: Vec<Cell>,
    /// Cells formed so far, and the day the last one formed.
    formed: u32,
    last_formed: u32,
    rng: RngStream,
}

impl Pirates {
    /// No cells yet (they form on the first day); `bases` are the goods'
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
            ships_max: content.fleets.tuning.ships_max,
            starve_days: content.fleets.tuning.starve_days,
            ship_price,
            cells: Vec::new(),
            formed: 0,
            last_formed: 0,
            rng: RngStream::derive(
                seed,
                StreamKey {
                    subsystem: SUBSYSTEM_PIRATES,
                    index: 0,
                },
            ),
        }
    }

    /// Pirate ships in all cells.
    #[must_use]
    pub fn ships(&self) -> u32 {
        self.cells.iter().map(|c| c.ships).sum()
    }

    /// The hour's raids: each trade ship that left a system where a cell
    /// lies in wait may be raided.
    pub fn raid_hour(&mut self, economy: &mut Economy, hour: u64, events: &mut Vec<EventKind>) {
        if self.cells.is_empty() {
            return;
        }
        for k in 0..economy.departures.len() {
            let (i, from) = economy.departures[k];
            let Some(c) = self.cells.iter().position(|c| c.system == from) else {
                continue;
            };
            if economy.traders[i].hold.is_empty()
                || self.rng.below(100) >= u64::from(self.tuning.raid_chance_pct)
            {
                continue;
            }
            let value = self.raid(c, (i, hour), economy);
            events.push(EventKind::TraderRaided {
                cell: self.cells[c].id,
                trader: u32::try_from(i).unwrap_or(u32::MAX),
                system: from,
                value,
            });
        }
    }

    /// Cell `c` raids trader `i`: the loot goes on the haven's market and
    /// the cell is paid its fence share. Returns the loot's value there.
    fn raid(&mut self, c: usize, (i, hour): (usize, u64), economy: &mut Economy) -> u64 {
        let t = &self.tuning;
        let cell = &mut self.cells[c];
        let today = economy.day;
        let trader = &mut economy.traders[i];
        let taken = trader.raided(
            t.raid_take_pct,
            (cell.system, hour),
            (today, today + t.avoid_days),
        );
        let haven = &mut economy.worlds[usize::from(cell.haven)];
        let mut value = 0;
        for (g, units) in taken {
            let g = usize::from(g);
            haven.stock[g] += u64::from(units);
            value += u64::from(units) * u64::from(haven.price[g]);
        }
        cell.credits += value * u64::from(t.fence_pct) / 100;
        value
    }

    /// The day: new cells form, each pays its upkeep, buys or loses ships
    /// and moves on when its wait is over; cells with no ships are gone.
    pub fn day(&mut self, economy: &Economy, control: &[u8], events: &mut Vec<EventKind>) {
        self.form(economy, control, events);
        let today = economy.day;
        for c in 0..self.cells.len() {
            self.upkeep(c);
            let cell = &mut self.cells[c];
            if today >= cell.move_day {
                cell.system =
                    sim_ai::pirate::choose_target(cell.haven_system, &cell.grounds, &mut self.rng);
                cell.move_day = today + self.tuning.stay_days;
            }
        }
        for cell in self.cells.iter().filter(|c| c.ships == 0) {
            events.push(EventKind::PirateCellGone { cell: cell.id });
        }
        self.cells.retain(|c| c.ships > 0);
    }

    /// Cell `c` pays its ships (or goes hungry and loses one every
    /// `starve_days`), then buys a ship if it has twice the price spare.
    fn upkeep(&mut self, c: usize) {
        let cell = &mut self.cells[c];
        let cost = u64::from(cell.ships) * self.tuning.upkeep_per_ship;
        if cell.credits >= cost {
            cell.credits -= cost;
            cell.hungry_days = 0;
        } else {
            cell.credits = 0;
            cell.hungry_days += 1;
            if cell.hungry_days.is_multiple_of(self.starve_days.max(1)) {
                cell.ships = cell.ships.saturating_sub(1);
            }
        }
        if cell.credits > 2 * self.ship_price && cell.ships < self.ships_max {
            cell.credits -= self.ship_price;
            cell.ships += 1;
        }
    }

    /// Forms the starting cells on the first day, then one at a time,
    /// `respawn_days` apart, while fewer than `cells` remain.
    fn form(&mut self, economy: &Economy, control: &[u8], events: &mut Vec<EventKind>) {
        let (cells, respawn) = (self.tuning.cells, self.tuning.respawn_days);
        let today = economy.day;
        while self.cells.len() < cells as usize
            && (self.formed < cells || today >= self.last_formed + respawn)
        {
            let Some(cell) = self.new_cell(economy, control) else {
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

    /// A new cell with a haven on an independent world in a system no
    /// faction holds any world in and no other cell uses (else any
    /// independent world in such a system), if there is one.
    fn new_cell(&mut self, economy: &Economy, control: &[u8]) -> Option<Cell> {
        let haven = self.find_haven(economy, control)?;
        let haven_system = economy.world_systems()[usize::from(haven)];
        let systems = economy.system_count();
        let grounds = sim_ai::pirate::hunting_grounds(
            haven_system,
            self.tuning.raid_reach_hours,
            economy.routes(),
            systems,
        );
        Some(Cell {
            id: u16::try_from(self.formed).unwrap_or(u16::MAX),
            haven,
            haven_system,
            system: haven_system,
            move_day: economy.day,
            ships: self.tuning.start_ships,
            credits: self.ship_price,
            hungry_days: 0,
            grounds,
        })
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

    /// Writes nothing until a cell has formed (a run shorter than a day,
    /// like the ship golden test, keeps its hash).
    pub fn hash_into(&self, h: &mut StateHasher) {
        if self.formed == 0 {
            return;
        }
        h.write_u64(u64::from(self.formed) << 32 | u64::from(self.last_formed));
        for c in &self.cells {
            h.write_u64(u64::from(c.id) << 48 | u64::from(c.haven) << 32 | u64::from(c.system));
            h.write_u64(u64::from(c.ships) << 32 | u64::from(c.hungry_days));
            h.write_u64(c.credits);
            h.write_u64(u64::from(c.move_day));
        }
    }
}

#[cfg(test)]
mod tests;
