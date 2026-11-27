//! Works out the known-geography route tables from the galaxy's lanes.

use crate::galaxy::Galaxy;
pub use sim_beliefs::routes::{NO_ROUTE, Routes};

/// Shortest travel hours between every pair of systems, with first hops.
#[must_use]
pub fn routes_of(galaxy: &Galaxy) -> Routes {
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
    Routes::from_tables(n, hours, next)
}
