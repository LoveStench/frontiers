//! Stage 1 toy world: drifters on a grid. Exercises random streams, the
//! event log, the hourly and daily cadences and one `libm` value.
//! Replaced by the real galaxy from Stage 5.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::GenConfig;
use crate::event::{EventKind, EventLog};
use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};
use crate::time::Tick;

/// Stream subsystem tags. Never reuse or renumber.
const SUBSYSTEM_PLACEMENT: u32 = 1;
const SUBSYSTEM_DRIFTER: u32 = 2;

/// One wandering point with its own random stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drifter {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    rng: RngStream,
}

/// The toy world state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToyWorld {
    grid: i32,
    drifters: Vec<Drifter>,
    days: u64,
    /// Daily `libm` value, stored as an integer so the hash is exact.
    pulse: i64,
}

impl ToyWorld {
    /// Places drifters from the config's seed. The config must be valid.
    #[must_use]
    pub fn generate(config: &GenConfig) -> Self {
        let grid = i32::from(config.grid);
        let mut placement = RngStream::derive(config.seed, key(SUBSYSTEM_PLACEMENT, 0));
        let drifters = (0..u32::from(config.drifters))
            .map(|id| Drifter {
                id,
                x: coord(placement.below(u64::from(config.grid))),
                y: coord(placement.below(u64::from(config.grid))),
                rng: RngStream::derive(config.seed, key(SUBSYSTEM_DRIFTER, u64::from(id))),
            })
            .collect();
        Self {
            grid,
            drifters,
            days: 0,
            pulse: 0,
        }
    }

    /// The drifters, in ID order.
    #[must_use]
    pub fn drifters(&self) -> &[Drifter] {
        &self.drifters
    }

    /// Days stepped so far.
    #[must_use]
    pub fn days(&self) -> u64 {
        self.days
    }

    /// One strategic hour: every drifter moves, then meetings are logged.
    pub fn step_hour(&mut self, now: Tick, log: &mut EventLog) {
        let border = self.grid / 2;
        for d in &mut self.drifters {
            let old_x = d.x;
            let (dx, dy) = direction(d.rng.below(5));
            d.x = (d.x + dx).clamp(0, self.grid - 1);
            d.y = (d.y + dy).clamp(0, self.grid - 1);
            if (old_x < border) != (d.x < border) {
                let eastward = d.x >= border;
                log.push(
                    now,
                    EventKind::BorderCrossed {
                        drifter: d.id,
                        eastward,
                    },
                );
            }
        }
        self.log_meetings(now, log);
    }

    fn log_meetings(&self, now: Tick, log: &mut EventLog) {
        let mut cells: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        for d in &self.drifters {
            cells.entry((d.x, d.y)).or_default().push(d.id);
        }
        for ids in cells.values().filter(|ids| ids.len() >= 2) {
            log.push(
                now,
                EventKind::DriftersMet {
                    a: ids[0],
                    b: ids[1],
                },
            );
        }
    }

    /// One economy day: updates the daily pulse through `libm`.
    pub fn step_day(&mut self) {
        self.days += 1;
        let wave = libm::sin(day_as_f64(self.days) * 0.1) * 1000.0;
        // |wave| <= 1000, so the cast cannot truncate.
        #[allow(clippy::cast_possible_truncation)]
        let pulse = libm::round(wave) as i64;
        self.pulse = pulse;
    }

    /// Feeds the world into a state hash, in a fixed order.
    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_i64(i64::from(self.grid));
        h.write_u64(self.days);
        h.write_i64(self.pulse);
        for d in &self.drifters {
            h.write_u64(u64::from(d.id));
            h.write_i64(i64::from(d.x));
            h.write_i64(i64::from(d.y));
            d.rng.hash_into(h);
        }
    }
}

fn key(subsystem: u32, index: u64) -> StreamKey {
    StreamKey { subsystem, index }
}

/// Grid coordinate from a value below the grid size (at most 1024).
fn coord(value: u64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Day counts stay far below 2^53, so the conversion is exact.
#[allow(clippy::cast_precision_loss)]
fn day_as_f64(days: u64) -> f64 {
    days as f64
}

/// Maps a roll in `0..5` to a step: stay, east, west, south, north.
fn direction(roll: u64) -> (i32, i32) {
    match roll {
        1 => (1, 0),
        2 => (-1, 0),
        3 => (0, 1),
        4 => (0, -1),
        _ => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> ToyWorld {
        ToyWorld::generate(&GenConfig::with_seed(3))
    }

    #[test]
    fn toy_generate_places_all_drifters_on_grid() {
        let w = world();
        assert_eq!(w.drifters().len(), 48);
        assert!(
            w.drifters()
                .iter()
                .all(|d| (0..64).contains(&d.x) && (0..64).contains(&d.y))
        );
    }

    #[test]
    fn toy_generate_same_seed_same_world() {
        assert_eq!(world(), world());
    }

    #[test]
    fn toy_step_hour_keeps_drifters_on_grid() {
        let mut w = ToyWorld::generate(&GenConfig {
            seed: 5,
            drifters: 64,
            grid: 4,
        });
        let mut log = EventLog::default();
        for _ in 0..500 {
            w.step_hour(Tick::ZERO, &mut log);
        }
        assert!(
            w.drifters()
                .iter()
                .all(|d| (0..4).contains(&d.x) && (0..4).contains(&d.y))
        );
    }

    #[test]
    fn toy_crowded_grid_logs_meetings() {
        let mut w = ToyWorld::generate(&GenConfig {
            seed: 5,
            drifters: 64,
            grid: 4,
        });
        let mut log = EventLog::default();
        w.step_hour(Tick::ZERO, &mut log);
        assert!(
            log.since(crate::event::EventId(0))
                .iter()
                .any(|e| matches!(e.kind, EventKind::DriftersMet { .. }))
        );
    }

    #[test]
    fn toy_step_day_counts_and_sets_pulse() {
        let mut w = world();
        w.step_day();
        assert_eq!(w.days(), 1);
        assert_eq!(w.pulse, 100); // round(sin(0.1) * 1000) = round(99.83)
    }

    #[test]
    fn toy_direction_covers_stay_and_four_moves() {
        let steps: Vec<_> = (0..5).map(direction).collect();
        assert_eq!(steps, vec![(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]);
    }
}
