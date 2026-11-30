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
    m: Military,
    homes: Vec<Option<u8>>,
    factions: Vec<crate::factions::Faction>,
}

impl Setup {
    /// The pirates' day, with no factions' homes.
    fn day(&mut self, events: &mut Vec<EventKind>) {
        let g = Ground {
            economy: &self.e,
            control: &self.control,
            homes: &self.homes,
            factions: 3,
        };
        self.p.day(&g, &mut self.m, events);
    }

    fn raid_hour(&mut self, hour: u64) -> Vec<EventKind> {
        let mut events = Vec::new();
        self.p.raid_hour(&mut self.e, hour, &mut events);
        events
    }

    /// `n` fresh ships of the pirates' class.
    fn ships(&mut self, n: usize) -> Vec<FleetShip> {
        let class = self.p.class(&self.m);
        (0..n).map(|_| self.m.new_ship_for_test(class)).collect()
    }
}

fn setup() -> Setup {
    let c = content();
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let e = Economy::new(&g, &c, 1);
    Setup {
        p: Pirates::new(&c, 1, e.bases()),
        control: vec![INDEPENDENT; e.worlds.len()],
        m: Military::new(&c, 1),
        homes: vec![None; g.systems.len()],
        factions: crate::factions::place(&g, &c, 1),
        e,
    }
}

/// A setup with its clans formed, every ship stopped, attacked (never asked
/// for a toll) and raided.
fn formed() -> Setup {
    let mut s = setup();
    s.p.tuning.raid_chance_pct = 100;
    s.p.tuning.refuse_raid_pct = 100;
    s.p.tuning.caught_pct = 100;
    for t in &mut s.p.tuning.tempers {
        t.demand_pct = 0;
    }
    s.day(&mut Vec::new());
    s
}

/// As `formed`, but every clan asks for a toll.
fn asking() -> Setup {
    let mut s = formed();
    for t in &mut s.p.tuning.tempers {
        t.demand_pct = 100;
    }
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
    s.day(&mut events);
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
    s.day(&mut Vec::new());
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
    s.day(&mut Vec::new());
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
    let ships = u64::from(s.p.cells[0].size());
    s.p.upkeep(0, &mut s.m);
    assert_eq!(
        s.p.cells[0].credits,
        10_000 - ships * s.p.tuning.upkeep_per_ship
    );
}

#[test]
fn upkeep_unpaid_loses_a_ship_every_starve_days() {
    let mut s = formed();
    let ships = s.p.cells[0].size();
    s.p.cells[0].credits = 0;
    for _ in 1..s.p.starve_days {
        s.p.upkeep(0, &mut s.m);
    }
    assert_eq!(s.p.cells[0].size(), ships);
    s.p.upkeep(0, &mut s.m);
    assert_eq!(s.p.cells[0].size(), ships - 1);
}

#[test]
fn upkeep_rich_cell_buys_a_ship_up_to_max() {
    let mut s = formed();
    s.p.cells[0].credits = 10 * s.p.ship_price;
    let ships = s.p.cells[0].size();
    s.p.upkeep(0, &mut s.m);
    assert_eq!(s.p.cells[0].size(), ships + 1);
    s.p.cells[0].ships = s.ships(s.p.tuning.ships_max as usize);
    s.p.cells[0].credits = 10 * s.p.ship_price;
    s.p.upkeep(0, &mut s.m);
    assert_eq!(s.p.cells[0].size(), s.p.tuning.ships_max);
}

#[test]
fn day_cell_without_ships_is_gone_and_logged() {
    let mut s = formed();
    s.p.cells[0].ships.clear();
    let id = s.p.cells[0].id;
    let mut events = Vec::new();
    s.day(&mut events);
    assert!(s.p.cells.iter().all(|c| c.id != id));
    assert!(events.contains(&EventKind::PirateCellGone { cell: id }));
}

#[test]
fn day_lost_cell_reforms_only_after_respawn_days() {
    let mut s = formed();
    s.p.cells.pop();
    let n = s.p.cells.len();
    s.e.day = s.p.tuning.respawn_days - 1;
    s.day(&mut Vec::new());
    assert_eq!(s.p.cells.len(), n);
    s.e.day = s.p.tuning.respawn_days;
    s.day(&mut Vec::new());
    assert_eq!(s.p.cells.len(), n + 1);
}

