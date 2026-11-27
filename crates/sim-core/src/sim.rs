//! The simulation root: clock, world, truth log and the ship bubble.
//! Stepped only by the host.
//!
//! One clock (DESIGN.md §16): with no bubble the sim jumps a whole hour per
//! step; with a bubble open it steps one tick (1/20 s) at a time, and the
//! economy's hourly (traders) and daily (worlds) steps run when the clock
//! crosses their boundaries.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sim_data::Content;

use crate::boarding::OfficerInput;
use crate::bubble::Bubble;
use crate::combat::CombatCommand;
use crate::config::{ConfigError, GenConfig};
use crate::economy::Economy;
use crate::economy::orders::{Order, OrderError};
use crate::event::{EventKind, EventLog};
use crate::galaxy::Galaxy;
use crate::hash::StateHasher;
use crate::ship::{Ship, ShipCommand, ShipCommandError};
use crate::time::{TICKS_PER_HOUR, Tick};

/// The whole simulated state of a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sim {
    config: GenConfig,
    clock: Tick,
    /// Shared so snapshots can hand it to the UI without copying.
    galaxy: Arc<Galaxy>,
    economy: Economy,
    log: EventLog,
    /// The ship running in full fidelity, if any (the player's bubble).
    bubble: Option<Bubble>,
}

impl Sim {
    /// Generates a new run from a config and the content's galaxy data.
    pub fn new(config: GenConfig, content: &Content) -> Result<Self, ConfigError> {
        config.validate()?;
        let galaxy = Galaxy::generate(&config, content);
        let economy = Economy::new(&galaxy, content, config.seed);
        let mut log = EventLog::default();
        log.push(
            Tick::ZERO,
            EventKind::GalaxyGenerated {
                systems: config.systems,
                attempts: galaxy.attempts,
            },
        );
        Ok(Self {
            config,
            clock: Tick::ZERO,
            galaxy: Arc::new(galaxy),
            economy,
            log,
            bubble: None,
        })
    }

    /// The config this run was generated from.
    #[must_use]
    pub fn config(&self) -> &GenConfig {
        &self.config
    }

    /// Current game time.
    #[must_use]
    pub fn clock(&self) -> Tick {
        self.clock
    }

    /// The truth log.
    #[must_use]
    pub fn log(&self) -> &EventLog {
        &self.log
    }

    /// The galaxy (read-only).
    #[must_use]
    pub fn galaxy(&self) -> &Galaxy {
        &self.galaxy
    }

    /// The economy (read-only).
    #[must_use]
    pub fn economy(&self) -> &Economy {
        &self.economy
    }

    /// The galaxy, shared (cheap to clone).
    #[must_use]
    pub fn galaxy_shared(&self) -> Arc<Galaxy> {
        Arc::clone(&self.galaxy)
    }

    /// The bubble, if one is open.
    #[must_use]
    pub fn bubble(&self) -> Option<&Bubble> {
        self.bubble.as_ref()
    }

    /// Ship `index` in the bubble, if any.
    #[must_use]
    pub fn ship(&self, index: usize) -> Option<&Ship> {
        self.bubble.as_ref().and_then(|b| b.ships.get(index))
    }

    /// Opens a bubble around one ship, replacing any open one.
    pub fn open_bubble(&mut self, ship: Ship) {
        self.open(Bubble::new(vec![ship], None));
    }

    /// Opens a bubble, replacing any open one.
    pub fn open(&mut self, bubble: Bubble) {
        self.bubble = Some(bubble);
        self.log.push(self.clock, EventKind::BubbleOpened);
    }

    /// Closes the bubble, if one is open.
    pub fn close_bubble(&mut self) {
        if self.bubble.take().is_some() {
            self.log.push(self.clock, EventKind::BubbleClosed);
        }
    }

    fn bubble_mut(&mut self) -> Result<&mut Bubble, ShipCommandError> {
        self.bubble
            .as_mut()
            .ok_or(ShipCommandError::BadValue("No ship is open."))
    }

    fn log_all(&mut self, events: Vec<EventKind>) {
        for kind in events {
            self.log.push(self.clock, kind);
        }
    }

    /// Applies a command to bubble ship `index`.
    pub fn apply_ship(
        &mut self,
        index: usize,
        command: &ShipCommand,
    ) -> Result<(), ShipCommandError> {
        let ship = self
            .bubble_mut()?
            .ships
            .get_mut(index)
            .ok_or(ShipCommandError::NoSuch {
                what: "ship",
                index,
            })?;
        let mut events = Vec::new();
        let result = ship.apply(command, &mut events);
        self.log_all(events);
        result
    }

