//! Food within reach (DESIGN.md §14b, Draft 54): every world must be within
//! `rules.food_hours` of a world that makes food. Beyond about two days
//! people starved however traders planned (Stage 6b), so after the gaps are
//! made the generator gives the system farthest from food a farm, one world
//! at a time, until every system is close enough.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use sim_data::Content;
use sim_data::galaxy::{HUB_TYPE, WATER_TYPE};

use super::Galaxy;
use super::gaps::makes_bits;
use super::routes::adjacency;

/// The good whose makers every world must be near.
pub const FOOD_GOOD: &str = "food";

/// World types (galaxy order) that make food, as a bitset by type index.
#[must_use]
pub fn food_kinds(galaxy: &Galaxy, content: &Content) -> u32 {
    let Some(food) = content.economy.goods.keys().position(|g| g == FOOD_GOOD) else {
        return 0;
    };
    makes_bits(galaxy, &content.economy)
        .iter()
        .enumerate()
        .filter(|(_, bits)| *bits & 1 << food != 0)
        .fold(0, |kinds, (k, _)| kinds | 1 << k)
}

/// Hours from each system to the nearest system with a world of a kind in
/// `kinds` (`None` where none can be reached).
#[must_use]
pub fn hours_to_food(galaxy: &Galaxy, kinds: u32) -> Vec<Option<u32>> {
    let makers = galaxy.worlds.iter().filter(|w| kinds & 1 << w.kind != 0);
    let systems: Vec<u16> = makers.map(|w| w.system).collect();
    hours_from(galaxy, &systems)
}

/// Hours from each system to the nearest of `starts` (`None` where none can
/// be reached).
pub(super) fn hours_from(galaxy: &Galaxy, starts: &[u16]) -> Vec<Option<u32>> {
    let adj = adjacency(galaxy);
    let mut best: Vec<Option<u32>> = vec![None; galaxy.systems.len()];
    let mut queue = BinaryHeap::new();
    for &s in starts {
        best[usize::from(s)] = Some(0);
        queue.push(Reverse((0u32, s)));
    }
    while let Some(Reverse((hours, at))) = queue.pop() {
        if best[usize::from(at)].is_some_and(|b| b < hours) {
            continue;
        }
        for &(next, step) in &adj[usize::from(at)] {
            let total = hours.saturating_add(step);
            if best[usize::from(next)].is_none_or(|b| b > total) {
                best[usize::from(next)] = Some(total);
                queue.push(Reverse((total, next)));
            }
        }
    }
    best
}

/// Retypes worlds into farms until every world is within reach of food.
/// A system with no world that may become a farm (only a hub and water) is
/// passed over, and the `food` rule then rejects the try.
pub fn bring_food_near(galaxy: &mut Galaxy, content: &Content) {
    let kinds = food_kinds(galaxy, content);
    let Some(farm) = farm_kind(galaxy, kinds) else {
        return;
    };
    let limit = content.galaxy.generation.rules.food_hours;
    let mut passed = vec![false; galaxy.systems.len()];
    while let Some(system) = farthest_from_food(galaxy, kinds, limit, &passed) {
        match convertible(galaxy, system) {
            Some(w) => galaxy.worlds[w].kind = farm,
            None => passed[usize::from(system)] = true,
        }
    }
}

/// The first food-making type that is not placed by hand (hub, water).
fn farm_kind(galaxy: &Galaxy, kinds: u32) -> Option<u8> {
    (0..galaxy.world_types.len())
        .filter(|&k| kinds & 1 << k != 0)
        .find(|&k| !is_fixed(galaxy, k))
        .and_then(|k| u8::try_from(k).ok())
}

pub(super) fn is_fixed(galaxy: &Galaxy, kind: usize) -> bool {
    let id = &galaxy.world_types[kind];
    id == HUB_TYPE || id == WATER_TYPE
}