#[test]
fn day_cell_moves_within_its_grounds_after_its_stay() {
    let mut s = formed();
    for d in 1..60 {
        s.e.day = d;
        s.day(&mut Vec::new());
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

#[test]
fn toll_npc_pays_and_keeps_its_cargo() {
    let mut s = asking();
    departing(&mut s);
    s.e.traders[0].credits = 100_000;
    let (credits, purse) = (s.e.traders[0].credits, s.p.cells[0].credits);
    let toll = s.p.toll(100 * u64::from(s.e.bases()[0]));
    let events = s.raid_hour(5);
    assert!(toll > 0);
    assert_eq!(s.e.traders[0].credits, credits - toll);
    assert_eq!(s.p.cells[0].credits, purse + toll);
    assert_eq!(s.e.traders[0].held(), 100);
    assert!(s.e.traders[0].last_raid.is_none() && s.e.traders[0].avoid.is_empty());
    assert!(matches!(events[..], [EventKind::TollPaid { toll: t, .. }] if t == toll));
}

#[test]
fn toll_a_trader_that_cannot_afford_it_pays_in_cargo() {
    let mut s = asking();
    departing(&mut s);
    s.e.traders[0].credits = 0;
    let haven = usize::from(s.p.cells[0].haven);
    let stock = s.e.worlds[haven].stock[0];
    let events = s.raid_hour(5);
    let taken = 100 * s.p.tuning.toll_pct / 100;
    assert_eq!(s.e.traders[0].held(), 100 - taken);
    assert_eq!(s.e.worlds[haven].stock[0], stock + u64::from(taken));
    assert!(matches!(events[..], [EventKind::TollPaid { .. }]));
    assert_eq!(s.p.refusals(0, 0, s.e.day), 0);
}

#[test]
fn toll_an_npc_refuses_one_dearer_than_the_risk() {
    let mut s = asking();
    s.p.tuning.toll_pct = 90;
    departing(&mut s);
    let events = s.raid_hour(5);
    assert!(matches!(
        events[..],
        [
            EventKind::TollRefused { .. },
            EventKind::TraderRaided { .. }
        ]
    ));
    assert_eq!(s.p.refusals(0, 0, s.e.day), 1);
}

/// As `asking`, trader 0 flown by commands and stopped.
fn demanded() -> (Setup, Vec<EventKind>) {
    let mut s = asking();
    departing(&mut s);
    s.e.traders[0].pilot = crate::economy::trader::Pilot::Commands;
    s.e.traders[0].credits = 100_000;
    let events = s.raid_hour(5);
    s.e.departures.clear();
    (s, events)
}

#[test]
fn toll_a_commanded_trader_is_asked_and_nothing_is_taken_yet() {
    let (s, events) = demanded();
    let d = s.p.demand.unwrap_or_else(|| panic!("no demand"));
    assert_eq!((d.trader, d.refusals), (0, 0));
    assert_eq!(d.value, 100 * u64::from(s.e.bases()[0]));
    assert_eq!(s.e.traders[0].held(), 100);
    assert_eq!(s.e.traders[0].credits, 100_000);
    assert!(matches!(events[..], [EventKind::TollDemanded { .. }]));
}

#[test]
fn answer_paying_takes_the_toll_and_clears_the_demand() {
    let (mut s, _) = demanded();
    let toll = s.p.demand.map_or(0, |d| d.toll);
    let mut events = Vec::new();
    assert!(s.p.answer(true, (&mut s.e, 5), &mut events));
    assert_eq!(s.e.traders[0].credits, 100_000 - toll);
    assert!(s.p.demand.is_none());
    assert!(!s.p.answer(true, (&mut s.e, 5), &mut events), "only once");
}

#[test]
fn answer_refusing_is_remembered_and_attacked() {
    let (mut s, _) = demanded();
    let mut events = Vec::new();
    assert!(s.p.answer(false, (&mut s.e, 5), &mut events));
    assert_eq!(s.p.refusals(0, 0, s.e.day), 1);
    assert!(s.e.traders[0].held() < 100);
}

#[test]
fn a_demand_left_unanswered_is_refused_the_next_hour() {
    let (mut s, _) = demanded();
    let events = s.raid_hour(6);
    assert!(matches!(events[0], EventKind::TollRefused { .. }));
    assert!(s.p.demand.is_none());
}

#[test]
fn a_demand_from_a_clan_that_is_gone_costs_nothing() {
    let (mut s, _) = demanded();
    s.p.cells.clear();
    let mut events = Vec::new();
    assert!(s.p.answer(true, (&mut s.e, 5), &mut events));
    assert_eq!(s.e.traders[0].credits, 100_000);
    assert!(events.is_empty());
}

#[test]
fn refused_often_enough_a_clan_attacks_without_asking() {
    let mut s = asking();
    s.p.cells[0].refusals = vec![Refusal {
        trader: 0,
        count: s.p.tuning.grudge_refusals,
        last: s.e.day,
    }];
    departing(&mut s);
    let events = s.raid_hour(5);
    assert!(matches!(events[..], [EventKind::TraderRaided { .. }]));
}

#[test]
fn refusals_fade_one_at_a_time() {
    let mut s = asking();
    let fade = s.p.tuning.grudge_fade_days;
    s.p.cells[0].refusals = vec![Refusal {
        trader: 4,
        count: 3,
        last: 10,
    }];
    assert_eq!(s.p.refusals(0, 4, 10), 3);
    assert_eq!(s.p.refusals(0, 4, 10 + fade - 1), 3);
    assert_eq!(s.p.refusals(0, 4, 10 + fade), 2);
    assert_eq!(s.p.refusals(0, 4, 10 + fade * 9), 0);
    assert_eq!(s.p.refusals(0, 5, 10), 0, "held per trader");
}

#[test]
fn an_attack_that_misses_takes_nothing() {
    let mut s = formed();
    s.p.tuning.refuse_raid_pct = 0;
    departing(&mut s);
    assert!(s.raid_hour(5).is_empty());
    assert_eq!(s.e.traders[0].held(), 100);
}

#[test]
fn the_first_clans_have_different_temperaments_and_grudges() {
    let s = formed();
    let mut tempers: Vec<u8> = s.p.cells.iter().map(|c| c.temper).collect();
    let mut against: Vec<Option<u8>> = s.p.cells.iter().map(|c| c.against).collect();
    tempers.dedup();
    against.dedup();
    assert_eq!(tempers.len(), 3);
    assert_eq!(against, vec![Some(0), Some(1), Some(2)]);
}

#[test]
fn a_clan_stays_where_it_takes_twice_its_upkeep() {
    let mut s = formed();
    let stay = s.p.tuning.stay_days;
    let cost = u64::from(s.p.cells[0].size()) * s.p.tuning.upkeep_per_ship * u64::from(stay);
    s.p.cells[0].takings = 2 * cost;
    assert!(s.p.stays(0, 50));
    assert_eq!(s.p.cells[0].move_day, 50 + stay);
    assert_eq!(s.p.cells[0].takings, 0, "judged afresh each stay");
    s.p.cells[0].takings = 2 * cost - 1;
    assert!(!s.p.stays(0, 57));
}

#[test]
fn tolls_and_loot_count_as_takings() {
    let mut s = asking();
    departing(&mut s);
    s.e.traders[0].credits = 100_000;
    s.raid_hour(5);
    assert!(s.p.cells[0].takings > 0);
}

/// Clans 0 (raiders) and 1 (privateers) waiting in one system, with these
/// many ships; clan 2 far from them.
fn met(a: usize, b: usize) -> Setup {
    let mut s = formed();
    let (x, y) = (s.ships(a), s.ships(b));
    s.p.cells[0].ships = x;
    s.p.cells[1].ships = y;
    s.p.cells[1].system = s.p.cells[0].system;
    for c in &mut s.p.cells {
        c.move_day = 100;
        c.credits = 10_000;
    }
    s
}

fn meet(s: &mut Setup) -> Vec<EventKind> {
    let mut events = Vec::new();
    let g = Ground {
        economy: &s.e,
        control: &s.control,
        homes: &s.homes,
        factions: 3,
    };
    s.p.meet(&g, &s.m, &mut events);
    events
}

#[test]
fn clans_that_meet_fight_and_the_winner_absorbs_the_loser() {
    let mut s = met(8, 1);
    let (a, b) = (s.p.cells[0].id, s.p.cells[1].id);
    let events = meet(&mut s);
    assert_eq!(
        events,
        vec![EventKind::ClanAbsorbed {
            winner: a,
            loser: b
        }]
    );
    assert_eq!(s.p.cells.len(), 2);
    assert_eq!(s.p.cells[0].credits, 20_000);
    assert!(s.p.cells[0].size() >= 7);
}

#[test]
fn absorbing_a_clan_never_passes_the_largest_size() {
    let mut s = met(1, 1);
    s.p.tuning.ships_max = 1;
    meet(&mut s);
    assert!(s.p.cells.iter().all(|c| c.size() <= s.p.tuning.start_ships));
}

#[test]
fn a_clan_that_avoids_fights_slips_away() {
    let mut s = met(4, 4);
    s.p.cells[1].temper = 2;
    let events = meet(&mut s);
    assert!(events.is_empty());
    assert_eq!(s.p.cells.len(), 3);
    assert_eq!(s.p.cells[1].system, s.p.cells[1].haven_system);
}

/// A setup where faction 0 has a fleet of `n` ships of its strongest class
/// in `system`.
fn fleet_at(s: &mut Setup, system: u16) {
    s.m.grant_fleets(0, system, 1);
}

fn hunted(s: &mut Setup) -> Vec<EventKind> {
    let mut events = Vec::new();
    s.p.hunted((&mut s.factions, &mut s.m), (&s.e, &s.control), &mut events);
    events
}

#[test]
fn a_fleet_where_a_clan_waits_fights_it() {
    let mut s = formed();
    let system = s.p.cells[0].system;
    fleet_at(&mut s, system);
    let ships = s.p.cells[0].size();
    let id = s.p.cells[0].id;
    let events = hunted(&mut s);
    let left = s.p.cells.iter().find(|c| c.id == id).map_or(0, Cell::size);
    assert!(left < ships, "six cruisers beat two corvettes");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::PiratesFought { faction: 0, .. }))
    );
}