    /// Makes the hour's trader plans on several threads (or not). Results
    /// are identical either way; see `economy::planning`.
    pub fn set_parallel_planning(&mut self, on: bool) {
        self.economy.parallel = on;
    }

    /// Carries out a trade order for the player's trader, at the current
    /// game hour (outside a bubble the clock rests on an hour boundary).
    pub fn apply_trade(&mut self, order: Order) -> Result<(), OrderError> {
        let player = self.economy.player.ok_or(OrderError::NotCommanded)?;
        let hour = self.clock.0 / TICKS_PER_HOUR;
        let result = self.economy.order(player, order, hour);
        self.drain_economy_events();
        result
    }

    fn drain_economy_events(&mut self) {
        let events = std::mem::take(&mut self.economy.events);
        self.log_all(events);
    }

    /// Changes a side's combat orders.
    pub fn apply_combat(&mut self, side: usize, command: CombatCommand) -> Result<(), String> {
        let bubble = self.bubble.as_mut().ok_or("No ship is open.")?;
        bubble
            .combat
            .as_mut()
            .ok_or("There is no fight in progress.")?
            .command(side, command)
    }

    /// Switches the bubble between full fidelity and abstract stepping.
    pub fn set_abstract(&mut self, abstract_mode: bool) -> Result<(), ShipCommandError> {
        let mut events = Vec::new();
        self.bubble_mut()?.set_abstract(abstract_mode, &mut events);
        self.log_all(events);
        Ok(())
    }

    /// Hands the boarding officer the player's latest input.
    pub fn set_boarding_input(&mut self, input: OfficerInput) -> Result<(), ShipCommandError> {
        if self.bubble_mut()?.set_boarding_input(input) {
            Ok(())
        } else {
            Err(ShipCommandError::BadValue("No boarding is in progress."))
        }
    }

    /// Advances one tick (1/20 s). While a boarding is open galaxy time is
    /// stopped: only the bubble's ship time moves.
    pub fn step_tick(&mut self) {
        if let Some(bubble) = self.bubble.as_mut().filter(|b| b.stops_galaxy()) {
            let mut events = Vec::new();
            bubble.tick(&mut events);
            self.log_all(events);
            return;
        }
        self.clock = Tick(self.clock.0.saturating_add(1));
        if let Some(bubble) = &mut self.bubble {
            let mut events = Vec::new();
            bubble.tick(&mut events);
            self.log_all(events);
        }
        if self.clock.is_hour_boundary() {
            self.strategic_step();
        }
    }

    /// Advances `ticks` ticks.
    pub fn step_ticks(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step_tick();
        }
    }

    /// Advances one strategic hour: a single jump with no bubble, otherwise
    /// every tick of the hour.
    pub fn step_hour(&mut self) {
        if self.bubble.is_some() {
            self.step_ticks(TICKS_PER_HOUR - self.clock.0 % TICKS_PER_HOUR);
        } else {
            self.clock = Tick((self.clock.0 / TICKS_PER_HOUR + 1).saturating_mul(TICKS_PER_HOUR));
            self.strategic_step();
        }
    }

    /// The hourly step (traders), and the daily step (worlds) at midnight.
    fn strategic_step(&mut self) {
        self.economy.step_hour(self.clock.0 / TICKS_PER_HOUR);
        self.drain_economy_events();
        if self.clock.is_day_boundary() {
            self.economy.step_day();
        }
    }

    /// Advances `hours` strategic hours.
    pub fn step_hours(&mut self, hours: u64) {
        for _ in 0..hours {
            self.step_hour();
        }
    }

    /// Portable hash of the full state (the golden-hash tests compare this).
    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.write_u64(self.config.seed);
        h.write_u64(u64::from(self.config.systems));
        h.write_u64(u64::from(self.config.regions));
        h.write_u64(self.clock.0);
        self.galaxy.hash_into(&mut h);
        self.economy.hash_into(&mut h);
        self.log.hash_into(&mut h);
        // Written only when open, so runs without a bubble keep their hash.
        if let Some(bubble) = &self.bubble {
            h.write_u64(0x5B1B);
            bubble.hash_into(&mut h);
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests;
