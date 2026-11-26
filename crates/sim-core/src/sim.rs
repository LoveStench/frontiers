//! The simulation root: clock, world, truth log and the ship bubble.
//! Stepped only by the host.
//!
//! One clock (DESIGN.md §16): with no bubble the sim jumps a whole hour per
//! step; with a bubble open it steps one tick (1/20 s) at a time, and the
//! hourly and daily steps still run when the clock crosses their boundaries.

use serde::{Deserialize, Serialize};

use crate::config::{ConfigError, GenConfig};
use crate::event::{EventKind, EventLog};
use crate::hash::StateHasher;
use crate::ship::{Ship, ShipCommand, ShipCommandError};
use crate::time::{TICKS_PER_HOUR, Tick};
use crate::toy::ToyWorld;

/// The whole simulated state of a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sim {
    config: GenConfig,
    clock: Tick,
    world: ToyWorld,
    log: EventLog,
    /// The ship running in full fidelity, if any (the player's bubble).
    bubble: Option<Ship>,
}

impl Sim {
    /// Generates a new run from a config.
    pub fn new(config: GenConfig) -> Result<Self, ConfigError> {
        config.validate()?;
        Ok(Self {
            config,
            clock: Tick::ZERO,
            world: ToyWorld::generate(&config),
            log: EventLog::default(),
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

    /// The toy world (read-only).
    #[must_use]
    pub fn world(&self) -> &ToyWorld {
        &self.world
    }

    /// The bubble ship, if one is open.
    #[must_use]
    pub fn bubble(&self) -> Option<&Ship> {
        self.bubble.as_ref()
    }

    /// Opens a bubble around `ship`, replacing any open one.
    pub fn open_bubble(&mut self, ship: Ship) {
        self.bubble = Some(ship);
        self.log.push(self.clock, EventKind::BubbleOpened);
    }

    /// Closes the bubble, if one is open.
    pub fn close_bubble(&mut self) {
        if self.bubble.take().is_some() {
            self.log.push(self.clock, EventKind::BubbleClosed);
        }
    }

    /// Applies a command to the bubble ship.
    pub fn apply_ship(&mut self, command: &ShipCommand) -> Result<(), ShipCommandError> {
        let ship = self
            .bubble
            .as_mut()
            .ok_or(ShipCommandError::BadValue("No ship is open."))?;
        let mut events = Vec::new();
        let result = ship.apply(command, &mut events);
        for kind in events {
            self.log.push(self.clock, kind);
        }
        result
    }

    /// Advances one tick (1/20 game second).
    pub fn step_tick(&mut self) {
        self.clock = Tick(self.clock.0.saturating_add(1));
        if let Some(ship) = &mut self.bubble {
            let mut events = Vec::new();
            ship.step(&mut events);
            for kind in events {
                self.log.push(self.clock, kind);
            }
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

    fn strategic_step(&mut self) {
        self.world.step_hour(self.clock, &mut self.log);
        if self.clock.is_day_boundary() {
            self.world.step_day();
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
        h.write_u64(u64::from(self.config.drifters));
        h.write_u64(u64::from(self.config.grid));
        h.write_u64(self.clock.0);
        self.world.hash_into(&mut h);
        self.log.hash_into(&mut h);
        // Written only when open, so runs without a bubble keep their hash.
        if let Some(ship) = &self.bubble {
            h.write_u64(0x5B1B);
            ship.hash_into(&mut h);
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests;
