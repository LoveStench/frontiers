//! Shortest travel times between every pair of systems, with the next hop
//! on each route. Worked out once per galaxy (the lanes never change yet).

use serde::{Deserialize, Serialize};

use crate::galaxy::Galaxy;

/// Marks a pair with no route.
pub const NO_ROUTE: u32 = u32::MAX;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routes {
    n: usize,
    hours: Vec<u32>,
    next: Vec<u16>,
}

impl Routes {
    #[must_use]
    pub fn of(galaxy: &Galaxy) -> Self {
        let n = galaxy.systems.len();
        let adj = crate::galaxy::adjacency(galaxy);
        let mut hours = vec![NO_ROUTE; n * n];
        let mut next = vec![u16::MAX; n * n];
        for from in 0..n {
            let Ok(start) = u16::try_from(from) else {
                continue;
            };
            let (dist, first) = crate::galaxy::travel_with_first_hop(&adj, start);
            for to in 0..n {
                hours[from * n + to] = dist[to].unwrap_or(NO_ROUTE);
                next[from * n + to] = first[to];
            }
        }
        Self { n, hours, next }
    }

    /// Travel hours from `a` to `b` (`NO_ROUTE` if unreachable).
    #[must_use]
    pub fn hours(&self, a: u16, b: u16) -> u32 {
        self.hours
            .get(usize::from(a) * self.n + usize::from(b))
            .copied()
            .unwrap_or(NO_ROUTE)
    }

    /// The systems after `a` on the way to `b`, ending with `b`.
    #[must_use]
    pub fn path(&self, a: u16, b: u16) -> Vec<u16> {
        let mut out = Vec::new();
        let mut at = a;
        while at != b && out.len() < self.n {
            let step = self.next[usize::from(at) * self.n + usize::from(b)];
            if step == u16::MAX {
                return Vec::new();
            }
            out.push(step);
            at = step;
        }
        out
    }
}
