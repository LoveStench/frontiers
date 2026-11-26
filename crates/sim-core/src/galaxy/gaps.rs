//! Starting gaps (DESIGN.md §5b-2): every region lacks at least one
//! important good, so trade has a reason to exist. After worlds are typed,
//! a region that makes every important good loses the one it has fewest
//! producers of: those worlds are retyped to something else the region's role
//! allows.

use sim_data::Content;
use sim_data::economy::EconomyContent;
use sim_data::galaxy::{HUB_TYPE, RoleWeights, WATER_TYPE};

use super::geom;
use super::{Galaxy, RegionRole};
use crate::rng::RngStream;

/// For each world type (galaxy order), the goods it makes as a bitset by
/// good index (economy goods order).
#[must_use]
pub fn makes_bits(galaxy: &Galaxy, economy: &EconomyContent) -> Vec<u32> {
    let goods: Vec<&String> = economy.goods.keys().collect();
    galaxy
        .world_types
        .iter()
        .map(|t| {
            economy.industries.get(t).map_or(0, |i| {
                goods
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| i.makes.get(**g).is_some_and(|n| *n > 0))
                    .fold(0, |bits, (n, _)| bits | 1 << n)
            })
        })
        .collect()
}

/// The important goods as a bitset.
#[must_use]
pub fn important_bits(economy: &EconomyContent) -> u32 {
    economy
        .goods
        .keys()
        .enumerate()
        .filter(|(_, g)| economy.tuning.gaps.important.contains(g))
        .fold(0, |bits, (n, _)| bits | 1 << n)
}

/// For each region, the important goods none of its worlds make.
#[must_use]
pub fn region_gaps(galaxy: &Galaxy, economy: &EconomyContent) -> Vec<u32> {
    let makes = makes_bits(galaxy, economy);
    let important = important_bits(economy);
    let mut made = vec![0u32; galaxy.regions.len()];
    for w in &galaxy.worlds {
        if let Some(r) = galaxy.systems[usize::from(w.system)].region {
            made[usize::from(r)] |= makes[usize::from(w.kind)];
        }
    }
    made.iter().map(|m| important & !m).collect()
}

/// Gives every region that makes all the important goods a gap.
pub fn make_gaps(galaxy: &mut Galaxy, content: &Content, rng: &mut RngStream) {
    let makes = makes_bits(galaxy, &content.economy);
    let weights: Vec<RoleWeights> = content
        .galaxy
        .world_types
        .values()
        .map(|t| t.weights)
        .collect();
    let fixed: Vec<usize> = [HUB_TYPE, WATER_TYPE]
        .iter()
        .filter_map(|id| galaxy.world_types.iter().position(|t| t == id))
        .collect();
    let gaps = region_gaps(galaxy, &content.economy);
    let important = important_bits(&content.economy);
    for (r, gap) in gaps.into_iter().enumerate() {
        if gap != 0 {
            continue;
        }
        let goods: Vec<u32> = (0..32).filter(|n| important & 1 << n != 0).collect();
        if goods.is_empty() {
            return;
        }
        let lose = 1 << fewest_producers(galaxy, r, &makes, &goods);
        let role = galaxy.regions[r].role;
        let row: Vec<u32> = (0..weights.len())
            .map(|k| {
                let allowed = makes[k] & lose == 0 && !fixed.contains(&k);
                if allowed {
                    role_weight(&weights[k], role)
                } else {
                    0
                }
            })
            .collect();
        retype(galaxy, r, (&makes, lose), &row, rng);
    }
}

/// Of `goods` (bit numbers), the one fewest worlds in region `r` make
/// (the lowest on a tie), so giving the region a gap changes the least.
fn fewest_producers(galaxy: &Galaxy, r: usize, makes: &[u32], goods: &[u32]) -> u32 {
    let in_region = |w: &&super::World| {
        galaxy.systems[usize::from(w.system)]
            .region
            .map(usize::from)
            == Some(r)
    };
    let producers = |g: u32| {
        galaxy
            .worlds
            .iter()
            .filter(in_region)
            .filter(|w| makes[usize::from(w.kind)] & 1 << g != 0)
            .count()
    };
    goods
        .iter()
        .copied()
        .min_by_key(|g| (producers(*g), *g))
        .unwrap_or(0)
}

/// Retypes every world in region `r` that makes a `lose` good.
fn retype(
    galaxy: &mut Galaxy,
    r: usize,
    (makes, lose): (&[u32], u32),
    row: &[u32],
    rng: &mut RngStream,
) {
    let in_region: Vec<bool> = galaxy
        .systems
        .iter()
        .map(|s| s.region.map(usize::from) == Some(r))
        .collect();
    for w in &mut galaxy.worlds {
        if in_region[usize::from(w.system)]
            && makes[usize::from(w.kind)] & lose != 0
            && let Some(k) = geom::weighted(rng, row).and_then(|k| u8::try_from(k).ok())
        {
            w.kind = k;
        }
    }
}

fn role_weight(w: &RoleWeights, role: RegionRole) -> u32 {
    match role {
        RegionRole::HomeCentral | RegionRole::HomeEdge => w.home,
        RegionRole::Starter => w.starter,
        RegionRole::Independent => w.independent,
    }
}
