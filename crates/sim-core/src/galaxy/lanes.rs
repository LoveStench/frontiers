//! Lanes. Inside a region, systems are joined by a relative neighbourhood
//! graph (sparse, natural-looking, always connected). Regions are joined only
//! through corridor systems: for each chosen border, one system where the two
//! regions meet becomes unclaimed (no-man's-land) and carries the only lanes
//! between them.

use sim_data::galaxy::Generation;

use super::geom::{self, Point};
use super::{Galaxy, Lane, RegionRole};
use crate::rng::RngStream;

/// Lanes a corridor system gets into each side (the nearest, plus the next
/// nearest if it is within the longest allowed lane).
const CORRIDOR_LINKS: usize = 2;

/// Chooses borders, turns one system per border into a corridor and lays
/// every lane.
pub fn connect(galaxy: &mut Galaxy, tuning: &Generation, rng: &mut RngStream) {
    let mut corridors = Vec::new();
    for (a, b) in choose_borders(galaxy, tuning, rng) {
        let chain = make_corridor(galaxy, (a, b), tuning);
        if !chain.is_empty() {
            corridors.push((chain, a, b));
            galaxy.borders.push((a, b));
        }
    }
    let points: Vec<Point> = galaxy.systems.iter().map(|s| s.pos).collect();
    let max_units = tuning.rules.lane_hours[1].saturating_mul(tuning.units_per_hour);
    for r in 0..galaxy.regions.len() {
        let members = members(galaxy, Some(r));
        for (i, j) in region_lanes(&points, &members, max_units) {
            push_lane(galaxy, i, j, tuning.units_per_hour);
        }
    }
    for (chain, a, b) in corridors {
        for pair in chain.windows(2) {
            push_lane(
                galaxy,
                usize::from(pair[0]),
                usize::from(pair[1]),
                tuning.units_per_hour,
            );
        }
        link_corridor(galaxy, chain[0], a, tuning);
        link_corridor(galaxy, chain[chain.len() - 1], b, tuning);
    }
    galaxy.lanes.sort_by_key(|l| (l.a, l.b));
}

fn members(galaxy: &Galaxy, region: Option<usize>) -> Vec<usize> {
    galaxy
        .systems
        .iter()
        .enumerate()
        .filter(|(_, s)| s.region.map(usize::from) == region)
        .map(|(i, _)| i)
        .collect()
}

/// Lanes inside one region: the relative neighbourhood graph (always
/// connected) plus the Gabriel graph's edges up to `max_units` long, so
/// there are a few ways round and losing one system rarely cuts a region.
fn region_lanes(points: &[Point], ids: &[usize], max_units: u32) -> Vec<(usize, usize)> {
    let limit = u64::from(max_units).pow(2);
    let mut lanes = neighbourhood(points, ids);
    for (i, j) in gabriel(points, ids) {
        if points[i].dist2(points[j]) <= limit && !lanes.contains(&(i, j)) {
            lanes.push((i, j));
        }
    }
    lanes.sort_unstable();
    lanes
}

/// Relative neighbourhood graph over `ids`: `i` and `j` are joined unless
/// some third point is closer to both of them than they are to each other.
pub fn neighbourhood(points: &[Point], ids: &[usize]) -> Vec<(usize, usize)> {
    pairs_without(points, ids, |d_ik, d_jk, d| d_ik.max(d_jk) < d)
}

/// Gabriel graph over `ids`: `i` and `j` are joined unless some third point
/// lies inside the circle whose diameter is `ij`.
pub fn gabriel(points: &[Point], ids: &[usize]) -> Vec<(usize, usize)> {
    pairs_without(points, ids, |d_ik, d_jk, d| d_ik + d_jk < d)
}

/// Pairs `(i, j)` of `ids` (with `i` before `j`) that no third point blocks.
fn pairs_without(
    points: &[Point],
    ids: &[usize],
    blocks: impl Fn(u64, u64, u64) -> bool,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (n, &i) in ids.iter().enumerate() {
        for &j in &ids[n + 1..] {
            let d = points[i].dist2(points[j]);
            let blocked = ids.iter().any(|&k| {
                k != i
                    && k != j
                    && blocks(points[i].dist2(points[k]), points[j].dist2(points[k]), d)
            });
            if !blocked {
                out.push((i.min(j), i.max(j)));
            }
        }
    }
    out
}

