use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::factions::INDEPENDENT;
use crate::galaxy::Galaxy;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

struct Setup {
    p: Pirates,
    e: Economy,
    control: Vec<u8>,
}

fn setup() -> Setup {
    let c = content();
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let e = Economy::new(&g, &c, 1);
    Setup {
        p: Pirates::new(&c, 1, e.bases()),
        control: vec![INDEPENDENT; e.worlds.len()],
        e,
    }
}

/// A setup with its cells formed, every raid succeeding.
fn formed() -> Setup {
    let mut s = setup();
    s.p.tuning.raid_chance_pct = 100;
    s.p.day(&s.e, &s.control, &mut Vec::new());
    s
}

/// Trader 0 carrying 100 units of good 0, just left cell 0's system.
fn departing(s: &mut Setup) -> u16 {
    let system = s.p.cells[0].system;
    s.e.traders[0].hold.clear();
    s.e.traders[0].load(0, 100, 1_000, 0);
    s.e.departures = vec![(0, system)];
    system
}

#[test]
fn pirates_ship_price_is_class_build_at_base_prices() {
    assert!(setup().p.ship_price > 0);
}

#[test]
fn day_first_forms_all_cells_on_independent_worlds() {
    let mut s = setup();
    let mut events = Vec::new();
    s.p.day(&s.e, &s.control, &mut events);
    assert_eq!(s.p.cells.len(), s.p.tuning.cells as usize);
    let formed = events
        .iter()
        .filter(|e| matches!(e, EventKind::PirateCellFormed { .. }))
        .count();
    assert_eq!(formed, s.p.cells.len());
    let mut havens: Vec<u16> = s.p.cells.iter().map(|c| c.haven_system).collect();
    havens.sort_unstable();
    havens.dedup();
    assert_eq!(havens.len(), s.p.cells.len(), "one haven per system");
}

#[test]
fn day_haven_avoids_systems_a_faction_holds() {
    let mut s = setup();
    let systems = s.e.world_systems().to_vec();
    // Faction 0 holds one world in every system but the last world's: the
    // haven must be there, though other systems have independent worlds.
    let free = systems[systems.len() - 1];
    let mut seen: Vec<u16> = Vec::new();
    for (x, &sys) in systems.iter().enumerate() {
        if sys != free && !seen.contains(&sys) {
            s.control[x] = 0;
            seen.push(sys);
        }
    }
    s.p.tuning.cells = 1;
    s.p.day(&s.e, &s.control, &mut Vec::new());
    let haven = s.p.cells[0].haven_system;
    let held = (0..systems.len()).any(|x| systems[x] == haven && s.control[x] != INDEPENDENT);
    assert!(
        !held,
        "haven in system {haven} where a faction holds a world"
    );
}

#[test]
fn day_with_no_independent_worlds_forms_nothing() {
    let mut s = setup();
    s.control.fill(0);
    s.p.day(&s.e, &s.control, &mut Vec::new());
    assert!(s.p.cells.is_empty());
}

#[test]
fn raid_takes_cargo_fences_at_haven_and_logs() {
    let mut s = formed();
    let system = departing(&mut s);
    let haven = usize::from(s.p.cells[0].haven);
    let (stock, credits) = (s.e.worlds[haven].stock[0], s.p.cells[0].credits);
    let mut events = Vec::new();
    s.p.raid_hour(&mut s.e, 5, &mut events);
    let taken = u64::from(100 * s.p.tuning.raid_take_pct / 100);
    assert_eq!(u64::from(s.e.traders[0].held()), 100 - taken);
    assert_eq!(s.e.worlds[haven].stock[0], stock + taken);
    assert!(s.p.cells[0].credits > credits);
    assert!(
        matches!(events[..], [EventKind::TraderRaided { system: x, trader: 0, .. }] if x == system),
        "{events:?}"
    );
}

#[test]
fn raid_makes_trader_avoid_the_system() {
    let mut s = formed();
    let system = departing(&mut s);
    s.p.raid_hour(&mut s.e, 5, &mut Vec::new());
    let until = s.e.day + s.p.tuning.avoid_days;
    assert_eq!(s.e.traders[0].avoid, vec![(system, until)]);
}

#[test]
fn raid_empty_hold_is_skipped() {
    let mut s = formed();
    departing(&mut s);
    s.e.traders[0].hold.clear();
    let mut events = Vec::new();
    s.p.raid_hour(&mut s.e, 5, &mut events);
    assert!(events.is_empty());
}

