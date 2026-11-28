use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::{Faction, INDEPENDENT, place};
use crate::galaxy::Galaxy;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

struct Setup {
    m: Military,
    e: Economy,
    f: Vec<Faction>,
    g: Galaxy,
}

fn setup() -> Setup {
    let c = content();
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    Setup {
        m: Military::new(&c, 1),
        e: Economy::new(&g, &c, 1),
        f: place(&g, &c, 1),
        g,
    }
}

fn class(m: &Military, id: &str) -> u16 {
    let i = m.class_ids.iter().position(|c| c == id);
    u16::try_from(i.unwrap_or_else(|| panic!("no class {id}"))).unwrap_or(0)
}

/// World 0 stocked with plenty of every good to sell.
fn stocked(w: &mut Setup) {
    let world = &mut w.e.worlds[0];
    for g in 0..world.stock.len() {
        world.stock[g] = world.target(g) + 10_000;
    }
}

/// Faction 0 with one fleet of one ship of `id` at system `at`.
fn with_fleet(w: &mut Setup, id: &str, at: u16) {
    let c = class(&w.m, id);
    let ship = w.m.new_ship(c).unwrap_or_else(|| panic!("no ship"));
    let f = w.m.new_fleet(0, at);
    w.m.fleets[f].ships.push(ship);
    w.m.top_up(f, c);
}

fn none(_: u8, _: u16) -> bool {
    false
}

/// Everyone at war (fleets use munitions too).
fn war(_: u8) -> bool {
    true
}

#[test]
fn military_new_has_a_prototype_per_class() {
    let m = setup().m;
    assert_eq!(m.class_ids, ["corvette", "cruiser", "frigate"]);
    assert_eq!(m.prototypes.len(), 3);
    assert!(m.fleets.is_empty());
}

#[test]
fn ordered_ship_buys_its_goods_then_launches_into_a_new_fleet() {
    let mut w = setup();
    stocked(&mut w);
    let corvette = class(&w.m, "corvette");
    let before = w.f[0].treasury;
    let stock: u64 = w.e.worlds[0].stock.iter().sum();
    w.m.order(0, 0, (corvette, 100));
    let mut events = Vec::new();
    w.m.build_day(&mut w.e, &mut w.f, &mut events);
    assert!(w.f[0].treasury < before, "paid for the goods");
    assert!(
        w.e.worlds[0].stock.iter().sum::<u64>() < stock,
        "took them from the market"
    );
    let ready = w.m.yards[0].ready_day.unwrap_or(0);
    assert_eq!(
        ready,
        w.e.day + w.m.classes[usize::from(corvette)].build_days
    );
    w.e.day = ready;
    w.m.build_day(&mut w.e, &mut w.f, &mut events);
    assert!(w.m.yards.is_empty());
    assert_eq!(w.m.fleets.len(), 1);
    assert_eq!(w.m.fleets[0].ships.len(), 1);
    assert!(events.contains(&EventKind::ShipCommissioned {
        owner: 0,
        class: corvette
    }));
}

#[test]
fn yard_needs_scale_with_goods_pct_rounding_up() {
    let mut w = setup();
    let corvette = class(&w.m, "corvette");
    w.m.order(0, 0, (corvette, 70));
    let full = w.m.builds[usize::from(corvette)].clone();
    let needs = w.m.yard_needs(&w.m.yards[0]);
    for ((g, want), (h, need)) in full.iter().zip(&needs) {
        assert_eq!(g, h);
        assert_eq!(u64::from(*need), (u64::from(*want) * 70).div_ceil(100));
    }
}

#[test]
fn manpower_fleets_take_extra_ships() {
    let mut w = setup();
    stocked(&mut w);
    let corvette = class(&w.m, "corvette");
    let max = usize::try_from(w.m.tuning.ships_max).unwrap_or(0);
    w.m.tuning.fleets_max = 1;
    let extra = w.f[0].traits.manpower.map_or(0, |m| m.extra_ships);
    assert!(extra > 0, "faction 0 (Cromdar) has manpower");
    let mut events = Vec::new();
    for _ in 0..max + 1 {
        w.m.order(0, 0, (corvette, 100));
    }
    for _ in 0..60 {
        w.m.build_day(&mut w.e, &mut w.f, &mut events);
        stocked(&mut w);
        w.e.day += 1;
    }
    assert_eq!(w.m.fleets.len(), 1);
    assert_eq!(w.m.fleets[0].ships.len(), max + 1, "one past ships_max");
}