/// Every outer region borders the centre; extra borders join neighbouring
/// outer regions, starting with the starter and an edge home (so the starter
/// touches two homes). Two home regions never get an extra border.
fn choose_borders(galaxy: &Galaxy, tuning: &Generation, rng: &mut RngStream) -> Vec<(u16, u16)> {
    let n = u16::try_from(galaxy.regions.len()).unwrap_or(0);
    let mut borders: Vec<(u16, u16)> = (1..n).map(|r| (0, r)).collect();
    let mut extras = ring_pairs(galaxy, n);
    geom::shuffle(rng, &mut extras);
    extras.sort_by_key(|&(a, b)| !starter_meets_home(galaxy, a, b));
    let want = geom::range(rng, tuning.regions.extra_borders);
    borders.extend(extras.into_iter().take(usize::try_from(want).unwrap_or(0)));
    borders
}

/// Neighbouring outer regions, `(a, b)` with `a < b`, never two homes.
fn ring_pairs(galaxy: &Galaxy, n: u16) -> Vec<(u16, u16)> {
    let role = |r: u16| galaxy.regions[usize::from(r)].role;
    (1..n)
        .map(|a| (a, if a + 1 < n { a + 1 } else { 1 }))
        .filter(|&(a, b)| a != b && !(role(a).is_home() && role(b).is_home()))
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect()
}

fn starter_meets_home(galaxy: &Galaxy, a: u16, b: u16) -> bool {
    let role = |r: u16| galaxy.regions[usize::from(r)].role;
    let pair = [role(a), role(b)];
    pair.contains(&RegionRole::Starter) && pair.iter().any(|r| r.is_home())
}

/// Most systems a corridor chain may take.
const MAX_CHAIN: u32 = 3;

/// The corridor for border `(a, b)`, as a chain from `a`'s side to `b`'s.
/// It spans the gap between the closest pair of systems in the two regions,
/// with enough systems that each hop is at most two thirds of the
/// longest allowed lane. Its systems are taken from the larger region (the
/// ones nearest the gap, never a capital or the pair itself) and moved into
/// no-man's-land.
fn make_corridor(galaxy: &mut Galaxy, (a, b): (u16, u16), tuning: &Generation) -> Vec<u16> {
    let (in_a, in_b) = (
        members(galaxy, Some(usize::from(a))),
        members(galaxy, Some(usize::from(b))),
    );
    let pos = |i: usize| galaxy.systems[i].pos;
    let Some((_, i, j)) = in_a
        .iter()
        .flat_map(|&i| in_b.iter().map(move |&j| (i, j)))
        .map(|(i, j)| (pos(i).dist2(pos(j)), i, j))
        .min()
    else {
        return Vec::new();
    };
    let (from, to) = (pos(i), pos(j));
    let hop = (tuning.rules.lane_hours[1] * tuning.units_per_hour * 2 / 3).max(1);
    let k = from
        .dist_ceil(to)
        .div_ceil(hop)
        .saturating_sub(1)
        .clamp(1, MAX_CHAIN);
    let donors = if in_a.len() >= in_b.len() {
        (in_a, to)
    } else {
        (in_b, from)
    };
    let chain = pick_donors(galaxy, &donors.0, donors.1, k, [i, j]);
    let den = i32::try_from(chain.len() + 1).unwrap_or(1);
    for (n, &c) in chain.iter().enumerate() {
        let num = i32::try_from(n + 1).unwrap_or(1);
        let system = &mut galaxy.systems[usize::from(c)];
        system.pos = from.lerp(to, num, den);
        system.region = None;
    }
    chain
}

