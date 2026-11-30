use super::*;
use crate::event::EventKind;

fn content() -> Arc<Content> {
    Arc::new(Content::embedded().unwrap_or_else(|e| panic!("{e:?}")))
}

const MINUTE: u64 = 60_000_000;

fn host() -> Host {
    Host::new(GenConfig::with_seed(5), BuildId::current(9), content())
        .unwrap_or_else(|e| panic!("{e}"))
}

fn running(speed: Speed) -> Host {
    let mut h = host();
    h.apply(Command::SetSpeed(speed))
        .unwrap_or_else(|e| panic!("{e}"));
    h.apply(Command::SetPaused(false))
        .unwrap_or_else(|e| panic!("{e}"));
    h
}

#[test]
fn host_starts_paused() {
    let mut h = host();
    assert!(h.snapshot().paused);
    assert_eq!(h.advance(10 * MINUTE), 0);
}

#[test]
fn host_x1_runs_one_hour_per_real_minute() {
    let mut h = running(Speed::X1);
    assert_eq!(h.advance(MINUTE), 1);
}

#[test]
fn host_x10_runs_ten_hours_per_real_minute() {
    let mut h = running(Speed::X10);
    assert_eq!(h.advance(MINUTE), 10);
}

#[test]
fn host_partial_time_carries_over() {
    let mut h = running(Speed::X1);
    assert_eq!(h.advance(MINUTE / 2), 0);
    assert_eq!(h.step_progress_permille(), 500);
    assert_eq!(h.advance(MINUTE / 2), 1);
}

#[test]
fn host_pause_drops_carried_time() {
    let mut h = running(Speed::X1);
    h.advance(MINUTE / 2);
    h.apply(Command::SetPaused(true))
        .unwrap_or_else(|e| panic!("{e}"));
    h.apply(Command::SetPaused(false))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(h.advance(MINUTE / 2), 0);
}

#[test]
fn host_fast_forward_ignores_real_time() {
    let mut h = running(Speed::FastForward);
    assert!(h.is_fast_forward());
    assert_eq!(h.advance(MINUTE), 0);
}

#[test]
fn host_speed_does_not_change_outcome() {
    let mut slow = running(Speed::X1);
    let mut fast = running(Speed::X10);
    for _ in 0..30 {
        slow.advance(MINUTE);
    }
    fast.advance(3 * MINUTE);
    assert_eq!(slow.snapshot().state_hash, fast.snapshot().state_hash);
}

#[test]
fn host_new_game_from_own_seed_restarts_same_run() {
    let mut h = host();
    let fresh = h.snapshot();
    h.run_hours(50);
    h.apply(Command::NewGame(fresh.seed.clone()))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(h.snapshot(), fresh);
}

#[test]
fn host_bad_seed_is_refused_and_run_kept() {
    let mut h = host();
    h.run_hours(3);
    let before = h.snapshot();
    let result = h.apply(Command::NewGame("nonsense".to_owned()));
    assert!(matches!(result, Err(HostError::Seed(SeedError::Malformed))));
    assert_eq!(h.snapshot(), before);
}

#[test]
fn host_save_then_load_restores_run() {
    let mut h = host();
    h.run_hours(40);
    let bytes = h.save().unwrap_or_else(|e| panic!("{e}"));
    let saved = h.snapshot();
    h.run_hours(40);
    h.apply(Command::Load(bytes))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(h.snapshot(), saved);
}

#[test]
fn host_bad_save_is_refused() {
    let mut h = host();
    let result = h.apply(Command::Load(vec![1, 2, 3]));
    assert_eq!(result, Err(HostError::Save(SaveError::NotASave)));
}

#[test]
fn host_take_new_events_returns_each_event_once() {
    let mut h = Host::new(GenConfig::with_seed(1), BuildId::current(0), content())
        .unwrap_or_else(|e| panic!("{e}"));
    h.run_hours(5);
    let first = h.take_new_events();
    assert!(!first.is_empty());
    assert!(h.take_new_events().is_empty());
}

