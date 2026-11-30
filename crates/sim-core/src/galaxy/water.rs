//! Water within reach (DESIGN.md §14b, Draft 68): for every system with
//! worlds, the worlds within `rules.water_hours` must together make at least
//! `rules.water_near_pct` % of the water they need (at mid-range
//! populations). Measured over 100 seeds, worlds thirsty for a tenth of
//! their first ten years sat where it was low, and none above 125%.
//! After the gaps and farms are made the generator retypes worlds, one at a
//! time, worst system first, until the rule holds.

use std::cmp::Reverse;

use sim_data::Content;

use super::Galaxy;
use super::food::{food_kinds, hours_from, is_fixed};
use super::gaps::{important_bits, makes_bits, region_gaps, region_of};
use crate::economy::world::{Rates, daily};

/// The good every neighbourhood must make enough of.
const WATER_GOOD: &str = "water";

/// What the rule is judged on: each type's daily water (made, needed), and
/// which worlds each system counts as near.
struct Waters {
    flows: Vec<(u64, u64)>,
    /// World indices within reach, by system (empty without worlds).
    near: Vec<Vec<usize>>,
    pct: u64,
}

impl Waters {
    fn new(galaxy: &Galaxy, content: &Content) -> Self {
        let rules = &content.galaxy.generation.rules;
        Self {
            flows: flows(galaxy, content),
            near: near(galaxy, rules.water_hours),
            pct: u64::from(rules.water_near_pct),
        }
    }

    /// The % of their need for water that the worlds near system `s` make,
    /// if it has worlds and they need any.
    fn cover(&self, galaxy: &Galaxy, s: usize) -> Option<u64> {
        let (made, needed) = self.near[s].iter().fold((0, 0), |(m, n), &w| {
            let (a, b) = self.flows[usize::from(galaxy.worlds[w].kind)];
            (m + a, n + b)
        });
        (made * 100).checked_div(needed)
    }

    /// The driest system under the limit that is not in `passed` (the
    /// lowest index on a tie).
    fn driest(&self, galaxy: &Galaxy, passed: &[bool]) -> Option<usize> {
        (0..self.near.len())
            .filter(|&s| !passed[s])
            .filter_map(|s| Some((self.cover(galaxy, s)?, s)))
            .filter(|&(cover, _)| cover < self.pct)
            .min()
            .map(|(_, s)| s)
    }
}

/// Each world type's daily water (made, needed) at mid-range population.
fn flows(galaxy: &Galaxy, content: &Content) -> Vec<(u64, u64)> {
    let g = content.economy.goods.keys().position(|g| g == WATER_GOOD);
    Rates::for_types(&galaxy.world_types, &content.economy)
        .iter()
        .map(|r| {
            let people = u64::from(r.population[0] + r.population[1]) * 500;
            g.map_or((0, 0), |g| {
                (daily(r.makes[g], people), daily(r.needs[g], people))
            })
        })
        .collect()
}

/// For each system with worlds, every world within `limit` hours.
fn near(galaxy: &Galaxy, limit: u32) -> Vec<Vec<usize>> {
    let mut peopled = vec![false; galaxy.systems.len()];
    for w in &galaxy.worlds {
        peopled[usize::from(w.system)] = true;
    }
    (0..galaxy.systems.len())
        .map(|s| {
            if !peopled[s] {
                return Vec::new();
            }
            let hours = hours_from(galaxy, &[u16::try_from(s).unwrap_or(u16::MAX)]);
            (0..galaxy.worlds.len())
                .filter(|&w| {
                    hours[usize::from(galaxy.worlds[w].system)].is_some_and(|h| h <= limit)
                })
                .collect()
        })
        .collect()
}

/// Retypes worlds until every system has water near. A system no retyping
/// can help is passed over, and the `near_water` rule then rejects the try.
pub fn bring_water_near(galaxy: &mut Galaxy, content: &Content) {
    let waters = Waters::new(galaxy, content);
    let mut passed = vec![false; galaxy.systems.len()];
    while let Some(s) = waters.driest(galaxy, &passed) {
        match best_change(galaxy, content, &waters, s) {
            Some((world, kind)) => galaxy.worlds[world].kind = kind,
            None => passed[s] = true,
        }
    }
}

/// Systems without enough water near.
#[must_use]
pub fn dry_systems(galaxy: &Galaxy, content: &Content) -> usize {
    let waters = Waters::new(galaxy, content);
    (0..waters.near.len())
        .filter_map(|s| waters.cover(galaxy, s))
        .filter(|&cover| cover < waters.pct)
        .count()
}

