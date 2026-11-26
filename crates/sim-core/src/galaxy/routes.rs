//! Routes over the lane graph: shortest travel times, reachability and the
//! chokepoint measure.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::Galaxy;

/// `adjacency[s]` lists `(neighbour, hours)` for every lane from `s`.
#[must_use]
pub fn adjacency(galaxy: &Galaxy) -> Vec<Vec<(u16, u32)>> {
    let mut adj = vec![Vec::new(); galaxy.systems.len()];
    for l in &galaxy.lanes {
        adj[usize::from(l.a)].push((l.b, l.hours));
        adj[usize::from(l.b)].push((l.a, l.hours));
    }
    adj
}

/// Shortest travel time from `from` to every system, avoiding `skip`.
#[must_use]
pub fn travel_hours(adj: &[Vec<(u16, u32)>], from: u16, skip: Option<u16>) -> Vec<Option<u32>> {
    let mut best: Vec<Option<u32>> = vec![None; adj.len()];
    let mut queue = BinaryHeap::new();
    best[usize::from(from)] = Some(0);
    queue.push(Reverse((0u32, from)));
    while let Some(Reverse((hours, at))) = queue.pop() {
        if best[usize::from(at)].is_some_and(|b| b < hours) {
            continue;
        }
        for &(next, step) in &adj[usize::from(at)] {
            let total = hours.saturating_add(step);
            if Some(next) == skip || best[usize::from(next)].is_some_and(|b| b <= total) {
                continue;
            }
            best[usize::from(next)] = Some(total);
            queue.push(Reverse((total, next)));
        }
    }
    best
}

/// Like `travel_hours` from `from`, plus the first system after `from`
/// on each shortest route (`u16::MAX` where there is none).
#[must_use]
pub fn travel_with_first_hop(adj: &[Vec<(u16, u32)>], from: u16) -> (Vec<Option<u32>>, Vec<u16>) {
    let mut best: Vec<Option<u32>> = vec![None; adj.len()];
    let mut first = vec![u16::MAX; adj.len()];
    let mut queue = BinaryHeap::new();
    best[usize::from(from)] = Some(0);
    queue.push(Reverse((0u32, from)));
    while let Some(Reverse((hours, at))) = queue.pop() {
        if best[usize::from(at)].is_some_and(|b| b < hours) {
            continue;
        }
        for &(next, step) in &adj[usize::from(at)] {
            let total = hours.saturating_add(step);
            if best[usize::from(next)].is_some_and(|b| b <= total) {
                continue;
            }
            best[usize::from(next)] = Some(total);
            first[usize::from(next)] = if at == from {
                next
            } else {
                first[usize::from(at)]
            };
            queue.push(Reverse((total, next)));
        }
    }
    (best, first)
}

/// Marks every unclaimed (no-man's-land) system whose loss makes a trip
/// between the capitals of two bordering regions at least `detour` times
/// longer, or impossible. Systems inside a region are not candidates: a
/// region's own lanes are its business, and the fortress worlds that will
/// hold chokepoints sit between regions (§7.3).
pub fn mark_chokepoints(galaxy: &mut Galaxy, detour: f64) {
    let adj = adjacency(galaxy);
    let trips: Vec<(u16, u16)> = galaxy
        .borders
        .iter()
        .map(|&(a, b)| {
            let cap = |r: u16| galaxy.regions[usize::from(r)].capital;
            (cap(a), cap(b))
        })
        .collect();
    let base: Vec<Option<u32>> = trips
        .iter()
        .map(|&(a, b)| travel_hours(&adj, a, None)[usize::from(b)])
        .collect();
    for s in 0..galaxy.systems.len() {
        let Ok(id) = u16::try_from(s) else { continue };
        if galaxy.systems[s].region.is_some() {
            continue;
        }
        let lost = trips.iter().zip(&base).any(|(&(a, b), &before)| {
            let after = travel_hours(&adj, a, Some(id))[usize::from(b)];
            longer(before, after, detour)
        });
        galaxy.systems[s].chokepoint = lost;
    }
}

/// Whether `after` is at least `detour` times `before` (or now impossible).
fn longer(before: Option<u32>, after: Option<u32>, detour: f64) -> bool {
    match (before, after) {
        (Some(_), None) => true,
        (Some(b), Some(a)) => f64::from(a) >= f64::from(b) * detour,
        _ => false,
    }
}

/// Travel times between every pair of region capitals (`None` if a pair
/// cannot reach each other).
#[must_use]
pub fn capital_trips(galaxy: &Galaxy) -> Vec<Option<u32>> {
    let adj = adjacency(galaxy);
    let caps: Vec<u16> = galaxy.regions.iter().map(|r| r.capital).collect();
    let mut out = Vec::new();
    for (n, &a) in caps.iter().enumerate() {
        let from_a = travel_hours(&adj, a, None);
        out.extend(caps[n + 1..].iter().map(|&b| from_a[usize::from(b)]));
    }
    out
}

/// Systems reachable from system 0.
#[must_use]
pub fn reachable_count(galaxy: &Galaxy) -> usize {
    if galaxy.systems.is_empty() {
        return 0;
    }
    travel_hours(&adjacency(galaxy), 0, None)
        .iter()
        .filter(|h| h.is_some())
        .count()
}

/// Whether a region's systems are connected using only lanes inside it.
#[must_use]
pub fn region_is_contiguous(galaxy: &Galaxy, region: u16) -> bool {
    let inside = |s: u16| galaxy.systems[usize::from(s)].region == Some(region);
    let mut adj = vec![Vec::new(); galaxy.systems.len()];
    for l in galaxy.lanes.iter().filter(|l| inside(l.a) && inside(l.b)) {
        adj[usize::from(l.a)].push((l.b, l.hours));
        adj[usize::from(l.b)].push((l.a, l.hours));
    }
    let capital = galaxy.regions[usize::from(region)].capital;
    let reach = travel_hours(&adj, capital, None);
    (0..galaxy.systems.len())
        .filter_map(|s| u16::try_from(s).ok())
        .filter(|&s| inside(s))
        .all(|s| reach[usize::from(s)].is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line 0 - 1 - 2 with a long bypass 0 - 2.
    fn line_adj() -> Vec<Vec<(u16, u32)>> {
        vec![
            vec![(1, 5), (2, 30)],
            vec![(0, 5), (2, 5)],
            vec![(1, 5), (0, 30)],
        ]
    }

    #[test]
    fn travel_hours_takes_the_short_way() {
        assert_eq!(
            travel_hours(&line_adj(), 0, None),
            vec![Some(0), Some(5), Some(10)]
        );
    }

    #[test]
    fn travel_hours_skip_forces_the_detour() {
        assert_eq!(travel_hours(&line_adj(), 0, Some(1))[2], Some(30));
    }

    #[test]
    fn travel_hours_unreachable_is_none() {
        let adj = vec![vec![], vec![]];
        assert_eq!(travel_hours(&adj, 0, None), vec![Some(0), None]);
    }

    #[test]
    fn longer_cases() {
        assert!(longer(Some(10), None, 1.5));
        assert!(longer(Some(10), Some(15), 1.5));
        assert!(!longer(Some(10), Some(14), 1.5));
        assert!(!longer(None, None, 1.5));
    }
}
