use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::economy::Economy;
use crate::factions::INDEPENDENT;
use crate::fleets::{FleetPlace, Military};
use crate::galaxy::Galaxy;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn tuning() -> WarTuning {
    content().faction_tuning.war
}

#[test]
fn declare_starts_one_war_between_two_factions() {
    let mut w = Wars::default();
    assert_eq!(
        w.declare(2, 0, 10),
        Some(EventKind::WarDeclared { by: 2, on: 0 })
    );
    assert!(w.at_war(0, 2) && w.at_war(2, 0));
    assert_eq!(w.declare(0, 2, 11), None, "already at war");
    assert_eq!(w.declare(1, 1, 11), None, "not on itself");
    assert_eq!(w.enemies_of(2), vec![0]);
}

#[test]
fn peace_ends_the_war_and_a_truce_follows() {
    let t = tuning();
    let mut w = Wars::default();
    w.declare(0, 1, 10);
    assert_eq!(
        w.make_peace(1, 0, 40, &t),
        Some(EventKind::PeaceMade {
            a: 0,
            b: 1,
            days: 30
        })
    );
    assert!(!w.at_war(0, 1));
    assert!(w.in_truce(0, 1, 41));
    assert_eq!(w.declare(0, 1, 41), None, "truce holds");
    assert!(w.declare(0, 1, 40 + t.truce_days).is_some(), "truce over");
}

#[test]
fn weariness_grows_daily_and_with_losses() {
    let t = tuning();
    let mut w = Wars::default();
    w.declare(0, 1, 0);
    w.daily();
    w.losses(0, 2, &t);
    assert_eq!(w.weariness(0, 1), 1 + 2 * t.loss_weariness);
    assert_eq!(w.weariness(1, 0), 1);
    assert_eq!(w.weariness(0, 2), 0);
}

/// A military with fleets of `ships` cruisers for 0 and corvettes for 1,
/// both at system 0.
fn armed(c: &Content, cruisers: usize, corvettes: usize) -> Military {
    let mut m = Military::new(c, 1);
    let class = |id: &str| {
        u16::try_from(m.class_ids.iter().position(|k| k == id).unwrap_or(0)).unwrap_or(0)
    };
    let (cruiser, corvette) = (class("cruiser"), class("corvette"));
    for (owner, class, n) in [(0, cruiser, cruisers), (1, corvette, corvettes)] {
        let f = m.new_fleet(owner, 0);
        for _ in 0..n {
            let ship = m.new_ship_for_test(class);
            m.fleets[f].ships.push(ship);
        }
    }
    m
}

#[test]
fn battle_between_enemies_costs_the_weaker_side_ships() {
    let c = content();
    let mut m = armed(&c, 2, 2);
    let mut w = Wars::default();
    w.declare(0, 1, 0);
    let mut events = Vec::new();
    let _ = battle::battles(&mut m, &mut w, &tuning(), 1, &mut events);
    let lost_b = events
        .iter()
        .filter(|e| matches!(e, EventKind::ShipLost { owner: 1, .. }))
        .count();
    assert!(lost_b >= 1, "{events:?}");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::BattleFought { system: 0, .. }))
    );
    assert!(w.weariness(1, 0) > 0, "losses weigh on the loser");
}

#[test]
fn no_battle_between_factions_at_peace() {
    let c = content();
    let mut m = armed(&c, 1, 1);
    let mut events = Vec::new();
    let withdraw = battle::battles(&mut m, &mut Wars::default(), &tuning(), 1, &mut events);
    assert!(withdraw.is_empty());
    assert!(events.is_empty());
    assert_eq!(m.fleets.iter().map(|f| f.ships.len()).sum::<usize>(), 2);
}

#[test]
fn occupation_wins_influence_on_undefended_enemy_worlds() {
    let c = content();
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let mut e = Economy::new(&g, &c, 1);
    let mut m = armed(&c, 1, 0);
    m.fleets.retain(|f| f.owner == 0);
    let system = e.world_systems()[0];
    m.fleets[0].place = FleetPlace::At { system };
    m.fleets[0].stores = vec![(m.munitions_good(), 100)];
    for w in &mut e.worlds {
        w.influence = vec![0, 700];
    }
    let mut control = vec![INDEPENDENT; e.worlds.len()];
    control[0] = 1;
    let mut wars = Wars::default();
    wars.declare(0, 1, 0);
    let t = tuning();
    let munitions = m.munitions_good();
    let cores = vec![INDEPENDENT; e.worlds.len()];
    occupation::occupy(
        &mut m,
        &wars,
        &mut e,
        (&control, &cores),
        (&t, munitions, 1000, 20),
    );
    let gain = u16::try_from(t.occupy_gain).unwrap_or(0);
    assert_eq!(e.worlds[0].influence[0], gain);
    assert_eq!(
        e.worlds[0].influence[1],
        700 - gain,
        "the ruler loses ground"
    );
    assert_eq!(m.fleets[0].stores[0].1, 100 - t.occupy_munitions);
}

#[test]
fn positions_lists_fleets_in_port() {
    let c = content();
    let m = armed(&c, 1, 1);
    assert_eq!(occupation::positions(&m), vec![(0, 0), (1, 0)]);
}
