//! Region centres and roles, then every system's position. All systems start
//! claimed by a region; `lanes` later turns a few into unclaimed corridors.

use sim_data::galaxy::Generation;

use super::geom::{self, Point};
use super::{Galaxy, Region, RegionRole, System};
use crate::config::GenConfig;
use crate::rng::RngStream;

/// Candidates tried per system by best-candidate sampling.
const SPREAD_TRIES: u32 = 12;
/// No region gets fewer systems than this.
const MIN_SYSTEMS_PER_REGION: u32 = 4;

/// Places regions and systems (no lanes, worlds or names yet).
pub fn place(config: &GenConfig, tuning: &Generation, rng: &mut RngStream) -> Galaxy {
    let mut regions = assign_roles(usize::from(config.regions), rng);
    let counts = system_counts(u32::from(config.systems), &regions, tuning);
    place_centres(&mut regions, &counts, tuning, rng);
    let systems = place_systems(&regions, &counts, tuning, rng);
    fix_capitals(&mut regions, &systems);
    Galaxy {
        regions,
        systems,
        lanes: Vec::new(),
        worlds: Vec::new(),
        world_types: Vec::new(),
        borders: Vec::new(),
        attempts: 0,
    }
}

/// Region 0 is the central home; the rest sit on a ring around it in angle
/// order. Ring slots 1 and `1 + ring/2` are the edge homes; one of the other
/// ring regions next to the first edge home is the starter.
fn assign_roles(count: usize, rng: &mut RngStream) -> Vec<Region> {
    let ring = count.saturating_sub(1).max(1);
    let mut regions = vec![region(RegionRole::HomeCentral, Point::new(0, 0))];
    regions.extend((0..ring).map(|_| region(RegionRole::Independent, Point::new(0, 0))));
    let second_home = 1 + ring / 2;
    regions[1].role = RegionRole::HomeEdge;
    if let Some(r) = regions.get_mut(second_home) {
        r.role = RegionRole::HomeEdge;
    }
    let starter_slots = [2, ring];
    let pick = starter_slots[geom::index(rng, starter_slots.len())];
    if let Some(r) = regions.get_mut(pick).filter(|r| !r.role.is_home()) {
        r.role = RegionRole::Starter;
    } else if let Some(r) = regions.get_mut(2).filter(|r| !r.role.is_home()) {
        r.role = RegionRole::Starter;
    }
    regions
}

fn region(role: RegionRole, centre: Point) -> Region {
    Region {
        name: String::new(),
        role,
        centre,
        capital: 0,
    }
}

/// Spreads the outer regions evenly round the centre (turned at random, each
/// nudged a little), each far enough out that `border_gap` separates its edge
/// from the central region's.
fn place_centres(regions: &mut [Region], counts: &[u32], tuning: &Generation, rng: &mut RngStream) {
    let ring = regions.len().saturating_sub(1).max(1);
    let base = i64::from(geom::range(rng, [0, 359]));
    let step = 360 / i64::try_from(ring).unwrap_or(1);
    let centre_radius = radius(counts[0], tuning);
    for slot in 1..regions.len() {
        let turn = i64::from(geom::jitter(rng, tuning.regions.ring_jitter_deg));
        let angle = base + step * i64::try_from(slot - 1).unwrap_or(0) + turn;
        let distance = centre_radius + radius(counts[slot], tuning) + tuning.regions.border_gap;
        regions[slot].centre = geom::polar(Point::new(0, 0), distance, angle);
    }
}

/// How far a region's systems spread from its centre: `spread * sqrt(count)`.
fn radius(count: u32, tuning: &Generation) -> u32 {
    let r2 = u64::from(tuning.regions.spread).pow(2) * u64::from(count);
    u32::try_from(r2.isqrt()).unwrap_or(u32::MAX)
}

/// Splits `total` systems between regions by their role's share (largest
/// remainder, so the counts always add up).
pub fn system_counts(total: u32, regions: &[Region], tuning: &Generation) -> Vec<u32> {
    let floor = MIN_SYSTEMS_PER_REGION;
    let n = u32::try_from(regions.len()).unwrap_or(1);
    let spare = total.saturating_sub(floor * n);
    let shares: Vec<u32> = regions.iter().map(|r| share(r.role, tuning)).collect();
    let sum: u32 = shares.iter().sum::<u32>().max(1);
    let mut counts: Vec<u32> = shares.iter().map(|s| floor + spare * s / sum).collect();
    let mut order: Vec<usize> = (0..regions.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse((spare * shares[*i]) % sum));
    let short = total.saturating_sub(counts.iter().sum());
    for i in order
        .into_iter()
        .cycle()
        .take(usize::try_from(short).unwrap_or(0))
    {
        counts[i] += 1;
    }
    counts
}

fn share(role: RegionRole, tuning: &Generation) -> u32 {
    match role {
        RegionRole::HomeCentral | RegionRole::HomeEdge => tuning.regions.home_share,
        RegionRole::Starter => tuning.regions.starter_share,
        RegionRole::Independent => tuning.regions.independent_share,
    }
}

/// Places systems one region at a time in rounds, so no region crowds out
/// its neighbours. Each region's first system sits on its centre.
fn place_systems(
    regions: &[Region],
    counts: &[u32],
    tuning: &Generation,
    rng: &mut RngStream,
) -> Vec<System> {
    let mut placed: Vec<(usize, Point)> = Vec::new();
    let rounds = counts.iter().copied().max().unwrap_or(0);
    for round in 0..rounds {
        for (r, region) in regions.iter().enumerate() {
            if round >= counts[r] {
                continue;
            }
            let taken: Vec<Point> = placed.iter().map(|(_, p)| *p).collect();
            let pos = if round == 0 {
                region.centre
            } else {
                let r = radius(counts[r], tuning);
                geom::spread_point(rng, region.centre, r, &taken, SPREAD_TRIES)
            };
            placed.push((r, pos));
        }
    }
    placed.sort_by_key(|(r, _)| *r);
    placed
        .into_iter()
        .map(|(r, pos)| System {
            name: String::new(),
            pos,
            region: u16::try_from(r).ok(),
            chokepoint: false,
        })
        .collect()
}

/// Each region's capital is its system closest to its centre.
fn fix_capitals(regions: &mut [Region], systems: &[System]) {
    for (r, region) in regions.iter_mut().enumerate() {
        let best = systems
            .iter()
            .enumerate()
            .filter(|(_, s)| s.region.map(usize::from) == Some(r))
            .min_by_key(|(i, s)| (s.pos.dist2(region.centre), *i));
        if let Some((i, _)) = best {
            region.capital = u16::try_from(i).unwrap_or(0);
        }
    }
}
