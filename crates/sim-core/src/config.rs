//! Generation config: everything (besides version and content) that a seed encodes.

use serde::{Deserialize, Serialize};

/// Smallest and largest allowed values, so a seed can never describe a broken galaxy.
pub const DRIFTERS_RANGE: std::ops::RangeInclusive<u16> = 1..=1024;
/// Grid side length range for the toy sim.
pub const GRID_RANGE: std::ops::RangeInclusive<u16> = 4..=1024;

/// Generation config for a new run. Stage 1: the toy sim's parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenConfig {
    /// Root of every random stream in the run.
    pub seed: u64,
    /// Number of toy drifters.
    pub drifters: u16,
    /// Side length of the toy grid.
    pub grid: u16,
}

/// Why a config was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    DriftersOutOfRange(u16),
    GridOutOfRange(u16),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::DriftersOutOfRange(n) => write!(
                f,
                "drifter count {n} is outside {}..={}",
                DRIFTERS_RANGE.start(),
                DRIFTERS_RANGE.end()
            ),
            ConfigError::GridOutOfRange(n) => write!(
                f,
                "grid size {n} is outside {}..={}",
                GRID_RANGE.start(),
                GRID_RANGE.end()
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

impl GenConfig {
    /// The default toy config for a given seed.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        Self {
            seed,
            drifters: 48,
            grid: 64,
        }
    }

    /// Checks every field is in range.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !DRIFTERS_RANGE.contains(&self.drifters) {
            return Err(ConfigError::DriftersOutOfRange(self.drifters));
        }
        if !GRID_RANGE.contains(&self.grid) {
            return Err(ConfigError::GridOutOfRange(self.grid));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gen_config_default_is_valid() {
        assert_eq!(GenConfig::with_seed(1).validate(), Ok(()));
    }

    #[test]
    fn gen_config_zero_drifters_is_refused() {
        let c = GenConfig {
            drifters: 0,
            ..GenConfig::with_seed(1)
        };
        assert_eq!(c.validate(), Err(ConfigError::DriftersOutOfRange(0)));
    }

    #[test]
    fn gen_config_huge_grid_is_refused() {
        let c = GenConfig {
            grid: u16::MAX,
            ..GenConfig::with_seed(1)
        };
        assert_eq!(c.validate(), Err(ConfigError::GridOutOfRange(u16::MAX)));
    }

    #[test]
    fn gen_config_edges_are_accepted() {
        let c = GenConfig {
            seed: u64::MAX,
            drifters: *DRIFTERS_RANGE.end(),
            grid: *GRID_RANGE.start(),
        };
        assert_eq!(c.validate(), Ok(()));
    }
}
