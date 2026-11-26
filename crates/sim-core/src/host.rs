//! Runs a `Sim` for a front end: commands in, snapshots and events out
//! (DESIGN.md §16, sim/UI boundary).
//!
//! Pure and single-threaded: the caller owns the thread and passes in elapsed
//! real time, so no system time enters `sim-core`. Speed only changes how many
//! hours run per real second, never the step size.

use crate::build_id::BuildId;
use crate::config::GenConfig;
use crate::event::{Event, EventId};
use crate::save::{self, SaveError};
use crate::seed::{self, SeedError};
use crate::sim::Sim;
use crate::time::Tick;

/// Real microseconds per game hour at x1 (1 game hour per real minute).
pub const MICROS_PER_HOUR_AT_X1: u64 = 60_000_000;

/// Time compression setting (DESIGN.md §5e).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    X1,
    X3,
    X10,
    /// As fast as the host's per-frame budget allows.
    FastForward,
}

impl Speed {
    /// Hours per real minute, or `None` for fast-forward.
    #[must_use]
    pub fn multiplier(self) -> Option<u64> {
        match self {
            Speed::X1 => Some(1),
            Speed::X3 => Some(3),
            Speed::X10 => Some(10),
            Speed::FastForward => None,
        }
    }
}

/// A request from the front end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    SetPaused(bool),
    SetSpeed(Speed),
    /// Start a new run from a seed string.
    NewGame(String),
    /// Replace the run with one loaded from save bytes.
    Load(Vec<u8>),
}

/// Why a command failed. The message is shown to the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    Seed(SeedError),
    Save(SaveError),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Seed(e) => e.fmt(f),
            HostError::Save(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for HostError {}

/// Immutable view of the run for the front end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub tick: Tick,
    pub day: u64,
    pub hour_of_day: u64,
    pub state_hash: u64,
    pub event_count: u64,
    pub paused: bool,
    pub speed: Speed,
    pub seed: String,
}

/// Owns the sim and its run controls.
#[derive(Debug)]
pub struct Host {
    sim: Sim,
    build: BuildId,
    paused: bool,
    speed: Speed,
    /// Real microseconds not yet spent on a whole hour.
    carry_micros: u64,
    /// First event the front end has not been sent.
    next_event: EventId,
}

impl Host {
    /// A paused host running a new sim from `config`.
    pub fn new(config: GenConfig, build: BuildId) -> Result<Self, HostError> {
        let sim = Sim::new(config).map_err(|e| HostError::Seed(SeedError::BadConfig(e)))?;
        Ok(Self::with_sim(sim, build))
    }

    fn with_sim(sim: Sim, build: BuildId) -> Self {
        Self {
            sim,
            build,
            paused: true,
            speed: Speed::X1,
            carry_micros: 0,
            next_event: EventId(0),
        }
    }

    /// The running sim (read-only).
    #[must_use]
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// Whether the run is paused.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Whether a fast-forward frame should run as many hours as its budget allows.
    #[must_use]
    pub fn is_fast_forward(&self) -> bool {
        !self.paused && self.speed == Speed::FastForward
    }

    /// Applies one command.
    pub fn apply(&mut self, command: Command) -> Result<(), HostError> {
        match command {
            Command::SetPaused(paused) => self.paused = paused,
            Command::SetSpeed(speed) => self.speed = speed,
            Command::NewGame(seed_string) => {
                let config = seed::decode(&seed_string, &self.build).map_err(HostError::Seed)?;
                let sim = Sim::new(config).map_err(|e| HostError::Seed(SeedError::BadConfig(e)))?;
                self.replace_sim(sim);
            }
            Command::Load(bytes) => {
                let sim = save::decode(&bytes, &self.build).map_err(HostError::Save)?;
                self.replace_sim(sim);
            }
        }
        if self.paused {
            self.carry_micros = 0;
        }
        Ok(())
    }

    fn replace_sim(&mut self, sim: Sim) {
        let build = self.build.clone();
        *self = Self::with_sim(sim, build);
    }

    /// Save-file bytes for the current run.
    pub fn save(&self) -> Result<Vec<u8>, HostError> {
        save::encode(&self.sim, &self.build).map_err(HostError::Save)
    }

    /// Runs the hours that `elapsed_micros` of real time buys at the current
    /// fixed speed. Does nothing when paused or fast-forwarding. Returns hours run.
    pub fn advance(&mut self, elapsed_micros: u64) -> u64 {
        let Some(multiplier) = self.speed.multiplier() else {
            return 0;
        };
        if self.paused {
            return 0;
        }
        let per_hour = MICROS_PER_HOUR_AT_X1 / multiplier;
        let total = self.carry_micros.saturating_add(elapsed_micros);
        let hours = total / per_hour;
        self.carry_micros = total % per_hour;
        self.sim.step_hours(hours);
        hours
    }

    /// Runs exactly `hours` hours (fast-forward batches and tools).
    pub fn run_hours(&mut self, hours: u64) {
        self.sim.step_hours(hours);
    }

    /// Fraction of the next hour already elapsed at fixed speed, in `0..1000`,
    /// for smooth clock display between steps.
    #[must_use]
    pub fn hour_progress_permille(&self) -> u64 {
        match self.speed.multiplier() {
            Some(m) if !self.paused => self.carry_micros * 1000 / (MICROS_PER_HOUR_AT_X1 / m),
            _ => 0,
        }
    }

    /// An immutable snapshot of the run.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let tick = self.sim.clock();
        Snapshot {
            tick,
            day: tick.day(),
            hour_of_day: tick.hour_of_day(),
            state_hash: self.sim.state_hash(),
            event_count: self.sim.log().len(),
            paused: self.paused,
            speed: self.speed,
            seed: seed::encode(self.sim.config(), &self.build),
        }
    }

    /// Events logged since the last call, oldest first.
    pub fn take_new_events(&mut self) -> Vec<Event> {
        let events = self.sim.log().since(self.next_event).to_vec();
        self.next_event = EventId(self.sim.log().len());
        events
    }
}

#[cfg(test)]
mod tests;
