//! Pirate decisions (DESIGN.md §7b pirates): a clan lies in wait in a
//! system within reach of its haven, picked at random from public geography
//! with a lean to the home region of the faction it hates, so it needs no
//! ground truth; and a trader's answer to a toll.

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

/// Where a clan lies in wait next: half the time one of the systems it
/// prefers (`hated`), if any, else one within reach of its haven at random
/// (the haven itself if nothing else is in reach).
pub fn choose_target(haven: u16, (grounds, hated): (&[u16], &[u16]), rng: &mut RngStream) -> u16 {
    let lean = !hated.is_empty() && rng.below(2) == 0;
    let from = if lean { hated } else { grounds };
    let i = usize::try_from(rng.below(from.len() as u64)).unwrap_or(0);
    from.get(i).copied().unwrap_or(haven)
}

/// What a trader weighs when a clan demands a toll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terms {
    pub toll: u64,
    /// Its cargo's value at base prices.
    pub value: u64,
    /// Chance (%) of a raid if it refuses, and the share (%) a raid takes.
    pub raid_pct: u32,
    pub take_pct: u32,
}

/// Whether a trader pays: the toll is no more than refusing would cost it
/// on average.
#[must_use]
pub fn pays(t: &Terms) -> bool {
    let risk = u128::from(t.value) * u128::from(t.raid_pct) * u128::from(t.take_pct);
    u128::from(t.toll) * 10_000 <= risk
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
            assert!(grounds.contains(&choose_target(0, (&grounds, &[]), &mut r)));
        }
    }

    #[test]
    fn choose_target_empty_grounds_is_haven() {
        assert_eq!(choose_target(2, (&[], &[]), &mut rng()), 2);
    }

    #[test]
    fn choose_target_leans_to_the_hated_systems() {
        let mut r = rng();
        let picks = (0..200)
            .filter(|_| choose_target(0, (&[0, 1, 2, 3], &[3]), &mut r) == 3)
            .count();
        assert!((90..160).contains(&picks), "{picks}");
    }

    fn terms(toll: u64) -> Terms {
        Terms {
            toll,
            value: 1000,
            raid_pct: 60,
            take_pct: 50,
        }
    }

    #[test]
    fn pays_a_toll_up_to_what_refusing_would_cost() {
        assert!(pays(&terms(100)));
        assert!(pays(&terms(300)));
        assert!(!pays(&terms(301)));
    }

    #[test]
    fn pays_huge_values_do_not_overflow() {
        let t = Terms {
            toll: u64::MAX,
            value: u64::MAX,
            raid_pct: 100,
            take_pct: 100,
        };
        assert!(pays(&t));
    }
}
