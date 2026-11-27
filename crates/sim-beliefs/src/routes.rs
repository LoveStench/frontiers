//! Shortest travel times between every pair of systems, with the next hop
//! on each route: known geography. `sim-core` works the tables out once per
//! galaxy from its lanes (the lanes never change yet).

use serde::{Deserialize, Serialize};

/// Marks a pair with no route.
pub const NO_ROUTE: u32 = u32::MAX;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routes {
    n: usize,
    hours: Vec<u32>,
    next: Vec<u16>,
}

impl Routes {
    /// Routes for `n` systems from the row-major tables of travel hours
    /// (`NO_ROUTE` where unreachable) and first hops (`u16::MAX` where none).
    #[must_use]
    pub fn from_tables(n: usize, hours: Vec<u32>, next: Vec<u16>) -> Self {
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
