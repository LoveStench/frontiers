//! The simulation root: clock, world and truth log. Stepped only by the host.

use serde::{Deserialize, Serialize};

use crate::config::{ConfigError, GenConfig};
use crate::event::EventLog;
use crate::hash::StateHasher;
use crate::time::Tick;
use crate::toy::ToyWorld;

/// The whole simulated state of a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sim {
    config: GenConfig,
    clock: Tick,
    world: ToyWorld,
    log: EventLog,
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

    /// Advances one strategic hour; runs the daily step on day boundaries.
    pub fn step_hour(&mut self) {
        self.clock = self.clock.plus_hour();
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

    /// Portable hash of the full state (the golden-hash test compares this).
    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.write_u64(self.config.seed);
        h.write_u64(u64::from(self.config.drifters));
        h.write_u64(u64::from(self.config.grid));
        h.write_u64(self.clock.0);
        self.world.hash_into(&mut h);
        self.log.hash_into(&mut h);
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{HOURS_PER_DAY, TICKS_PER_HOUR};

    fn sim(seed: u64) -> Sim {
        Sim::new(GenConfig::with_seed(seed)).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn sim_new_invalid_config_is_refused() {
        let config = GenConfig {
            drifters: 0,
            ..GenConfig::with_seed(1)
        };
        assert!(Sim::new(config).is_err());
    }

    #[test]
    fn sim_step_hour_advances_clock_one_hour() {
        let mut s = sim(1);
        s.step_hour();
        assert_eq!(s.clock(), Tick(TICKS_PER_HOUR));
    }

    #[test]
    fn sim_daily_step_runs_once_per_day() {
        let mut s = sim(1);
        s.step_hours(HOURS_PER_DAY * 2 + 5);
        assert_eq!(s.world().days(), 2);
    }

    #[test]
    fn sim_same_seed_same_hash_after_steps() {
        let (mut a, mut b) = (sim(9), sim(9));
        a.step_hours(500);
        b.step_hours(500);
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn sim_different_seed_different_hash() {
        let (mut a, mut b) = (sim(9), sim(10));
        a.step_hours(10);
        b.step_hours(10);
        assert_ne!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn sim_zero_hours_changes_nothing() {
        let mut s = sim(4);
        let before = s.state_hash();
        s.step_hours(0);
        assert_eq!(s.state_hash(), before);
    }
}