#[test]
fn an_outmatched_clan_that_is_not_caught_slips_home_unhurt() {
    let mut s = formed();
    s.p.tuning.caught_pct = 0;
    let haven = s.p.cells[0].haven_system;
    let system = (0..u16::MAX).find(|x| *x != haven).unwrap_or(0);
    s.p.cells[0].system = system;
    fleet_at(&mut s, system);
    let ships = s.p.cells[0].size();
    let events = hunted(&mut s);
    assert_eq!(s.p.cells[0].size(), ships);
    assert_eq!(s.p.cells[0].system, haven);
    assert!(events.is_empty());
    assert!(s.factions[0].beliefs.havens.is_empty());
}

#[test]
fn a_clan_caught_running_loses_at_most_one_round() {
    let mut s = formed();
    let ships = s.ships(10);
    s.p.cells[0].ships = ships;
    let haven = s.p.cells[0].haven_system;
    let system = (0..u16::MAX).find(|x| *x != haven).unwrap_or(0);
    s.p.cells[0].system = system;
    fleet_at(&mut s, system);
    hunted(&mut s);
    assert!(s.p.cells[0].size() >= 4, "six duels at most");
}

#[test]
fn a_fleet_elsewhere_leaves_clans_alone() {
    let mut s = formed();
    let used: Vec<u16> =
        s.p.cells
            .iter()
            .flat_map(|c| [c.system, c.haven_system])
            .collect();
    let away = (0..u16::MAX).find(|x| !used.contains(x)).unwrap_or(0);
    fleet_at(&mut s, away);
    assert!(hunted(&mut s).is_empty());
}

