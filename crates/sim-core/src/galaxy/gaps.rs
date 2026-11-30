//! Starting gaps (DESIGN.md §5b-2): every region lacks at least one
//! important good, so trade has a reason to exist. After worlds are typed,
//! a region that makes every important good loses the one it has fewest
//! producers of, among those whose loss leaves each of its own food and
//! water no lower than `gaps.staple_cover_pct` of its need (or where it
//! already was, if lower; Stage 6b): those worlds are retyped to something
//! else the region's role allows.

use sim_data::Content;
use sim_data::economy::EconomyContent;
use sim_data::galaxy::{HUB_TYPE, RoleWeights, WATER_TYPE};

use super::geom;
use super::{Galaxy, RegionRole};
use crate::economy::world::{Rates, daily};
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
    let staples = Staples::new(galaxy, &content.economy);
    for (r, gap) in gaps.into_iter().enumerate() {
        if gap != 0 {
            continue;
        }
        let goods: Vec<u32> = (0..32).filter(|n| important & 1 << n != 0).collect();
        if goods.is_empty() {
            return;
        }
        let lose = 1 << choose_gap(galaxy, r, &makes, &goods, &staples);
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

/// Of `goods` (bit numbers), region `r`'s gap: the one fewest of its worlds
/// make (the lowest on a tie), so the gap changes the least, among those
/// that do its staples no harm; if every one does, the least harmful.
fn choose_gap(galaxy: &Galaxy, r: usize, makes: &[u32], goods: &[u32], staples: &Staples) -> u32 {
    let in_region = |w: &&super::World| region_of(galaxy, w) == Some(r);
    let producers = |g: u32| {
        galaxy
            .worlds
            .iter()
            .filter(in_region)
            .filter(|w| makes[usize::from(w.kind)] & 1 << g != 0)
            .count()
    };
    let mut order = goods.to_vec();
    order.sort_by_key(|g| (producers(*g), *g));
    let before = staples.covers(galaxy, r, makes, 0);
    let harm = |g: u32| staples.harm(&before, &staples.covers(galaxy, r, makes, 1 << g));
    order.iter().copied().min_by_key(|&g| harm(g)).unwrap_or(0)
}

pub(super) fn region_of(galaxy: &Galaxy, w: &super::World) -> Option<usize> {
    galaxy.systems[usize::from(w.system)]
        .region
        .map(usize::from)
}

/// Each world type's daily make and need of each staple (the goods people
/// need) at mid-range population, and how much of its own need a region
/// must keep making.
struct Staples {
    /// `flows[kind][staple]` = (made, needed).
    flows: Vec<Vec<(u64, u64)>>,
    cover_pct: u64,
}

impl Staples {
    fn new(galaxy: &Galaxy, economy: &EconomyContent) -> Self {
        let rates = Rates::for_types(&galaxy.world_types, economy);
        let ids: Vec<usize> = economy
            .goods
            .keys()
            .enumerate()
            .filter(|(_, g)| economy.tuning.population.needs.contains_key(*g))
            .map(|(i, _)| i)
            .collect();
        let flows = rates
            .iter()
            .map(|r| {
                let people = u64::from(r.population[0] + r.population[1]) * 500;
                let flow = |&g: &usize| (daily(r.makes[g], people), daily(r.needs[g], people));
                ids.iter().map(flow).collect()
            })
            .collect();
        Self {
            flows,
            cover_pct: u64::from(economy.tuning.gaps.staple_cover_pct),
        }
    }

    /// How far below `cover_pct` (or below where it was, if lower) a gap
    /// pushes each staple, summed: 0 when it does no harm.
    fn harm(&self, before: &[u64], after: &[u64]) -> u64 {
        before
            .iter()
            .zip(after)
            .map(|(b, a)| (*b).min(self.cover_pct).saturating_sub(*a))
            .sum()
    }

    /// Per staple, the % of its own need region `r` makes if its worlds
    /// making a `lose` good made nothing (`u64::MAX` if it needs none).
    fn covers(&self, galaxy: &Galaxy, r: usize, makes: &[u32], lose: u32) -> Vec<u64> {
        let staples = self.flows.first().map_or(0, Vec::len);
        let worlds: Vec<usize> = galaxy
            .worlds
            .iter()
            .filter(|w| region_of(galaxy, w) == Some(r))
            .map(|w| usize::from(w.kind))
            .collect();
        (0..staples)
            .map(|k| {
                let (mut made, mut needed) = (0, 0);
                for &kind in &worlds {
                    let (m, n) = self.flows[kind][k];
                    if makes[kind] & lose == 0 {
                        made += m;
                    }
                    needed += n;
                }
                (made * 100).checked_div(needed).unwrap_or(u64::MAX)
            })
            .collect()
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GenConfig;

    fn content() -> Content {
        Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn kind(g: &Galaxy, id: &str) -> u8 {
        let k = g.world_types.iter().position(|t| t == id);
        u8::try_from(k.unwrap_or_else(|| panic!("no type {id}"))).unwrap_or(0)
    }

    fn good(c: &Content, id: &str) -> u32 {
        let i = c.economy.goods.keys().position(|g| g == id);
        u32::try_from(i.unwrap_or_else(|| panic!("no good {id}"))).unwrap_or(0)
    }

    /// Seed 1's galaxy with region 0's worlds typed in turn from `kinds`
    /// (the last repeating), and the important goods as bit numbers.
    fn region_of_kinds(kinds: &[&str]) -> (Galaxy, Content, Vec<u32>) {
        let c = content();
        let mut g = Galaxy::generate(&GenConfig::with_seed(1), &c);
        let in_region: Vec<usize> = (0..g.worlds.len())
            .filter(|&w| region_of(&g, &g.worlds[w]) == Some(0))
            .collect();
        for (n, &w) in in_region.iter().enumerate() {
            g.worlds[w].kind = kind(&g, kinds[n.min(kinds.len() - 1)]);
        }
        let important = important_bits(&c.economy);
        let goods = (0..32).filter(|n| important & 1 << n != 0).collect();
        (g, c, goods)
    }

    #[test]
    fn choose_gap_takes_the_good_fewest_worlds_make() {
        // One mine, two factories, then farms that make plenty of water:
        // losing the mine does no harm, and fuel has fewest producers.
        let kinds = ["mining", "industrial", "industrial", "agricultural"];
        let (g, c, goods) = region_of_kinds(&kinds);
        let staples = Staples::new(&g, &c.economy);
        let makes = makes_bits(&g, &c.economy);
        assert_eq!(
            choose_gap(&g, 0, &makes, &goods, &staples),
            good(&c, "fuel")
        );
    }

    #[test]
    fn choose_gap_never_takes_the_regions_water() {
        // The only water is the one mine: losing fuel would leave none.
        let (g, c, goods) = region_of_kinds(&["mining", "industrial"]);
        let staples = Staples::new(&g, &c.economy);
        let makes = makes_bits(&g, &c.economy);
        let gap = choose_gap(&g, 0, &makes, &goods, &staples);
        assert_ne!(gap, good(&c, "fuel"));
    }

    #[test]
    fn choose_gap_with_only_harmful_gaps_still_gives_one() {
        let (g, c, _) = region_of_kinds(&["mining", "industrial"]);
        let staples = Staples::new(&g, &c.economy);
        let makes = makes_bits(&g, &c.economy);
        let fuel = good(&c, "fuel");
        assert_eq!(choose_gap(&g, 0, &makes, &[fuel], &staples), fuel);
    }

    #[test]
    fn covers_counts_only_the_worlds_left_making() {
        let (g, c, _) = region_of_kinds(&["mining", "industrial"]);
        let staples = Staples::new(&g, &c.economy);
        let makes = makes_bits(&g, &c.economy);
        let water = 1; // staples in goods order: food, water
        let fuel = 1 << good(&c, "fuel");
        assert!(staples.covers(&g, 0, &makes, 0)[water] > 0);
        assert_eq!(staples.covers(&g, 0, &makes, fuel)[water], 0);
    }

    #[test]
    fn harm_counts_only_falls_below_the_cover_or_the_start() {
        let (g, c, _) = region_of_kinds(&["mining"]);
        let mut staples = Staples::new(&g, &c.economy);
        staples.cover_pct = 100;
        assert_eq!(staples.harm(&[300, 50], &[150, 50]), 0);
        assert_eq!(staples.harm(&[300, 50], &[80, 40]), 30);
    }
}
