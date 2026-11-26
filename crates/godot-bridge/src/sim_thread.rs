//! Runs the sim host on its own thread (DESIGN.md §16, sim/UI boundary).
//!
//! No Godot types here, so it is testable without the engine. Requests go in
//! over a channel; snapshots, events and errors come back over another.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sim_core::event::Event;
use sim_core::{BuildId, Command, GenConfig, Host, Snapshot};

/// How long the thread waits for a request while paused.
const IDLE_WAIT: Duration = Duration::from_millis(50);
/// Loop period while running at a fixed speed.
const FRAME: Duration = Duration::from_millis(8);
/// Real time a fast-forward frame may spend stepping.
const FAST_FORWARD_BUDGET: Duration = Duration::from_millis(12);
/// Hours per fast-forward batch, between budget checks.
const FAST_FORWARD_BATCH: u64 = 24;
/// Newest events forwarded per publish; older ones in a burst are skipped for display.
pub const MAX_EVENTS_PER_PUBLISH: usize = 50;

/// A request to the sim thread.
#[derive(Debug)]
pub enum Request {
    Command(Command),
    Save(PathBuf),
    Load(PathBuf),
    Quit,
}

/// Something the sim thread reports back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Snapshot(Snapshot),
    Events(Vec<Event>),
    Saved(PathBuf),
    Error(String),
}

/// Handle to the running sim thread. Quits and joins on drop.
pub struct SimThread {
    requests: Sender<Request>,
    outputs: Receiver<Output>,
    handle: Option<JoinHandle<()>>,
}

impl SimThread {
    /// Starts a paused run from `config` on a new thread.
    pub fn start(config: GenConfig, build: BuildId) -> Result<Self, String> {
        let host = Host::new(config, build).map_err(|e| e.to_string())?;
        let (request_tx, request_rx) = mpsc::channel();
        let (output_tx, output_rx) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("frontiers-sim".to_owned())
            .spawn(move || run(host, &request_rx, &output_tx))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            requests: request_tx,
            outputs: output_rx,
            handle: Some(handle),
        })
    }

    /// Sends a request. A stopped thread is reported on the output channel's end.
    pub fn send(&self, request: Request) {
        let _ = self.requests.send(request);
    }

    /// Everything reported since the last call.
    pub fn drain(&self) -> Vec<Output> {
        self.outputs.try_iter().collect()
    }
}

impl Drop for SimThread {
    fn drop(&mut self) {
        let _ = self.requests.send(Request::Quit);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// The thread body: handle requests, step the sim, publish changes.
fn run(mut host: Host, requests: &Receiver<Request>, outputs: &Sender<Output>) {
    publish(&mut host, outputs);
    let mut last = Instant::now();
    loop {
        let wait = if host.is_paused() { IDLE_WAIT } else { FRAME };
        let mut changed = match requests.recv_timeout(wait) {
            Ok(Request::Quit) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(request) => handle(&mut host, request, outputs),
            Err(RecvTimeoutError::Timeout) => false,
        };
        for request in requests.try_iter() {
            if matches!(request, Request::Quit) {
                return;
            }
            changed |= handle(&mut host, request, outputs);
        }
        let now = Instant::now();
        changed |= step(&mut host, now.duration_since(last)) > 0;
        last = now;
        if changed {
            publish(&mut host, outputs);
        }
    }
}

/// Steps the host for one loop iteration. Returns hours run.
fn step(host: &mut Host, elapsed: Duration) -> u64 {
    if !host.is_fast_forward() {
        let micros = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
        return host.advance(micros);
    }
    let start = Instant::now();
    let mut hours = 0;
    while start.elapsed() < FAST_FORWARD_BUDGET {
        host.run_hours(FAST_FORWARD_BATCH);
        hours += FAST_FORWARD_BATCH;
    }
    hours
}

/// Handles one request. Returns whether the run changed.
fn handle(host: &mut Host, request: Request, outputs: &Sender<Output>) -> bool {
    let result = match request {
        Request::Command(command) => host.apply(command).map_err(|e| e.to_string()),
        Request::Save(path) => save(host, &path).map(|()| {
            let _ = outputs.send(Output::Saved(path));
        }),
        Request::Load(path) => std::fs::read(&path)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))
            .and_then(|bytes| host.apply(Command::Load(bytes)).map_err(|e| e.to_string())),
        Request::Quit => Ok(()),
    };
    match result {
        Ok(()) => true,
        Err(message) => {
            let _ = outputs.send(Output::Error(message));
            false
        }
    }
}

fn save(host: &Host, path: &PathBuf) -> Result<(), String> {
    let bytes = host.save().map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

fn publish(host: &mut Host, outputs: &Sender<Output>) {
    let mut events = host.take_new_events();
    if events.len() > MAX_EVENTS_PER_PUBLISH {
        events.drain(..events.len() - MAX_EVENTS_PER_PUBLISH);
    }
    if !events.is_empty() {
        let _ = outputs.send(Output::Events(events));
    }
    let _ = outputs.send(Output::Snapshot(host.snapshot()));
}

#[cfg(test)]
mod tests;