/// The system with worlds that is farthest beyond `limit` hours from food
/// (unreachable counts as farthest; lowest index on a tie).
fn farthest_from_food(galaxy: &Galaxy, kinds: u32, limit: u32, passed: &[bool]) -> Option<u16> {
    let hours = hours_to_food(galaxy, kinds);
    let mut peopled = vec![false; galaxy.systems.len()];
    for w in &galaxy.worlds {
        peopled[usize::from(w.system)] = true;
    }
    (0..galaxy.systems.len())
        .filter(|&s| peopled[s] && !passed[s])
        .filter(|&s| hours[s].is_none_or(|h| h > limit))
        .max_by_key(|&s| (hours[s].map_or(u64::MAX, u64::from), Reverse(s)))
        .and_then(|s| u16::try_from(s).ok())
}

/// The world in `system` to turn into a farm: the last one that is not a
/// hub or water world.
fn convertible(galaxy: &Galaxy, system: u16) -> Option<usize> {
    (0..galaxy.worlds.len()).rev().find(|&w| {
        galaxy.worlds[w].system == system && !is_fixed(galaxy, usize::from(galaxy.worlds[w].kind))
    })
}

/// Worlds farther than `limit` hours from food (or cut off from it).
#[must_use]
pub fn worlds_beyond(galaxy: &Galaxy, content: &Content, limit: u32) -> usize {
    let hours = hours_to_food(galaxy, food_kinds(galaxy, content));
    galaxy
        .worlds
        .iter()
        .filter(|w| hours[usize::from(w.system)].is_none_or(|h| h > limit))
        .count()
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

    /// Seed 1's galaxy with every world turned into `id`.
    fn all_of(id: &str) -> Galaxy {
        let mut g = Galaxy::generate(&GenConfig::with_seed(1), &content());
        let k = kind(&g, id);
        for w in &mut g.worlds {
            w.kind = k;
        }
        g
    }

    #[test]
    fn food_kinds_is_the_farm_type_only() {
        let g = all_of("mining");
        assert_eq!(food_kinds(&g, &content()), 1 << kind(&g, "agricultural"));
    }

    #[test]
    fn hours_to_food_is_zero_at_a_farm_and_lane_hours_next_door() {
        let mut g = all_of("mining");
        let lane = g.lanes[0];
        let w = (0..g.worlds.len()).find(|&w| g.worlds[w].system == lane.a);
        g.worlds[w.unwrap_or(0)].kind = kind(&g, "agricultural");
        let hours = hours_to_food(&g, food_kinds(&g, &content()));
        assert_eq!(hours[usize::from(lane.a)], Some(0));
        assert!(hours[usize::from(lane.b)].is_some_and(|h| h <= lane.hours));
    }

    #[test]
    fn hours_to_food_without_farms_is_unreachable() {
        let g = all_of("mining");
        let hours = hours_to_food(&g, food_kinds(&g, &content()));
        assert!(hours.iter().all(Option::is_none));
    }

    #[test]
    fn bring_food_near_puts_every_world_within_reach() {
        let mut g = all_of("mining");
        let c = content();
        let limit = c.galaxy.generation.rules.food_hours;
        assert!(worlds_beyond(&g, &c, limit) > 0);
        bring_food_near(&mut g, &c);
        assert_eq!(worlds_beyond(&g, &c, limit), 0);
    }

    #[test]
    fn bring_food_near_never_retypes_hubs_or_water_and_stops() {
        let mut g = all_of("hub");
        let before = g.worlds.clone();
        bring_food_near(&mut g, &content());
        assert_eq!(g.worlds, before);
    }

    #[test]
    fn convertible_picks_the_last_ordinary_world_in_the_system() {
        let mut g = all_of("mining");
        let system = g.worlds[0].system;
        let in_system: Vec<usize> = (0..g.worlds.len())
            .filter(|&w| g.worlds[w].system == system)
            .collect();
        let last = *in_system.last().unwrap_or(&0);
        assert_eq!(convertible(&g, system), Some(last));
        g.worlds[last].kind = kind(&g, "water");
        assert_ne!(convertible(&g, system), Some(last));
    }
}
