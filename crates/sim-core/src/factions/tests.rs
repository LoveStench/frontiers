use sim_beliefs::observe::Sighting;
use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::galaxy::RegionRole;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn galaxy() -> Galaxy {
    Galaxy::generate(&GenConfig::with_seed(1), &content())
}

fn seen(world: u16, day: u32) -> Sighting {
    Sighting {
        world,
        system: 0,
        day,
        stock: vec![1],
        target: vec![1],
        needed: 0,
        people: 10,
        short: 0,
        met_pct: 100,
        influence: Vec::new(),
        forces: Vec::new(),
        board: [0; 4],
    }
}

#[test]
fn place_puts_each_major_on_its_home_region_capital() {
    let g = galaxy();
    let f = place(&g, &content(), 1);
    let ids: Vec<&str> = f.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["cromdar", "federation", "merchants"]);
    for faction in &f {
        let region = &g.regions[usize::from(faction.region)];
        assert_eq!(faction.hub, region.capital);
    }
    let fed = &f[1];
    assert_eq!(
        g.regions[usize::from(fed.region)].role,
        RegionRole::HomeCentral
    );
    assert_ne!(
        f[0].region, f[2].region,
        "the two edge factions share a region"
    );
}

#[test]
fn place_starts_knowing_nothing() {
    let f = place(&galaxy(), &content(), 1);
    assert!(
        f.iter()
            .all(|f| f.beliefs.worlds.iter().all(Option::is_none))
    );
}

#[test]
fn place_skips_a_faction_with_no_free_home() {
    let mut g = galaxy();
    for r in &mut g.regions {
        if r.role == RegionRole::HomeEdge {
            r.role = RegionRole::Independent;
        }
    }
    let f = place(&g, &content(), 1);
    let ids: Vec<&str> = f.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["federation"]);
}

#[test]
fn deliver_teaches_only_factions_with_a_hub_there() {
    let mut f = place(&galaxy(), &content(), 1);
    let hub = f[1].hub;
    deliver(&mut f, hub, (&[seen(3, 7)], &[(4, 6)]), 9);
    assert!(f[1].beliefs.worlds[3].is_some());
    assert!(f[0].beliefs.worlds[3].is_none() && f[2].beliefs.worlds[3].is_none());
}

#[test]
fn deliver_elsewhere_teaches_nobody() {
    let mut f = place(&galaxy(), &content(), 1);
    let elsewhere = (0..u16::MAX)
        .find(|s| f.iter().all(|f| f.hub != *s))
        .unwrap_or(0);
    deliver(&mut f, elsewhere, (&[seen(3, 7)], &[(4, 6)]), 9);
    assert!(f.iter().all(|f| f.beliefs.worlds[3].is_none()));
}

#[test]
fn effective_drives_stalled_growth_expands_harder() {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
    let mut f = place(&g, &c, 1);
    f[2].drives = [50, 50, 50];
    f[2].leader.tilt = [0; 3];
    assert_eq!(f[2].effective_drives(729), [50, 50, 50]);
    assert_eq!(f[2].effective_drives(730), [70, 50, 50]);
}