fn bubble_host() -> Host {
    let mut h = running(Speed::X1);
    h.apply(Command::OpenScenario("skiff_debug".to_owned()))
        .unwrap_or_else(|e| panic!("{e}"));
    h
}

#[test]
fn host_bubble_x1_runs_real_time_ticks() {
    let mut h = bubble_host();
    assert_eq!(h.advance(1_000_000), 20);
}

#[test]
fn host_bubble_snapshot_has_ship_view() {
    let h = bubble_host();
    let ship = h
        .snapshot()
        .ships
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no ship view"));
    assert_eq!(ship.crew.len(), 3);
}

#[test]
fn host_unknown_scenario_is_refused() {
    let mut h = host();
    let result = h.apply(Command::OpenScenario("nope".to_owned()));
    assert!(matches!(result, Err(HostError::Scenario(_))));
}

#[test]
fn host_ship_command_out_of_range_is_refused() {
    let mut h = bubble_host();
    let result = h.apply(Command::Ship {
        ship: 0,
        command: ShipCommand::StartFire { zone: 999 },
    });
    assert!(matches!(result, Err(HostError::Ship(_))));
}

#[test]
fn host_close_bubble_returns_to_hourly_steps() {
    let mut h = bubble_host();
    h.apply(Command::CloseBubble)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(h.snapshot().ships.is_empty());
    assert_eq!(h.advance(MINUTE), 1);
}

#[test]
fn host_bubble_save_load_restores_ship() {
    let mut h = bubble_host();
    h.apply(Command::Ship {
        ship: 0,
        command: ShipCommand::StartFire { zone: 0 },
    })
    .unwrap_or_else(|e| panic!("{e}"));
    h.advance(2_000_000);
    let bytes = h.save().unwrap_or_else(|e| panic!("{e}"));
    let saved = h.snapshot();
    h.advance(2_000_000);
    h.apply(Command::Load(bytes))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(h.snapshot().state_hash, saved.state_hash);
}

#[test]
fn host_snapshot_carries_the_galaxy_and_its_checks() {
    let s = host().snapshot();
    assert_eq!(s.galaxy.systems.len(), 60);
    assert_eq!(s.galaxy_checks.len(), 11);
    assert!(s.galaxy_checks.iter().all(|c| c.pass));
}

#[test]
fn host_snapshots_share_one_galaxy_until_a_new_game() {
    let mut h = host();
    let (a, b) = (h.snapshot(), h.snapshot());
    assert!(Arc::ptr_eq(&a.galaxy, &b.galaxy));
    let seed = seed::encode(&GenConfig::with_seed(6), &BuildId::current(9));
    h.apply(Command::NewGame(seed))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(!Arc::ptr_eq(&a.galaxy, &h.snapshot().galaxy));
}

#[test]
fn host_snapshot_carries_markets_and_traders() {
    let s = host().snapshot();
    assert_eq!(s.economy.markets.len(), s.galaxy.worlds.len());
    assert!(s.economy.traders.len() > 300);
}

#[test]
fn host_economy_view_is_shared_within_an_hour() {
    let h = host();
    let (a, b) = (h.snapshot(), h.snapshot());
    assert!(Arc::ptr_eq(&a.economy, &b.economy));
}

#[test]
fn host_economy_view_changes_after_an_hour() {
    let mut h = host();
    let before = h.snapshot();
    h.run_hours(1);
    assert!(!Arc::ptr_eq(&before.economy, &h.snapshot().economy));
}

/// The player's docked system and a world there with spare of a good.
fn player_spare(h: &Host) -> (u16, u8) {
    let view = h.snapshot().economy;
    let sys = view.player.as_ref().and_then(|p| p.docked).unwrap_or(0);
    let galaxy = h.sim().galaxy();
    for (w, world) in galaxy.worlds.iter().enumerate() {
        let m = &view.markets[w];
        if world.system != sys {
            continue;
        }
        if let Some(g) = (0..m.stock.len()).find(|&g| m.stock[g] > m.target[g]) {
            return (u16::try_from(w).unwrap_or(0), u8::try_from(g).unwrap_or(0));
        }
    }
    panic!("nothing spare");
}

