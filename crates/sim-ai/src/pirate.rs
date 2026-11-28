//! Pirate decisions (DESIGN.md §7b pirates; Stage 8c basics): a cell lies
//! in wait in a system within reach of its haven, picked at random from
//! public geography, so it needs no ground truth.

use sim_beliefs::rng::RngStream;
use sim_beliefs::routes::{NO_ROUTE, Routes};

/// Systems within `reach` hours of `haven` (the haven included), in index
/// order.
#[must_use]
pub fn hunting_grounds(haven: u16, reach: u32, routes: &Routes, systems: usize) -> Vec<u16> {
    (0..systems)
        .filter_map(|s| u16::try_from(s).ok())
        .filter(|&s| {
            let h = routes.hours(haven, s);
            s == haven || (h != NO_ROUTE && h <= reach)
        })
        .collect()
}

/// Where a cell lies in wait next: a system within reach of its haven at
/// random (the haven itself if nothing else is in reach).
pub fn choose_target(haven: u16, grounds: &[u16], rng: &mut RngStream) -> u16 {
    let i = usize::try_from(rng.below(grounds.len() as u64)).unwrap_or(0);
    grounds.get(i).copied().unwrap_or(haven)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_beliefs::rng::StreamKey;

    /// A line of systems 0-1-2-3, ten hours a lane.
    fn line() -> Routes {
        let n = 4;
        let mut hours = vec![0; n * n];
        let mut next = vec![u16::MAX; n * n];
        for a in 0..n {
            for b in 0..n {
                hours[a * n + b] = u32::try_from(a.abs_diff(b) * 10).unwrap_or(0);
                let step = if b > a { a + 1 } else { a.saturating_sub(1) };
                next[a * n + b] = u16::try_from(step).unwrap_or(0);
            }
        }
        Routes::from_tables(n, hours, next)
    }

    fn rng() -> RngStream {
        RngStream::derive(
            1,
            StreamKey {
                subsystem: 99,
                index: 0,
            },
        )
    }

    #[test]
    fn hunting_grounds_within_reach_include_haven() {
        assert_eq!(hunting_grounds(1, 10, &line(), 4), vec![0, 1, 2]);
    }

    #[test]
    fn hunting_grounds_zero_reach_is_haven_only() {
        assert_eq!(hunting_grounds(3, 0, &line(), 4), vec![3]);
    }

    #[test]
    fn choose_target_stays_within_grounds() {
        let grounds = hunting_grounds(0, 20, &line(), 4);
        let mut r = rng();
        for _ in 0..50 {
            assert!(grounds.contains(&choose_target(0, &grounds, &mut r)));
        }
    }

    #[test]
    fn choose_target_empty_grounds_is_haven() {
        assert_eq!(choose_target(2, &[], &mut rng()), 2);
    }
}
