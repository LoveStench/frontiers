use super::*;
use crate::event::EventId;
use crate::ship::Ship;
use crate::time::{HOURS_PER_DAY, HOURS_PER_YEAR, TICKS_PER_HOUR};
use sim_data::Content;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn sim(seed: u64) -> Sim {
    Sim::new(GenConfig::with_seed(seed), &content()).unwrap_or_else(|e| panic!("{e}"))
}

fn skiff() -> Ship {
    Ship::from_scenario(&content(), "skiff_debug", 1, 0).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn sim_new_invalid_config_is_refused() {
    let config = GenConfig {
        systems: 0,
        ..GenConfig::with_seed(1)
    };
    assert!(Sim::new(config, &content()).is_err());
}

#[test]
fn sim_step_hour_advances_clock_one_hour() {
    let mut s = sim(1);
    s.step_hour();
    assert_eq!(s.clock(), Tick(TICKS_PER_HOUR));
}

#[test]
fn sim_new_generates_the_galaxy_and_logs_it() {
    let s = sim(1);
    assert_eq!(s.galaxy().systems.len(), 60);
    assert!(matches!(
        s.log().since(crate::event::EventId(0))[0].kind,
        EventKind::GalaxyGenerated { systems: 60, .. }
    ));
}

#[test]
fn sim_step_days_leaves_galaxy_unchanged() {
    let mut s = sim(1);
    let before = s.galaxy().clone();
    s.step_hours(HOURS_PER_DAY * 2 + 5);
    assert_eq!(s.galaxy(), &before);
}

#[test]
fn sim_same_seed_same_hash_after_steps() {
    let (mut a, mut b) = (sim(9), sim(9));
    a.step_hours(500);
    b.step_hours(500);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn sim_different_seed_different_hash() {
    let (mut a, mut b) = (sim(9), sim(10));
    a.step_hours(10);
    b.step_hours(10);
    assert_ne!(a.state_hash(), b.state_hash());
}

#[test]
fn sim_zero_hours_changes_nothing() {
    let mut s = sim(4);
    let before = s.state_hash();
    s.step_hours(0);
    assert_eq!(s.state_hash(), before);
}

#[test]
fn sim_bubble_hour_by_ticks_matches_jump_for_galaxy() {
    let mut jumped = sim(3);
    jumped.step_hours(2);
    let mut ticked = sim(3);
    ticked.open_bubble(skiff());
    ticked.step_hours(2);
    ticked.close_bubble();
    assert_eq!(ticked.clock(), jumped.clock());
    assert_eq!(ticked.galaxy(), jumped.galaxy());
}

#[test]
fn sim_step_tick_advances_one_tick() {
    let mut s = sim(1);
    s.open_bubble(skiff());
    s.step_tick();
    assert_eq!(s.clock(), Tick(1));
}

#[test]
fn sim_bubble_changes_hash() {
    let plain = sim(2);
    let mut with_ship = sim(2);
    with_ship.open_bubble(skiff());
    assert_ne!(plain.state_hash(), with_ship.state_hash());
}

#[test]
fn sim_ship_command_without_bubble_is_refused() {
    let mut s = sim(1);
    let result = s.apply_ship(0, &ShipCommand::StartFire { zone: 0 });
    assert!(result.is_err());
}

#[test]
fn sim_hour_after_closing_bubble_mid_hour_lands_on_boundary() {
    let mut s = sim(1);
    s.open_bubble(skiff());
    s.step_ticks(10);
    s.close_bubble();
    s.step_hour();
    assert_eq!(s.clock(), Tick(TICKS_PER_HOUR));
}

/// Worlds in faction `f`'s hub system.
fn hub_worlds(s: &Sim, f: usize) -> Vec<usize> {
    let hub = s.factions[f].hub;
    (0..s.galaxy.worlds.len())
        .filter(|&w| s.galaxy.worlds[w].system == hub)
        .collect()
}

#[test]
fn sim_with_no_ships_factions_know_only_home_regions() {
    let mut s = sim(1);
    s.economy.traders.clear();
    s.economy.player = None;
    s.step_hours(30 * HOURS_PER_DAY);
    // With no ships, news comes only from a faction's own home region
    // (seen at the start), its hub, and partners sharing theirs.
    let homes: Vec<Option<u16>> = s.factions.iter().map(|f| Some(f.region)).collect();
    for f in 0..s.factions.len() {
        for w in (0..s.galaxy.worlds.len()).filter(|&w| s.factions[f].beliefs.worlds[w].is_some()) {
            let system = s.galaxy.worlds[w].system;
            let region = s.galaxy.systems[usize::from(system)].region;
            assert!(homes.contains(&region), "faction {f} knows world {w}");
        }
        assert!(
            hub_worlds(&s, f)
                .iter()
                .all(|&w| s.factions[f].beliefs.worlds[w].is_some())
        );
    }
}

#[test]
fn sim_with_ships_news_of_far_worlds_arrives_late() {
    let mut s = sim(1);
    s.step_hours(120 * HOURS_PER_DAY);
    let today = s.economy.day;
    for f in 0..s.factions.len() {
        let hub = hub_worlds(&s, f);
        let far: Vec<u32> = (0..s.galaxy.worlds.len())
            .filter(|w| !hub.contains(w))
            .filter_map(|w| {
                s.factions[f]
                    .beliefs
                    .age(u16::try_from(w).unwrap_or(0), today)
            })
            .collect();
        assert!(
            !far.is_empty(),
            "faction {f} heard nothing from beyond its hub"
        );
        assert!(far.iter().all(|age| *age <= today));
        for h in &s.factions[f].beliefs.heard {
            assert!(h.learned_day >= h.seen_day);
        }
    }
}

#[test]
fn sim_hub_worlds_are_always_seen_today() {
    let mut s = sim(1);
    s.step_hours(10 * HOURS_PER_DAY);
    let today = s.economy.day;
    for f in 0..s.factions.len() {
        for w in hub_worlds(&s, f) {
            let w = u16::try_from(w).unwrap_or(0);
            assert_eq!(s.factions[f].beliefs.age(w, today), Some(0));
        }
    }
}

#[test]
fn sim_compaction_keeps_headlines_and_bounds_the_log() {
    let mut s = sim(1);
    s.step_hours(3 * HOURS_PER_YEAR);
    let first = s.history.chronicle.first().map(|e| e.kind.clone());
    assert!(matches!(first, Some(EventKind::GalaxyGenerated { .. })));
    let window = u64::from(s.full_detail_days + 30) * HOURS_PER_DAY * TICKS_PER_HOUR;
    let oldest = s
        .log
        .since(EventId(0))
        .first()
        .map_or(s.clock.0, |e| e.tick.0);
    assert!(
        s.clock.0 - oldest <= window,
        "log holds events older than the window"
    );
    assert!(!s.history.decades.is_empty());
    let held = u64::try_from(s.log.held()).unwrap_or(u64::MAX);
    assert!(held < s.log.len());
}

#[test]
fn sim_headlines_are_galaxy_creation_and_famines() {
    let start = EventKind::GalaxyGenerated {
        systems: 1,
        attempts: 1,
    };
    assert!(is_headline(&start));
    let new = EventKind::FamineBegan {
        world: 0,
        recurring: false,
    };
    let again = EventKind::FamineBegan {
        world: 0,
        recurring: true,
    };
    assert!(is_headline(&new));
    assert!(!is_headline(&again));
    let over = EventKind::FamineEnded {
        world: 0,
        days: 20,
        recurring: false,
    };
    assert!(is_headline(&over));
    assert!(!is_headline(&EventKind::ShortageBegan {
        world: 0,
        good: 2
    }));
    assert!(!is_headline(&EventKind::BubbleOpened));
}

#[test]
fn apply_lever_hegemon_hands_worlds_and_rescores() {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(GenConfig::with_seed(1), &c).unwrap_or_else(|e| panic!("{e}"));
    let before = sim.hegemony().scores[1];
    assert_eq!(sim.apply_lever(Lever::Hegemon { faction: 1 }, &c), Ok(()));
    let held = sim.control().iter().filter(|&&f| f == 1).count();
    assert_eq!(
        held,
        sim.galaxy().worlds.len() * lever::HEGEMON_WORLDS_PCT / 100
    );
    assert_eq!(sim.factions()[1].peak_worlds as usize, held);
    assert!(sim.hegemony().scores[1] > before);
}

#[test]
fn apply_lever_hegemon_hands_a_full_navy() {
    let c = content();
    let mut s = sim(1);
    assert_eq!(s.military.strength_of(0), 0);
    assert!(s.apply_lever(Lever::Hegemon { faction: 0 }, &c).is_ok());
    assert_eq!(
        s.military.fleets_of(0).count(),
        s.military.tuning.fleets_max as usize
    );
    assert!(s.military.strength_of(0) > 0);
}

#[test]
fn apply_lever_after_the_start_is_refused() {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(GenConfig::with_seed(1), &c).unwrap_or_else(|e| panic!("{e}"));
    sim.step_hour();
    assert_eq!(
        sim.apply_lever(Lever::Hegemon { faction: 0 }, &c),
        Err(LeverError::NotAtStart)
    );
}

#[test]
fn apply_lever_unknown_faction_is_refused() {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(GenConfig::with_seed(1), &c).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        sim.apply_lever(Lever::Hegemon { faction: 9 }, &c),
        Err(LeverError::UnknownFaction(9))
    );
}

#[test]
fn sim_accounts_hold_a_levy_and_upkeep_for_a_held_realm() {
    let s = sim(7);
    let (levy, upkeep) = s.accounts(0);
    assert!(levy > 0 && upkeep > 0, "levy {levy}, upkeep {upkeep}");
}

#[test]
fn sim_accounts_unknown_faction_is_zero() {
    assert_eq!(sim(7).accounts(usize::MAX), (0, 0));
}

/// Sim 7 with one Federation (faction 1) fleet stationed at `station`,
/// mobilising until `until`; runs a week; returns the fleet's station.
fn fleet_station_after_a_week(station: u16, until: u32) -> u16 {
    let mut s = sim(7);
    let hub = s.factions[1].hub;
    let at = s.military.new_fleet(1, hub);
    let ship = s.military.new_ship_for_test(0);
    s.military.fleets[at].ships.push(ship);
    s.military.top_up(at, 0);
    s.military.fleets[at].station = station;
    s.factions[1].temper.mobilised_on = until;
    s.step_hours(HOURS_PER_DAY * 7);
    s.military.fleets[at].station
}

#[test]
fn sim_a_mobilising_faction_leaves_its_fleets_where_they_are() {
    let far = sim(7).galaxy.systems.len() as u16 - 1;
    assert_eq!(fleet_station_after_a_week(far, u32::MAX), far);
}

#[test]
fn sim_once_mobilised_its_fleets_take_their_stations() {
    let far = sim(7).galaxy.systems.len() as u16 - 1;
    assert_ne!(fleet_station_after_a_week(far, 0), far);
}

#[test]
fn reputation_factions_hear_of_trade_within_a_season() {
    let mut s = sim(1);
    assert!(
        s.economy()
            .reputation
            .factions
            .iter()
            .all(|o| o.of.is_empty())
    );
    s.step_hours(90 * HOURS_PER_DAY);
    let r = &s.economy().reputation;
    assert!(r.factions.iter().any(|o| !o.of.is_empty()));
    assert!(r.worlds.iter().any(|o| !o.of.is_empty()));
}

#[test]
fn reputation_knows_each_worlds_holder_from_the_start() {
    let s = sim(1);
    let held = s.control().iter().position(|&c| c != factions::INDEPENDENT);
    let w = u16::try_from(held.unwrap_or_else(|| panic!("no world held"))).unwrap_or(0);
    let mut r = s.economy().reputation.clone();
    let owner = s.control()[usize::from(w)];
    r.factions[usize::from(owner)].set(1, -900);
    assert!(r.refuses(1, w));
}

#[test]
fn reputation_a_new_leader_may_lift_a_blacklist() {
    let mut s = sim(1);
    s.economy.reputation.tuning.lift_pct = 100;
    s.economy.reputation.factions[0].set(3, -900);
    s.log_all(vec![EventKind::LeaderSucceeded {
        faction: 0,
        archetype: 0,
        name: 0,
        desperate: false,
        overthrown: false,
    }]);
    assert_eq!(s.economy().reputation.faction_tier(3, 0), -2);
}
