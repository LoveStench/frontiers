use super::*;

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
    assert_eq!(s.galaxy_checks.len(), 10);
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
