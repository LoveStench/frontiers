//! Generation config: everything (besides version and content) that a seed encodes.

use serde::{Deserialize, Serialize};

/// Smallest and largest allowed values, so a seed can never describe a broken
/// galaxy. Below 60 systems the galaxy is too small for §5e's 5-day trips
/// between region capitals; `headless-runner gen-sweep` checks the range.
pub const SYSTEMS_RANGE: std::ops::RangeInclusive<u16> = 60..=120;
/// Region count range (§14b: 5–6 regions).
pub const REGIONS_RANGE: std::ops::RangeInclusive<u8> = 5..=6;

/// Generation config for a new run (DESIGN.md §14b). Tuning lives in
/// `data/galaxy/`; the seed carries only these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenConfig {
    /// Root of every random stream in the run.
    pub seed: u64,
    /// Star systems in the galaxy.
    pub systems: u16,
    /// Regions (three major-power homes, a starter region and independents).
    pub regions: u8,
}

/// Why a config was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    SystemsOutOfRange(u16),
    RegionsOutOfRange(u8),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::SystemsOutOfRange(n) => write!(
                f,
                "system count {n} is outside {}..={}",
                SYSTEMS_RANGE.start(),
                SYSTEMS_RANGE.end()
            ),
            ConfigError::RegionsOutOfRange(n) => write!(
                f,
                "region count {n} is outside {}..={}",
                REGIONS_RANGE.start(),
                REGIONS_RANGE.end()
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

impl GenConfig {
    /// The default galaxy (§5: ~60 systems; §14b: 6 regions) for a seed.
    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        Self {
            seed,
            systems: 60,
            regions: 6,
        }
    }

    /// Checks every field is in range.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !SYSTEMS_RANGE.contains(&self.systems) {
            return Err(ConfigError::SystemsOutOfRange(self.systems));
        }
        if !REGIONS_RANGE.contains(&self.regions) {
            return Err(ConfigError::RegionsOutOfRange(self.regions));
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
    fn gen_config_59_systems_is_refused() {
        let c = GenConfig {
            systems: 59,
            ..GenConfig::with_seed(1)
        };
        assert_eq!(c.validate(), Err(ConfigError::SystemsOutOfRange(59)));
    }

    #[test]
    fn gen_config_huge_system_count_is_refused() {
        let c = GenConfig {
            systems: u16::MAX,
            ..GenConfig::with_seed(1)
        };
        assert_eq!(c.validate(), Err(ConfigError::SystemsOutOfRange(u16::MAX)));
    }

    #[test]
    fn gen_config_four_regions_is_refused() {
        let c = GenConfig {
            regions: 4,
            ..GenConfig::with_seed(1)
        };
        assert_eq!(c.validate(), Err(ConfigError::RegionsOutOfRange(4)));
    }

    #[test]
    fn gen_config_edges_are_accepted() {
        for (systems, regions) in [(60, 5), (120, 6)] {
            let c = GenConfig {
                seed: u64::MAX,
                systems,
                regions,
            };
            assert_eq!(c.validate(), Ok(()));
        }
    }
}
