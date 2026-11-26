//! The time model (DESIGN.md §16): one integer clock in ship-sim steps.
//!
//! A tick is 1/20 of a game second. Strategic steps jump a whole game hour;
//! the economy steps every game day; the ship sim (from Stage 2) steps one tick.

use serde::{Deserialize, Serialize};

/// Ship-sim steps per game second (fixed 20 Hz).
pub const TICKS_PER_SECOND: u64 = 20;
/// Ticks in one game hour, the strategic step.
pub const TICKS_PER_HOUR: u64 = TICKS_PER_SECOND * 60 * 60;
/// Game hours per game day, the economy step.
pub const HOURS_PER_DAY: u64 = 24;
/// Game days per game year (no leap years).
pub const DAYS_PER_YEAR: u64 = 365;
/// Game hours per game year.
pub const HOURS_PER_YEAR: u64 = HOURS_PER_DAY * DAYS_PER_YEAR;

/// A point in game time, counted in ticks since the start of the run.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Tick(pub u64);

impl Tick {
    /// The start of the run.
    pub const ZERO: Tick = Tick(0);

    /// Whole game hours elapsed.
    #[must_use]
    pub fn hours(self) -> u64 {
        self.0 / TICKS_PER_HOUR
    }

    /// Whole game days elapsed.
    #[must_use]
    pub fn day(self) -> u64 {
        self.hours() / HOURS_PER_DAY
    }

    /// Hour within the current day, `0..24`.
    #[must_use]
    pub fn hour_of_day(self) -> u64 {
        self.hours() % HOURS_PER_DAY
    }

    /// Whether this tick falls exactly on an hour boundary.
    #[must_use]
    pub fn is_hour_boundary(self) -> bool {
        self.0.is_multiple_of(TICKS_PER_HOUR)
    }

    /// Whether this tick falls exactly on a day boundary.
    #[must_use]
    pub fn is_day_boundary(self) -> bool {
        self.0.is_multiple_of(TICKS_PER_HOUR * HOURS_PER_DAY)
    }

    /// This tick advanced by one game hour, saturating at the end of time.
    #[must_use]
    pub fn plus_hour(self) -> Tick {
        Tick(self.0.saturating_add(TICKS_PER_HOUR))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_hour_is_72000_ticks() {
        assert_eq!(TICKS_PER_HOUR, 72_000);
    }

    #[test]
    fn tick_zero_is_day_and_hour_boundary() {
        assert!(Tick::ZERO.is_hour_boundary());
        assert!(Tick::ZERO.is_day_boundary());
    }

    #[test]
    fn tick_day_and_hour_of_day_split_correctly() {
        let t = Tick(TICKS_PER_HOUR * (HOURS_PER_DAY * 3 + 7));
        assert_eq!((t.day(), t.hour_of_day()), (3, 7));
    }

    #[test]
    fn tick_mid_hour_is_not_boundary() {
        assert!(!Tick(TICKS_PER_HOUR + 1).is_hour_boundary());
    }

    #[test]
    fn tick_plus_hour_saturates_at_max() {
        assert_eq!(Tick(u64::MAX).plus_hour(), Tick(u64::MAX));
    }
}
