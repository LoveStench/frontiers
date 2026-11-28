//! The hegemony score (DESIGN.md §8.1): a public rule, like the price
//! formula. Each faction's score is its weighted share of the galaxy's
//! people on held worlds, fleet strength, levy income and chokepoints held.
//! The sim computes it from the truth (chronicle, sweep); a faction
//! computes it from its beliefs, which may be old or wrong.

use sim_data::factions::HegemonyTuning;

/// One faction's measures of power.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Measures {
    /// People on worlds it holds.
    pub people: u64,
    /// Its fleet strength.
    pub strength: u64,
    /// Its daily levy.
    pub levy: u64,
    /// Chokepoint systems it holds.
    pub chokepoints: u64,
}

impl Measures {
    fn get(&self, k: usize) -> u64 {
        [self.people, self.strength, self.levy, self.chokepoints][k]
    }
}

/// Each faction's hegemony score, % (0-100; together at most 100). A
/// measure nobody has is left out and its weight shared among the rest, so
/// a galaxy with no fleets still sums to 100.
#[must_use]
pub fn scores(all: &[Measures], t: &HegemonyTuning) -> Vec<u32> {
    let weights = t.weights();
    let totals: Vec<u64> = (0..4).map(|k| all.iter().map(|m| m.get(k)).sum()).collect();
    let weight_in_use: u64 = (0..4)
        .filter(|&k| totals[k] > 0)
        .map(|k| u64::from(weights[k]))
        .sum();
    if weight_in_use == 0 {
        return vec![0; all.len()];
    }
    all.iter()
        .map(|m| {
            let part: u128 = (0..4)
                .filter(|&k| totals[k] > 0)
                .map(|k| {
                    u128::from(weights[k]) * u128::from(m.get(k)) * 100 / u128::from(totals[k])
                })
                .sum();
            u32::try_from(part / u128::from(weight_in_use)).unwrap_or(100)
        })
        .collect()
}

/// Who leads now, given who led before: a faction becomes the hegemon
/// after `hold_days` in a row at `threshold_pct` or more (`above_since`:
/// the day each faction's current run above the threshold began), and
/// stays one until its score falls below `end_pct`.
#[must_use]
pub fn hegemon_after(
    before: Option<u8>,
    scores: &[u32],
    above_since: &[Option<u32>],
    today: u32,
    t: &HegemonyTuning,
) -> Option<u8> {
    if let Some(h) = before
        && scores.get(usize::from(h)).copied().unwrap_or(0) >= t.end_pct
    {
        return Some(h);
    }
    above_since
        .iter()
        .position(|s| s.is_some_and(|d| today.saturating_sub(d) >= t.hold_days))
        .and_then(|f| u8::try_from(f).ok())
}

/// Each faction's run above the threshold, updated for today's scores.
pub fn track_above(
    above_since: &mut [Option<u32>],
    scores: &[u32],
    today: u32,
    t: &HegemonyTuning,
) {
    for (since, &s) in above_since.iter_mut().zip(scores) {
        *since = match (*since, s >= t.threshold_pct) {
            (Some(d), true) => Some(d),
            (None, true) => Some(today),
            (_, false) => None,
        };
    }
}

#[cfg(test)]
mod tests;