#[test]
fn grant_fleets_gives_full_supplied_fleets_of_the_strongest_class() {
    let mut w = setup();
    let fleets = w.m.tuning.fleets_max;
    w.m.grant_fleets(1, 3, fleets);
    let strongest = (0..w.m.classes.len())
        .map(|c| w.m.classes[c].strength)
        .max()
        .unwrap_or(0);
    let ships = w.m.tuning.ships_max;
    assert_eq!(w.m.fleets_of(1).count(), fleets as usize);
    assert_eq!(w.m.strength_of(1), strongest * ships * fleets);
    assert!(
        w.m.fleets
            .iter()
            .all(|f| f.system() == Some(3) && !f.stores.is_empty())
    );
}

#[test]
fn grant_fleets_zero_gives_nothing() {
    let mut w = setup();
    w.m.grant_fleets(1, 3, 0);
    assert!(w.m.fleets.is_empty());
}

#[test]
fn yard_with_nothing_on_sale_waits() {
    let mut w = setup();
    for g in 0..w.e.worlds[0].stock.len() {
        w.e.worlds[0].stock[g] = 0;
    }
    w.m.order(0, 0, (0, 100));
    w.m.build_day(&mut w.e, &mut w.f, &mut Vec::new());
    assert!(w.m.yards[0].ready_day.is_none());
}

#[test]
fn copies_of_a_class_get_their_own_random_streams() {
    let mut w = setup();
    let a = w.m.new_ship(0).unwrap_or_else(|| panic!("ship"));
    let b = w.m.new_ship(0).unwrap_or_else(|| panic!("ship"));
    assert_ne!(a.ship, b.ship);
}

#[test]
fn fleet_sets_off_for_its_station_and_arrives_at_its_speed() {
    let mut w = setup();
    let (a, b) = (w.g.lanes[0].a, w.g.lanes[0].b);
    with_fleet(&mut w, "cruiser", a);
    w.m.fleets[0].station = b;
    w.m.move_hour(&w.e, 0);
    let pct = w.m.classes[usize::from(class(&w.m, "cruiser"))].speed_pct;
    let hours = u64::from(w.e.lane_hours(a, b)) * u64::from(pct) / 100;
    let under_way = matches!(w.m.fleets[0].place, FleetPlace::Moving { to, arrive, .. } if to == b && arrive == hours);
    assert!(under_way, "{:?}", w.m.fleets[0].place);
    w.m.move_hour(&w.e, hours);
    assert_eq!(w.m.fleets[0].system(), Some(b));
}

#[test]
fn fleet_without_supply_starves_and_loses_ships() {
    let mut w = setup();
    with_fleet(&mut w, "corvette", 0);
    w.m.fleets[0].stores.clear();
    let control = vec![INDEPENDENT; w.e.worlds.len()];
    let mut events = Vec::new();
    for _ in 0..w.m.tuning.starve_days {
        w.m.supply_day(&mut w.e, (&mut w.f, &control), (&none, &war), &mut events);
    }
    assert!(w.m.fleets.is_empty(), "its only ship was lost");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::ShipLost { starved: true, .. }))
    );
}

#[test]
fn fleet_resupplies_from_its_owners_world_in_reach() {
    let mut w = setup();
    stocked(&mut w);
    let home = w.e.world_systems()[0];
    with_fleet(&mut w, "corvette", home);
    w.m.fleets[0].stores.clear();
    let mut control = vec![INDEPENDENT; w.e.worlds.len()];
    control[0] = 0;
    w.m.supply_day(
        &mut w.e,
        (&mut w.f, &control),
        (&none, &war),
        &mut Vec::new(),
    );
    for (g, per_day) in w.m.daily_need(0) {
        let have = w.m.fleets[0]
            .stores
            .iter()
            .find(|(k, _)| *k == g)
            .map_or(0, |s| s.1);
        assert_eq!(have, per_day * w.m.tuning.supply_days, "good {g}");
    }
    assert_eq!(w.m.fleets[0].hungry_days, 1);
}

#[test]
fn fleet_cannot_resupply_through_a_blockade() {
    let mut w = setup();
    stocked(&mut w);
    let home = w.e.world_systems()[0];
    with_fleet(&mut w, "corvette", home);
    w.m.fleets[0].stores.clear();
    let mut control = vec![INDEPENDENT; w.e.worlds.len()];
    control[0] = 0;
    let blocked = |_: u8, _: u16| true;
    w.m.supply_day(
        &mut w.e,
        (&mut w.f, &control),
        (&blocked, &war),
        &mut Vec::new(),
    );
    assert!(w.m.fleets[0].stores.iter().all(|(_, u)| *u == 0));
}