/// The retyping near system `s` that costs the fewest important goods, and
/// of those adds the most water, as (world, type): the first on a tie, and
/// never of a farm, a hub or a water world, nor one that leaves its region
/// without a gap.
fn best_change(
    galaxy: &Galaxy,
    content: &Content,
    waters: &Waters,
    s: usize,
) -> Option<(usize, u8)> {
    let farms = food_kinds(galaxy, content);
    let kinds = water_kinds(galaxy, waters);
    let net = |k: u8| {
        let (made, needed) = waters.flows[usize::from(k)];
        i128::from(made) * 100 - i128::from(needed) * i128::from(waters.pct)
    };
    let makes = makes_bits(galaxy, &content.economy);
    let important = important_bits(&content.economy);
    let mut changes: Vec<(u32, Reverse<i128>, usize, u8)> = Vec::new();
    for &w in &waters.near[s] {
        let old = galaxy.worlds[w].kind;
        if is_fixed(galaxy, usize::from(old)) || farms & 1 << old != 0 {
            continue;
        }
        let gains = kinds.iter().map(|&k| {
            let lost = makes[usize::from(old)] & important & !makes[usize::from(k)];
            (lost.count_ones(), Reverse(net(k) - net(old)), w, k)
        });
        changes.extend(gains.filter(|c| c.1.0 > 0));
    }
    changes.sort_unstable();
    changes
        .into_iter()
        .find(|&(_, _, w, k)| keeps_gap(galaxy, content, (w, k)))
        .map(|(_, _, w, k)| (w, k))
}

/// Whether world `w`'s region still lacks an important good if it became
/// a `kind`.
fn keeps_gap(galaxy: &Galaxy, content: &Content, (w, kind): (usize, u8)) -> bool {
    let Some(r) = region_of(galaxy, &galaxy.worlds[w]) else {
        return true;
    };
    let mut trial = galaxy.clone();
    trial.worlds[w].kind = kind;
    region_gaps(&trial, &content.economy)[r] != 0
}

/// World types that make water and are not placed by hand.
fn water_kinds(galaxy: &Galaxy, waters: &Waters) -> Vec<u8> {
    (0..waters.flows.len())
        .filter(|&k| waters.flows[k].0 > 0 && !is_fixed(galaxy, k))
        .filter_map(|k| u8::try_from(k).ok())
        .collect()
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

    /// Seed 1's galaxy with region 0 all of `id`.
    fn region_of_one(id: &str) -> Galaxy {
        let mut g = Galaxy::generate(&GenConfig::with_seed(1), &content());
        let k = kind(&g, id);
        for w in 0..g.worlds.len() {
            if region_of(&g, &g.worlds[w]) == Some(0) {
                g.worlds[w].kind = k;
            }
        }
        g
    }

    #[test]
    fn bring_water_near_waters_a_dry_region() {
        let c = content();
        let mut g = region_of_one("industrial");
        assert!(dry_systems(&g, &c) > 0);
        bring_water_near(&mut g, &c);
        assert_eq!(dry_systems(&g, &c), 0);
        assert_ne!(region_gaps(&g, &c.economy)[0], 0, "it still has a gap");
    }

    #[test]
    fn bring_water_near_leaves_a_watered_galaxy_alone() {
        let c = content();
        let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
        let mut again = g.clone();
        bring_water_near(&mut again, &c);
        assert_eq!(again, g);
    }

    #[test]
    fn bring_water_near_never_retypes_hubs_and_stops() {
        let c = content();
        let mut g = region_of_one("hub");
        let hubs = |g: &Galaxy| {
            let hub = kind(g, "hub");
            g.worlds.iter().filter(|w| w.kind == hub).count()
        };
        let before = hubs(&g);
        bring_water_near(&mut g, &c);
        assert_eq!(hubs(&g), before);
        assert!(dry_systems(&g, &c) > 0, "the rule rejects it");
    }

    #[test]
    fn near_counts_the_system_itself_at_zero_hours() {
        let g = Galaxy::generate(&GenConfig::with_seed(1), &content());
        let near = near(&g, 0);
        let home = usize::from(g.worlds[0].system);
        assert!(near[home].contains(&0));
        assert!(
            near[home]
                .iter()
                .all(|&w| usize::from(g.worlds[w].system) == home)
        );
    }

    #[test]
    fn best_change_never_takes_a_farm() {
        let c = content();
        let mut g = Galaxy::generate(&GenConfig::with_seed(1), &c);
        let farm = kind(&g, "agricultural");
        g.worlds.iter_mut().for_each(|w| w.kind = farm);
        let waters = Waters::new(&g, &c);
        let s = usize::from(g.worlds[0].system);
        assert_eq!(best_change(&g, &c, &waters, s), None);
    }
}