/// Clan 0 away from its haven with `n` ships, and a fleet at the haven.
fn haven_found(n: usize, known: bool) -> Setup {
    let mut s = formed();
    let haven = s.p.cells[0].haven_system;
    let ships = s.ships(n);
    let cell = &mut s.p.cells[0];
    cell.ships = ships;
    cell.credits = 50_000;
    cell.system = u16::MAX;
    fleet_at(&mut s, haven);
    if known {
        s.factions[0].beliefs.learn_haven(haven);
    }
    s
}

#[test]
fn a_known_haven_is_sacked_and_the_survivors_scatter() {
    let mut s = haven_found(5, true);
    let old = s.p.cells[0].haven;
    let events = hunted(&mut s);
    let cell = &s.p.cells[0];
    assert_eq!((cell.size(), cell.credits), (3, 0));
    assert_ne!(cell.haven, old);
    assert_eq!(cell.system, cell.haven_system);
    assert!(s.factions[0].beliefs.havens.is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EventKind::ClanScattered { faction: 0, .. }))
    );
}

#[test]
fn a_lone_ship_at_a_sacked_haven_escapes() {
    let mut s = haven_found(1, true);
    hunted(&mut s);
    assert_eq!(s.p.cells[0].size(), 1);
    assert_eq!(s.p.cells[0].credits, 0);
}

#[test]
fn a_rearguard_that_beats_the_fleet_saves_the_haven() {
    let mut s = haven_found(24, true);
    let haven = s.p.cells[0].haven_system;
    for f in &mut s.m.fleets {
        f.ships.truncate(1);
    }
    let old = s.p.cells[0].haven;
    hunted(&mut s);
    assert!(s.m.fleets.is_empty(), "twelve corvettes beat one cruiser");
    assert_eq!(s.p.cells[0].haven, old);
    assert_eq!(s.p.cells[0].credits, 50_000);
    assert!(s.factions[0].beliefs.havens.contains(&haven));
}

#[test]
fn a_haven_no_one_knows_of_is_passed_by() {
    let mut s = haven_found(5, false);
    let before = s.p.cells[0].haven;
    hunted(&mut s);
    assert_eq!(s.p.cells[0].haven, before);
    assert_eq!(s.p.cells[0].credits, 50_000);
}

#[test]
fn a_faction_that_beats_a_clan_learns_its_haven() {
    let mut s = formed();
    let ships = s.ships(8);
    s.p.cells[0].ships = ships;
    let system = s.p.cells[0].system;
    let haven = (0..u16::MAX).find(|x| *x != system).unwrap_or(0);
    s.p.cells[0].haven_system = haven;
    fleet_at(&mut s, system);
    hunted(&mut s);
    assert_eq!(s.factions[0].beliefs.havens, vec![haven]);
}
