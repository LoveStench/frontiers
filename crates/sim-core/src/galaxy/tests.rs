use std::collections::BTreeSet;

use sim_data::Content;

use super::*;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn galaxy(seed: u64) -> Galaxy {
    Galaxy::generate(&GenConfig::with_seed(seed), &content())
}

fn failed(g: &Galaxy, seed: u64) -> Vec<String> {
    g.check(&GenConfig::with_seed(seed), &content())
        .into_iter()
        .filter(|r| !r.pass)
        .map(|r| r.id)
        .collect()
}

#[test]
fn galaxy_same_seed_same_galaxy() {
    assert_eq!(galaxy(5), galaxy(5));
}

#[test]
fn galaxy_different_seed_differs() {
    assert_ne!(galaxy(5).systems, galaxy(6).systems);
}

#[test]
fn galaxy_default_seed_passes_every_rule() {
    let g = galaxy(1);
    assert!(
        failed(&g, 1).is_empty(),
        "{:?}",
        g.check(&GenConfig::with_seed(1), &content())
    );
    assert!(g.attempts >= 1);
}

#[test]
fn galaxy_has_three_homes_and_one_starter() {
    let g = galaxy(2);
    let count = |role: RegionRole| g.regions.iter().filter(|r| r.role == role).count();
    assert_eq!(count(RegionRole::HomeCentral), 1);
    assert_eq!(count(RegionRole::HomeEdge), 2);
    assert_eq!(count(RegionRole::Starter), 1);
    assert_eq!(count(RegionRole::Independent), 2);
}

#[test]
fn galaxy_capitals_belong_to_their_region() {
    let g = galaxy(3);
    for (r, region) in g.regions.iter().enumerate() {
        let capital = &g.systems[usize::from(region.capital)];
        assert_eq!(capital.region.map(usize::from), Some(r));
    }
}

#[test]
fn galaxy_lanes_are_ordered_and_unique() {
    let g = galaxy(4);
    let pairs: BTreeSet<(u16, u16)> = g.lanes.iter().map(|l| (l.a, l.b)).collect();
    assert_eq!(pairs.len(), g.lanes.len());
    assert!(g.lanes.iter().all(|l| l.a < l.b && l.hours > 0));
}

#[test]
fn galaxy_corridors_are_unclaimed_and_join_their_border() {
    let g = galaxy(7);
    let unclaimed: Vec<u16> = (0..g.systems.len())
        .filter(|&s| g.systems[s].region.is_none())
        .filter_map(|s| u16::try_from(s).ok())
        .collect();
    // Each border's corridor is a chain of one to three systems.
    assert!((g.borders.len()..=g.borders.len() * 3).contains(&unclaimed.len()));
    for s in unclaimed {
        let regions: BTreeSet<u16> = g
            .lanes_of(s)
            .filter_map(|(o, _)| g.systems[usize::from(o)].region)
            .collect();
        assert!(g.lanes_of(s).count() >= 2, "corridor {s} is a dead end");
        assert!(regions.len() <= 2, "corridor {s} touches {regions:?}");
    }
}

#[test]
fn galaxy_every_region_has_a_hub() {
    let g = galaxy(8);
    let hub = g.world_types.iter().position(|t| t == "hub");
    for r in 0..g.regions.len() {
        let has_hub = g.worlds.iter().any(|w| {
            Some(usize::from(w.kind)) == hub
                && g.systems[usize::from(w.system)].region.map(usize::from) == Some(r)
        });
        assert!(has_hub, "region {r} has no hub");
    }
}

#[test]
fn galaxy_system_names_are_unique_and_set() {
    let g = galaxy(9);
    let names: BTreeSet<&str> = g.systems.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names.len(), g.systems.len());
    assert!(g.systems.iter().all(|s| !s.name.is_empty()));
    assert!(
        g.worlds
            .iter()
            .all(|w| w.name.starts_with(&g.systems[usize::from(w.system)].name))
    );
}

#[test]
fn galaxy_region_named_after_capital() {
    let g = galaxy(10);
    for r in &g.regions {
        assert!(r.name.starts_with(&g.systems[usize::from(r.capital)].name));
    }
}