#[test]
fn host_trade_while_paused_shows_in_the_next_snapshot() {
    let mut h = host();
    let before = h.snapshot().economy.player.clone();
    let (world, good) = player_spare(&h);
    let order = Order::Buy {
        world,
        good,
        qty: 1,
    };
    assert_eq!(h.apply(Command::Trade(order)), Ok(()));
    let after = h.snapshot().economy.player.clone();
    let (before, after) = (
        before.unwrap_or_else(|| panic!()),
        after.unwrap_or_else(|| panic!()),
    );
    assert!(after.credits < before.credits);
    assert_eq!(after.hold.len(), 1);
}

#[test]
fn host_trade_logs_a_traded_event() {
    let mut h = host();
    h.take_new_events();
    let (world, good) = player_spare(&h);
    let order = Order::Buy {
        world,
        good,
        qty: 1,
    };
    assert_eq!(h.apply(Command::Trade(order)), Ok(()));
    let events = h.take_new_events();
    assert!(events.iter().any(|e| matches!(
        e.kind,
        EventKind::Traded { world: w, good: g, qty: 1, sold: false, .. } if w == world && g == good
    )));
}

#[test]
fn host_refused_trade_is_a_trade_error() {
    let mut h = host();
    let result = h.apply(Command::Trade(Order::Stop));
    assert_eq!(result, Err(HostError::Trade(OrderError::NotTravelling)));
}

#[test]
fn host_travel_then_run_logs_departure_and_arrival() {
    let mut h = host();
    h.take_new_events();
    let view = h.snapshot().economy;
    let p = view.player.as_ref().unwrap_or_else(|| panic!("no player"));
    let here = p.docked.unwrap_or(0);
    let to = h
        .sim()
        .galaxy()
        .lanes_of(here)
        .map(|(o, _)| o)
        .find(|o| p.charted[usize::from(*o)])
        .unwrap_or_else(|| panic!("no charted neighbour"));
    assert_eq!(
        h.apply(Command::Trade(Order::TravelTo {
            system: to,
            world: None,
        })),
        Ok(())
    );
    h.run_hours(30);
    let events = h.take_new_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, EventKind::Departed { to: t, .. } if t == to))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, EventKind::Arrived { system, .. } if system == to))
    );
}

/// A host whose player is asked for a toll on its next departure: every
/// loaded ship is stopped, every clan asks, and a clan waits where it is.
fn host_with_a_demand() -> Host {
    let mut h = host();
    h.run_hours(24);
    h.sim.stop_player_for_tests();
    h
}

#[test]
fn host_a_demand_shows_in_the_snapshot_and_pauses() {
    let mut h = host_with_a_demand();
    h.paused = false;
    h.speed = Speed::FastForward;
    h.run_batch();
    let s = h.snapshot();
    let toll = s.toll.unwrap_or_else(|| panic!("no demand"));
    assert!(s.paused);
    assert!(toll.toll > 0 && !toll.clan.is_empty() && !toll.temper.is_empty());
    assert!(!toll.in_cargo);
}

#[test]
fn host_time_cannot_run_on_past_a_demand() {
    let mut h = host_with_a_demand();
    let hour = h.sim().clock();
    assert_eq!(
        h.apply(Command::SetPaused(false)),
        Err(HostError::DemandWaiting)
    );
    h.run_batch();
    assert_eq!(h.sim().clock(), hour);
}

#[test]
fn host_paying_the_toll_lets_time_run_again() {
    let mut h = host_with_a_demand();
    assert_eq!(h.apply(Command::Toll { pay: true }), Ok(()));
    assert!(h.snapshot().toll.is_none());
    assert_eq!(h.apply(Command::SetPaused(false)), Ok(()));
}

#[test]
fn host_answering_with_no_demand_is_refused() {
    let mut h = host();
    assert_eq!(
        h.apply(Command::Toll { pay: false }),
        Err(HostError::NoDemand)
    );
}