/// Up to `k` of `pool` nearest `target`: never a capital, and never an
/// anchor (the closest pair stays put so the chain's ends have short lanes).
fn pick_donors(
    galaxy: &Galaxy,
    pool: &[usize],
    target: Point,
    k: u32,
    anchors: [usize; 2],
) -> Vec<u16> {
    let capitals: Vec<usize> = galaxy
        .regions
        .iter()
        .map(|r| usize::from(r.capital))
        .collect();
    let mut near: Vec<(u64, usize)> = pool
        .iter()
        .filter(|i| !capitals.contains(i) && !anchors.contains(i))
        .map(|&i| (galaxy.systems[i].pos.dist2(target), i))
        .collect();
    near.sort_unstable();
    near.into_iter()
        .take(usize::try_from(k).unwrap_or(1))
        .filter_map(|(_, i)| u16::try_from(i).ok())
        .collect()
}
/// Joins corridor `c` to the nearest systems of region `r`.
fn link_corridor(galaxy: &mut Galaxy, c: u16, r: u16, tuning: &Generation) {
    let from = galaxy.systems[usize::from(c)].pos;
    let mut near: Vec<(u64, usize)> = members(galaxy, Some(usize::from(r)))
        .into_iter()
        .map(|i| (galaxy.systems[i].pos.dist2(from), i))
        .collect();
    near.sort_unstable();
    let max_hours = tuning.rules.lane_hours[1];
    for (n, (_, i)) in near.into_iter().take(CORRIDOR_LINKS).enumerate() {
        let hours = hours(from, galaxy.systems[i].pos, tuning.units_per_hour);
        if n == 0 || hours <= max_hours {
            push_lane(galaxy, usize::from(c), i, tuning.units_per_hour);
        }
    }
}

fn push_lane(galaxy: &mut Galaxy, i: usize, j: usize, units_per_hour: u32) {
    let (a, b) = (i.min(j), i.max(j));
    let hours = hours(galaxy.systems[a].pos, galaxy.systems[b].pos, units_per_hour);
    if let (Ok(a), Ok(b)) = (u16::try_from(a), u16::try_from(b)) {
        galaxy.lanes.push(Lane { a, b, hours });
    }
}

/// Travel time along a lane, rounded up to a whole hour.
#[must_use]
pub fn hours(from: Point, to: Point, units_per_hour: u32) -> u32 {
    from.dist_ceil(to).div_ceil(units_per_hour.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbourhood_square_drops_the_diagonals() {
        let points = [
            Point::new(0, 0),
            Point::new(10, 0),
            Point::new(0, 10),
            Point::new(10, 10),
        ];
        let edges = neighbourhood(&points, &(0..4).collect::<Vec<_>>());
        assert_eq!(edges, vec![(0, 1), (0, 2), (1, 3), (2, 3)]);
    }

    #[test]
    fn neighbourhood_line_joins_only_neighbours() {
        let points = [Point::new(0, 0), Point::new(10, 0), Point::new(20, 0)];
        assert_eq!(neighbourhood(&points, &[0, 1, 2]), vec![(0, 1), (1, 2)]);
    }

    #[test]
    fn neighbourhood_single_point_has_no_edges() {
        assert!(neighbourhood(&[Point::new(0, 0)], &[0]).is_empty());
    }

    #[test]
    fn gabriel_point_inside_the_circle_blocks_the_edge() {
        let points = [Point::new(0, 0), Point::new(10, 0), Point::new(5, 1)];
        assert_eq!(gabriel(&points, &[0, 1, 2]), vec![(0, 2), (1, 2)]);
    }

    #[test]
    fn gabriel_keeps_a_flat_triangle_edge_the_neighbourhood_drops() {
        // C sits outside the circle on AB but closer to both A and B than they are to each other.
        let points = [Point::new(0, 0), Point::new(10, 0), Point::new(5, 6)];
        assert!(gabriel(&points, &[0, 1, 2]).contains(&(0, 1)));
        assert!(!neighbourhood(&points, &[0, 1, 2]).contains(&(0, 1)));
    }

    #[test]
    fn region_lanes_skip_long_gabriel_edges() {
        let points = [Point::new(0, 0), Point::new(10, 0), Point::new(5, 6)];
        assert!(!region_lanes(&points, &[0, 1, 2], 9).contains(&(0, 1)));
        assert!(region_lanes(&points, &[0, 1, 2], 10).contains(&(0, 1)));
    }

    #[test]
    fn hours_round_up() {
        let o = Point::new(0, 0);
        assert_eq!(hours(o, Point::new(10, 0), 1), 10);
        assert_eq!(hours(o, Point::new(10, 0), 3), 4);
        assert_eq!(hours(o, Point::new(10, 0), 0), 10);
    }
}
