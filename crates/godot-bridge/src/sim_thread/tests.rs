use super::*;
use sim_core::Speed;

fn start() -> SimThread {
    let content = Arc::new(Content::embedded().unwrap_or_else(|e| panic!("{e:?}")));
    SimThread::start(GenConfig::with_seed(3), BuildId::current(0), content)
        .unwrap_or_else(|e| panic!("{e}"))
}

/// Waits up to two seconds for an output matching `pred`.
fn wait_for(thread: &SimThread, pred: impl Fn(&Output) -> bool) -> Option<Output> {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if let Some(found) = thread.drain().into_iter().find(|o| pred(o)) {
            return Some(found);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

fn snapshot_where(thread: &SimThread, pred: impl Fn(&Snapshot) -> bool) -> Option<Snapshot> {
    match wait_for(thread, |o| matches!(o, Output::Snapshot(s) if pred(s))) {
        Some(Output::Snapshot(s)) => Some(s),
        _ => None,
    }
}

#[test]
fn sim_thread_publishes_paused_snapshot_on_start() {
    let thread = start();
    let snap = snapshot_where(&thread, |_| true);
    assert!(snap.is_some_and(|s| s.paused && s.tick.0 == 0));
}

#[test]
fn sim_thread_fast_forward_advances_time() {
    let thread = start();
    thread.send(Request::Command(Command::SetSpeed(Speed::FastForward)));
    thread.send(Request::Command(Command::SetPaused(false)));
    assert!(snapshot_where(&thread, |s| s.day > 0).is_some());
}

#[test]
fn sim_thread_bad_seed_reports_error() {
    let thread = start();
    thread.send(Request::Command(Command::NewGame("nope".to_owned())));
    assert!(wait_for(&thread, |o| matches!(o, Output::Error(_))).is_some());
}

#[test]
fn sim_thread_save_and_load_round_trip() {
    let path = std::env::temp_dir().join("frontiers-sim-thread-test.frsave");
    let thread = start();
    thread.send(Request::Save(path.clone()));
    assert!(wait_for(&thread, |o| matches!(o, Output::Saved(_))).is_some());
    thread.send(Request::Load(path.clone()));
    assert!(snapshot_where(&thread, |s| s.tick.0 == 0).is_some());
    let _ = std::fs::remove_file(path);
}

#[test]
fn sim_thread_missing_save_reports_error() {
    let thread = start();
    thread.send(Request::Load(PathBuf::from("does/not/exist.frsave")));
    assert!(
        wait_for(
            &thread,
            |o| matches!(o, Output::Error(m) if m.contains("Cannot read"))
        )
        .is_some()
    );
}

#[test]
fn sim_thread_drop_stops_thread() {
    let thread = start();
    drop(thread); // Joins; the test hangs if the thread never quits.
}

#[test]
fn sim_thread_bubble_publishes_ship_view() {
    let thread = start();
    thread.send(Request::Command(Command::OpenScenario(
        "skiff_debug".to_owned(),
    )));
    assert!(snapshot_where(&thread, |s| s.ship.is_some()).is_some());
}
