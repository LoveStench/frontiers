//! Crew routes between zones: through doors that are not sealed (crew open
//! closed doors as they pass) and through links inside a room. Breadth-first
//! in a fixed edge order, so routes are deterministic.

use std::collections::VecDeque;

use super::{DoorState, Ship};

/// One step of a route: walk to `pos`; if `enter` is set, arrive in that zone.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Waypoint {
    pub pos: (f64, f64),
    pub enter: Option<usize>,
    /// The door crossed here, if any (re-checked in case it gets sealed).
    pub door: Option<usize>,
}

struct Edge {
    a: usize,
    b: usize,
    pos: (f64, f64),
    door: Option<usize>,
}

fn edges(ship: &Ship) -> Vec<Edge> {
    let mut out = Vec::new();
    for (d, door) in ship.layout.doors.iter().enumerate() {
        if let (Some(b), false) = (door.b, ship.doors[d] == DoorState::Sealed) {
            out.push(Edge {
                a: door.a,
                b,
                pos: door.pos,
                door: Some(d),
            });
        }
    }
    for l in &ship.layout.links {
        out.push(Edge {
            a: l.a,
            b: l.b,
            pos: l.pos,
            door: None,
        });
    }
    out
}

/// Waypoints from zone `from` to `target` (ending at `end`), or `None` if
/// unreachable.
#[must_use]
pub fn route(ship: &Ship, from: usize, target: usize, end: (f64, f64)) -> Option<Vec<Waypoint>> {
    let edges = edges(ship);
    let came_by = search(&edges, ship.zones.len(), from, target)?;
    let mut hops = Vec::new();
    let mut z = target;
    while let Some(e) = came_by[z] {
        let edge = &edges[e];
        hops.push(Waypoint {
            pos: edge.pos,
            enter: Some(z),
            door: edge.door,
        });
        z = if edge.a == z { edge.b } else { edge.a };
    }
    hops.reverse();
    hops.push(Waypoint {
        pos: end,
        enter: None,
        door: None,
    });
    Some(hops)
}

/// Breadth-first search: for each zone, the edge it was reached by.
/// `None` if `target` cannot be reached.
fn search(edges: &[Edge], zones: usize, from: usize, target: usize) -> Option<Vec<Option<usize>>> {
    let mut came_by: Vec<Option<usize>> = vec![None; zones];
    let mut seen = vec![false; zones];
    let mut queue = VecDeque::from([from]);
    seen[from] = true;
    while let Some(z) = queue.pop_front() {
        if z == target {
            return Some(came_by);
        }
        for (e, edge) in edges.iter().enumerate() {
            let next = if edge.a == z {
                edge.b
            } else if edge.b == z {
                edge.a
            } else {
                continue;
            };
            if !seen[next] {
                seen[next] = true;
                came_by[next] = Some(e);
                queue.push_back(next);
            }
        }
    }
    None
}