#[test]
fn raid_elsewhere_is_skipped() {
    let mut s = formed();
    departing(&mut s);
    let away = (0..u16::MAX)
        .find(|x| s.p.cells.iter().all(|c| c.system != *x))
        .unwrap_or(0);
    s.e.departures = vec![(0, away)];
    let mut events = Vec::new();
    s.p.raid_hour(&mut s.e, 5, &mut events);
    assert!(events.is_empty());
    assert_eq!(s.e.traders[0].held(), 100);
}

#[test]
fn raid_zero_chance_never_raids() {
    let mut s = formed();
    s.p.tuning.raid_chance_pct = 0;
    departing(&mut s);
    s.p.raid_hour(&mut s.e, 5, &mut Vec::new());
    assert_eq!(s.e.traders[0].held(), 100);
}

#[test]
fn upkeep_paid_takes_credits_per_ship() {
    let mut s = formed();
    s.p.cells[0].credits = 10_000;
    let ships = u64::from(s.p.cells[0].ships);
    s.p.upkeep(0);
    assert_eq!(
        s.p.cells[0].credits,
        10_000 - ships * s.p.tuning.upkeep_per_ship
    );
}

#[test]
fn upkeep_unpaid_loses_a_ship_every_starve_days() {
    let mut s = formed();
    let ships = s.p.cells[0].ships;
    s.p.cells[0].credits = 0;
    for _ in 1..s.p.starve_days {
        s.p.upkeep(0);
    }
    assert_eq!(s.p.cells[0].ships, ships);
    s.p.upkeep(0);
    assert_eq!(s.p.cells[0].ships, ships - 1);
}

#[test]
fn upkeep_rich_cell_buys_a_ship_up_to_max() {
    let mut s = formed();
    s.p.cells[0].credits = 10 * s.p.ship_price;
    let ships = s.p.cells[0].ships;
    s.p.upkeep(0);
    assert_eq!(s.p.cells[0].ships, ships + 1);
    s.p.cells[0].ships = s.p.ships_max;
    s.p.cells[0].credits = 10 * s.p.ship_price;
    s.p.upkeep(0);
    assert_eq!(s.p.cells[0].ships, s.p.ships_max);
}

#[test]
fn day_cell_without_ships_is_gone_and_logged() {
    let mut s = formed();
    s.p.cells[0].ships = 0;
    let id = s.p.cells[0].id;
    let mut events = Vec::new();
    s.p.day(&s.e, &s.control, &mut events);
    assert!(s.p.cells.iter().all(|c| c.id != id));
    assert!(events.contains(&EventKind::PirateCellGone { cell: id }));
}

#[test]
fn day_lost_cell_reforms_only_after_respawn_days() {
    let mut s = formed();
    s.p.cells.pop();
    let n = s.p.cells.len();
    s.e.day = s.p.tuning.respawn_days - 1;
    s.p.day(&s.e, &s.control, &mut Vec::new());
    assert_eq!(s.p.cells.len(), n);
    s.e.day = s.p.tuning.respawn_days;
    s.p.day(&s.e, &s.control, &mut Vec::new());
    assert_eq!(s.p.cells.len(), n + 1);
}

#[test]
fn day_cell_moves_within_its_grounds_after_its_stay() {
    let mut s = formed();
    for d in 1..60 {
        s.e.day = d;
        s.p.day(&s.e, &s.control, &mut Vec::new());
        for c in &s.p.cells {
            assert!(c.grounds.contains(&c.system));
            assert!(c.move_day > d && c.move_day <= d + s.p.tuning.stay_days);
        }
    }
}

#[test]
fn raid_leaves_a_note_on_the_trader() {
    let mut s = formed();
    let system = departing(&mut s);
    s.p.raid_hour(&mut s.e, 5, &mut Vec::new());
    let note = s.e.traders[0]
        .last_raid
        .clone()
        .unwrap_or_else(|| panic!("no note"));
    let taken = 100 * s.p.tuning.raid_take_pct / 100;
    assert_eq!((note.hour, note.system), (5, system));
    assert_eq!(note.taken, vec![(0, taken)]);
    assert_eq!(note.paid, u64::from(taken) * 10, "paid 10 a unit");
}
