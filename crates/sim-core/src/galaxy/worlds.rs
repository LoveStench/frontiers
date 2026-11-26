//! Worlds: a few per system, typed by the region's role. Each region's
//! best-connected system gets a hub; water worlds are placed apart, one per
//! region in a few regions, so they are rare and spread out.

use sim_data::galaxy::{GalaxyContent, HUB_TYPE, RoleWeights, WATER_TYPE};

use super::geom;
use super::routes::adjacency;
use super::{Galaxy, RegionRole, World};
use crate::rng::RngStream;

/// Fills `galaxy.worlds` and `galaxy.world_types` (names come later).
pub fn populate(galaxy: &mut Galaxy, content: &GalaxyContent, rng: &mut RngStream) {
    galaxy.world_types = content.world_types.keys().cloned().collect();
    let kind_of = |id: &str| {
        galaxy
            .world_types
            .iter()
            .position(|t| t == id)
            .and_then(|i| u8::try_from(i).ok())
    };
    let (Some(hub), Some(water)) = (kind_of(HUB_TYPE), kind_of(WATER_TYPE)) else {
        return;
    };
    let weights: Vec<RoleWeights> = content.world_types.values().map(|t| t.weights).collect();
    let hubs = hub_systems(galaxy);
    let per_system = content.generation.worlds.per_system;
    for s in 0..galaxy.systems.len() {
        let Ok(system) = u16::try_from(s) else {
            continue;
        };
        let role = galaxy.systems[s]
            .region
            .map(|r| galaxy.regions[usize::from(r)].role);
        let row: Vec<u32> = weights.iter().map(|w| weight(w, role)).collect();
        for n in 0..geom::range(rng, per_system) {
            let kind = if n == 0 && hubs.contains(&system) {
                hub
            } else {
                geom::weighted(rng, &row)
                    .and_then(|i| u8::try_from(i).ok())
                    .unwrap_or(hub)
            };
            galaxy.worlds.push(World {
                system,
                name: String::new(),
                kind,
            });
        }
    }
    place_water(galaxy, content.generation.worlds.water, (hub, water), rng);
}

fn weight(w: &RoleWeights, role: Option<RegionRole>) -> u32 {
    match role {
        Some(RegionRole::HomeCentral | RegionRole::HomeEdge) => w.home,
        Some(RegionRole::Starter) => w.starter,
        Some(RegionRole::Independent) => w.independent,
        None => w.unclaimed,
    }
}

/// Each region's system with the most lanes (lowest index on a tie).
fn hub_systems(galaxy: &Galaxy) -> Vec<u16> {
    let adj = adjacency(galaxy);
    (0..galaxy.regions.len())
        .filter_map(|r| {
            (0..galaxy.systems.len())
                .filter(|&s| galaxy.systems[s].region.map(usize::from) == Some(r))
                .max_by_key(|&s| (adj[s].len(), std::cmp::Reverse(s)))
                .and_then(|s| u16::try_from(s).ok())
        })
        .collect()
}

/// Turns one non-hub world into water in each of `count` different regions.
fn place_water(galaxy: &mut Galaxy, range: [u32; 2], (hub, water): (u8, u8), rng: &mut RngStream) {
    let mut regions: Vec<u16> = (0..galaxy.regions.len())
        .filter_map(|r| u16::try_from(r).ok())
        .collect();
    geom::shuffle(rng, &mut regions);
    let count = usize::try_from(geom::range(rng, range)).unwrap_or(0);
    for r in regions.into_iter().take(count) {
        let systems: Vec<u16> = (0..galaxy.systems.len())
            .filter_map(|s| u16::try_from(s).ok())
            .filter(|&s| galaxy.systems[usize::from(s)].region == Some(r))
            .collect();
        if systems.is_empty() {
            continue;
        }
        let system = systems[geom::index(rng, systems.len())];
        if let Some(w) = galaxy
            .worlds
            .iter_mut()
            .find(|w| w.system == system && w.kind != hub)
        {
            w.kind = water;
        }
    }
}
