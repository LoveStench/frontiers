//! Which systems a trader knows (DESIGN.md §5b-4, §5d). NPC traders start
//! with the whole galaxy charted; the player with the starter region.
//! Docking at or passing through a system charts it. Routes run over
//! charted systems only, except that the last hop may enter an unknown one.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chart {
    systems: u16,
    bits: Vec<u64>,
}

impl Chart {
    /// No system charted, in a galaxy of `systems`.
    #[must_use]
    pub fn none(systems: usize) -> Self {
        Self {
            systems: u16::try_from(systems).unwrap_or(u16::MAX),
            bits: vec![0; systems.div_ceil(64)],
        }
    }

    /// Every system charted.
    #[must_use]
    pub fn all(systems: usize) -> Self {
        let mut c = Self::none(systems);
        for s in 0..c.systems {
            c.add(s);
        }
        c
    }

    #[must_use]
    pub fn contains(&self, s: u16) -> bool {
        let s = usize::from(s);
        self.bits
            .get(s / 64)
            .is_some_and(|b| b >> (s % 64) & 1 == 1)
    }

    pub fn add(&mut self, s: u16) {
        if s < self.systems {
            let s = usize::from(s);
            self.bits[s / 64] |= 1 << (s % 64);
        }
    }

    /// How many systems are charted.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }

    #[must_use]
    pub fn is_full(&self) -> bool {
        self.count() == u32::from(self.systems)
    }
}

/// The quickest route from `from` to `to` that a trader with `chart` can
/// fly: the systems after `from`, ending with `to`. `lanes[s]` lists each
/// lane out of `s` as (other end, hours). `None` if there is no such route
/// or `from == to`. Ties go to the lower system index, so it is
/// deterministic.
#[must_use]
pub fn charted_path(
    chart: &Chart,
    lanes: &[Vec<(u16, u32)>],
    from: u16,
    to: u16,
) -> Option<Vec<u16>> {
    if from == to || usize::from(to) >= lanes.len() {
        return None;
    }
    let (_, prev) = search(chart, lanes, from);
    walk_back(&prev, from, to)
}

/// Hours from `from` to every system by the trader's charts (`u64::MAX`
/// where it has no route; the last hop may enter an unknown system).
#[must_use]
pub fn charted_hours(chart: &Chart, lanes: &[Vec<(u16, u32)>], from: u16) -> Vec<u64> {
    search(chart, lanes, from).0
}

/// Dijkstra over charted systems: (hours to each system, previous hop).
fn search(chart: &Chart, lanes: &[Vec<(u16, u32)>], from: u16) -> (Vec<u64>, Vec<u16>) {
    let mut best = vec![u64::MAX; lanes.len()];
    let mut prev = vec![u16::MAX; lanes.len()];
    let mut heap = BinaryHeap::new();
    if usize::from(from) >= lanes.len() {
        return (best, prev);
    }
    best[usize::from(from)] = 0;
    heap.push(Reverse((0u64, from)));
    while let Some(Reverse((cost, at))) = heap.pop() {
        if cost > best[usize::from(at)] || (at != from && !chart.contains(at)) {
            continue;
        }
        for &(next, hours) in &lanes[usize::from(at)] {
            let c = cost + u64::from(hours);
            if c < best[usize::from(next)] {
                best[usize::from(next)] = c;
                prev[usize::from(next)] = at;
                heap.push(Reverse((c, next)));
            }
        }
    }
    (best, prev)
}

fn walk_back(prev: &[u16], from: u16, to: u16) -> Option<Vec<u16>> {
    let mut path = vec![to];
    let mut at = to;
    while prev[usize::from(at)] != from {
        at = prev[usize::from(at)];
        if at == u16::MAX || path.len() > prev.len() {
            return None;
        }
        path.push(at);
    }
    path.reverse();
    Some(path)
}

#[cfg(test)]
mod tests;
