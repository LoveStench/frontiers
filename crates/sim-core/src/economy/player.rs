//! The player's trader (DESIGN.md §5b-4): a regular trader, piloted by
//! commands, docked at the starter region's capital with that region
//! charted. Nothing else about it differs from an NPC trader.

use super::chart::Chart;
use super::trader::{Pilot, Place, Trader};
use super::{Economy, SUBSYSTEM_TRADER, key};
use crate::galaxy::{Galaxy, RegionRole};
use crate::rng::RngStream;

impl Economy {
    /// Adds the player's trader after the NPCs (so their streams and
    /// placement are untouched) and records which one it is.
    pub(super) fn add_player(&mut self, galaxy: &Galaxy, seed: u64) {
        let start = starter_region(galaxy);
        let system = start.map_or(0, |r| galaxy.regions[usize::from(r)].capital);
        let mut chart = Chart::none(galaxy.systems.len());
        chart.add(system);
        for (s, sys) in galaxy.systems.iter().enumerate() {
            if sys.region.is_some() && sys.region == start {
                chart.add(u16::try_from(s).unwrap_or(u16::MAX));
            }
        }
        let id = self.traders.len();
        let crew = self.new_crew(id, system);
        let world = self.port(system);
        self.traders.push(Trader {
            pilot: Pilot::Commands,
            bulk: false,
            place: Place::Docked {
                system,
                world,
                until: u64::MAX,
            },
            hold: Vec::new(),
            credits: u64::from(self.trading.start_credits),
            memory: Vec::new(),
            memory_cap: self.player_memory,
            avoid: Vec::new(),
            last_raid: None,
            hire: None,
            chart,
            rng: RngStream::derive(seed, key(SUBSYSTEM_TRADER, id as u64)),
            crew,
            alignment: [0, 0],
            refused: Vec::new(),
            told: Vec::new(),
            job: None,
            heard_boards: Vec::new(),
        });
        self.player = Some(id);
    }
}

fn starter_region(galaxy: &Galaxy) -> Option<u16> {
    galaxy
        .regions
        .iter()
        .position(|r| r.role == RegionRole::Starter)
        .and_then(|r| u16::try_from(r).ok())
}
