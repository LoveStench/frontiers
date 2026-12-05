//! One holder's opinions of crews, and the pure rules that move them
//! (DESIGN.md §5c): tiers, tapered gains held under a tag's ceiling, and
//! the ratchet drift that never crosses a tier threshold.

use serde::{Deserialize, Serialize};
use sim_data::reputation::{StandingTuning, TIERS};

/// What one holder (a faction or a world) thinks of each crew it has an
/// opinion of: (crew, standing), sorted by crew. Neutral crews are left
/// out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opinions {
    pub of: Vec<(u32, i32)>,
}

impl Opinions {
    /// Its standing for `crew` (0 if none).
    #[must_use]
    pub fn get(&self, crew: u32) -> i32 {
        self.of
            .binary_search_by_key(&crew, |e| e.0)
            .map_or(0, |k| self.of[k].1)
    }

    /// Sets its standing for `crew` (dropping it at 0).
    pub fn set(&mut self, crew: u32, value: i32) {
        match self.of.binary_search_by_key(&crew, |e| e.0) {
            Ok(k) if value == 0 => {
                self.of.remove(k);
            }
            Ok(k) => self.of[k].1 = value,
            Err(_) if value == 0 => {}
            Err(k) => self.of.insert(k, (crew, value)),
        }
    }

    /// Moves its standing for `crew` by `delta`, under `ceiling`.
    pub fn shift(&mut self, crew: u32, delta: i32, (ceiling, t): (i32, &StandingTuning)) {
        let v = self.get(crew);
        self.set(crew, shifted(v, delta, ceiling, t.scale));
    }

    /// A day's drift toward neutral for every crew (the ratchet).
    pub fn drift(&mut self, t: &StandingTuning) {
        for e in &mut self.of {
            e.1 = drifted(e.1, t);
        }
        self.of.retain(|e| e.1 != 0);
    }
}

/// `v` moved by `delta`. Away from neutral the gain shrinks as `v` nears
/// the scale (rounded up, so a deed always counts) and stops at `ceiling`,
/// which this move cannot cross (a standing already past it stays put);
/// toward neutral it is taken in full. Always within the scale.
#[must_use]
pub fn shifted(v: i32, delta: i32, ceiling: i32, scale: i32) -> i32 {
    if delta == 0 {
        return v;
    }
    let outward = v == 0 || (delta > 0) == (v > 0);
    if !outward {
        return (v + delta).clamp(-scale, scale);
    }
    if v.abs() >= ceiling {
        return v;
    }
    let room = i64::from(scale - v.abs());
    let scale64 = i64::from(scale.max(1));
    let gain = (i64::from(delta.abs()) * room + scale64 - 1) / scale64;
    let gain = i32::try_from(gain).unwrap_or(i32::MAX);
    let to = v.abs().saturating_add(gain).min(ceiling);
    if delta > 0 { to } else { -to }
}

/// `v` after a day's drift: `drift_per_day` toward neutral, but never back
/// across the threshold of the tier it is in.
#[must_use]
pub fn drifted(v: i32, t: &StandingTuning) -> i32 {
    let floor = floor_of(v, t);
    let to = (v.abs() - t.drift_per_day).max(floor);
    if v >= 0 { to } else { -to }
}

/// The threshold of the tier `v` is in (0 for neutral).
fn floor_of(v: i32, t: &StandingTuning) -> i32 {
    usize::from(tier(v, t).unsigned_abs())
        .checked_sub(1)
        .and_then(|k| t.tiers.get(k))
        .copied()
        .unwrap_or(0)
}

/// The tier of standing `v`: 0 neutral, 1 to 3 Welcome to Kin, -1 to -3
/// Unwelcome to Anathema.
#[must_use]
pub fn tier(v: i32, t: &StandingTuning) -> i8 {
    let reached = t.tiers.iter().filter(|&&th| v.abs() >= th).count();
    let k = i8::try_from(reached.min(TIERS)).unwrap_or(0);
    if v < 0 { -k } else { k }
}

#[cfg(test)]
mod tests;