#[test]
fn galaxy_five_regions_and_extreme_sizes_generate() {
    let c = content();
    for (systems, regions) in [(60, 5), (90, 6), (120, 5)] {
        let config = GenConfig {
            seed: 11,
            systems,
            regions,
        };
        let g = Galaxy::generate(&config, &c);
        assert_eq!(g.systems.len(), usize::from(systems));
        assert_eq!(g.regions.len(), usize::from(regions));
    }
}

#[test]
fn rules_cut_lane_breaks_connected() {
    let mut g = galaxy(1);
    let corridor = (0..g.systems.len()).find(|&s| g.systems[s].region.is_none());
    let corridor = corridor.and_then(|s| u16::try_from(s).ok()).unwrap_or(0);
    g.lanes.retain(|l| l.a != corridor && l.b != corridor);
    assert!(failed(&g, 1).contains(&"connected".to_owned()));
}

#[test]
fn rules_direct_lane_between_regions_breaks_borders() {
    let mut g = galaxy(1);
    let (a, b) = (g.regions[0].capital, g.regions[1].capital);
    g.lanes.push(Lane {
        a: a.min(b),
        b: a.max(b),
        hours: 10,
    });
    assert!(failed(&g, 1).contains(&"borders".to_owned()));
}

#[test]
fn rules_long_lane_breaks_lanes() {
    let mut g = galaxy(1);
    g.lanes[0].hours = 99;
    assert!(failed(&g, 1).contains(&"lanes".to_owned()));
}

#[test]
fn rules_no_water_breaks_water() {
    let mut g = galaxy(1);
    let water = g.world_types.iter().position(|t| t == "water");
    let other = u8::try_from(
        g.world_types
            .iter()
            .position(|t| t == "mining")
            .unwrap_or(0),
    )
    .unwrap_or(0);
    for w in &mut g.worlds {
        if Some(usize::from(w.kind)) == water {
            w.kind = other;
        }
    }
    assert!(failed(&g, 1).contains(&"water".to_owned()));
}

#[test]
fn rules_no_farms_breaks_food() {
    let mut g = galaxy(1);
    let farm = g.world_types.iter().position(|t| t == "agricultural");
    let other = u8::try_from(
        g.world_types
            .iter()
            .position(|t| t == "mining")
            .unwrap_or(0),
    )
    .unwrap_or(0);
    for w in &mut g.worlds {
        if Some(usize::from(w.kind)) == farm {
            w.kind = other;
        }
    }
    assert!(failed(&g, 1).contains(&"food".to_owned()));
}

#[test]
fn galaxy_every_world_is_near_food_on_many_seeds() {
    let c = content();
    let limit = c.galaxy.generation.rules.food_hours;
    for seed in 1..=10 {
        assert_eq!(
            food::worlds_beyond(&galaxy(seed), &c, limit),
            0,
            "seed {seed}"
        );
    }
}

#[test]
fn rules_starter_without_borders_fails() {
    let mut g = galaxy(1);
    let starter = g.regions.iter().position(|r| r.role == RegionRole::Starter);
    let starter = starter.and_then(|s| u16::try_from(s).ok()).unwrap_or(0);
    g.borders.retain(|&(a, b)| a != starter && b != starter);
    assert!(failed(&g, 1).contains(&"starter".to_owned()));
}

#[test]
fn rules_too_many_chokepoints_fails() {
    let mut g = galaxy(1);
    for s in &mut g.systems {
        s.chokepoint = true;
    }
    assert!(failed(&g, 1).contains(&"chokepoints".to_owned()));
}

#[test]
fn rules_details_read_as_sentences() {
    let g = galaxy(1);
    let checks = g.check(&GenConfig::with_seed(1), &content());
    let ids: Vec<&str> = checks.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "size",
            "connected",
            "borders",
            "starter",
            "chokepoints",
            "water",
            "gaps",
            "supply",
            "food",
            "near_water",
            "lanes",
            "trips"
        ]
    );
    assert!(checks[0].detail.starts_with("60 systems in 6 regions"));
}

#[test]
fn hash_changes_with_galaxy() {
    let hash = |g: &Galaxy| {
        let mut h = StateHasher::new();
        g.hash_into(&mut h);
        h.finish()
    };
    let mut g = galaxy(1);
    let before = hash(&g);
    g.systems[0].chokepoint = !g.systems[0].chokepoint;
    assert_ne!(hash(&g), before);
}
