//! `SimBridge`: the Godot node the UI talks to. Sends commands to the sim
//! thread and turns its snapshots and events into getters and signals.
//! Holds no game rules.

use godot::prelude::*;
use sim_core::event::{Event, EventKind};
use sim_core::time::{HOURS_PER_DAY, TICKS_PER_HOUR};
use sim_core::{BuildId, Command, GenConfig, Snapshot, Speed};

use crate::sim_thread::{Output, Request, SimThread};

/// Speeds in the order the UI numbers them (0 = x1 ... 3 = fast-forward).
const SPEEDS: [Speed; 4] = [Speed::X1, Speed::X3, Speed::X10, Speed::FastForward];

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct SimBridge {
    thread: Option<SimThread>,
    snapshot: Option<Snapshot>,
    base: Base<Node>,
}

#[godot_api]
impl INode for SimBridge {
    fn ready(&mut self) {
        let config = GenConfig::with_seed(launch_seed());
        match SimThread::start(config, BuildId::current(sim_data::CONTENT_HASH)) {
            Ok(thread) => self.thread = Some(thread),
            Err(message) => godot_error!("SimBridge: cannot start the sim: {message}"),
        }
    }

    fn process(&mut self, _delta: f64) {
        let outputs = self
            .thread
            .as_ref()
            .map(SimThread::drain)
            .unwrap_or_default();
        for output in outputs {
            self.receive(output);
        }
    }

    fn exit_tree(&mut self) {
        self.thread = None; // Drop quits and joins the thread.
    }
}

#[godot_api]
impl SimBridge {
    /// A new snapshot arrived; read it through the getters.
    #[signal]
    fn snapshot_changed();
    /// New events, oldest first. Each is a Dictionary (see `event_to_dict`).
    #[signal]
    fn events_added(events: VarArray);
    /// A command failed; `message` is player-readable.
    #[signal]
    fn command_failed(message: GString);
    /// The run was saved to `path`.
    #[signal]
    fn game_saved(path: GString);

    #[func]
    fn set_paused(&self, paused: bool) {
        self.send(Request::Command(Command::SetPaused(paused)));
    }

    /// 0 = x1, 1 = x3, 2 = x10, 3 = fast-forward. Out-of-range values are ignored.
    #[func]
    fn set_speed(&self, index: i64) {
        if let Some(speed) = usize::try_from(index).ok().and_then(|i| SPEEDS.get(i)) {
            self.send(Request::Command(Command::SetSpeed(*speed)));
        }
    }

    #[func]
    fn new_game(&self, seed: GString) {
        self.send(Request::Command(Command::NewGame(seed.to_string())));
    }

    /// Saves to an absolute file path (globalise `user://` paths first).
    #[func]
    fn save_game(&self, path: GString) {
        self.send(Request::Save(path.to_string().into()));
    }

    #[func]
    fn load_game(&self, path: GString) {
        self.send(Request::Load(path.to_string().into()));
    }

    #[func]
    fn has_snapshot(&self) -> bool {
        self.snapshot.is_some()
    }

    #[func]
    fn day(&self) -> i64 {
        self.read(|s| to_i64(s.day))
    }

    #[func]
    fn hour_of_day(&self) -> i64 {
        self.read(|s| to_i64(s.hour_of_day))
    }

    #[func]
    fn state_hash_hex(&self) -> GString {
        GString::from(&format!("{:016X}", self.read(|s| s.state_hash)))
    }

    #[func]
    fn event_count(&self) -> i64 {
        self.read(|s| to_i64(s.event_count))
    }

    #[func]
    fn is_paused(&self) -> bool {
        self.snapshot.as_ref().is_none_or(|s| s.paused)
    }

    #[func]
    fn speed_index(&self) -> i64 {
        self.read(|s| speed_index(s.speed))
    }

    #[func]
    fn seed_string(&self) -> GString {
        GString::from(&self.read(|s| s.seed.clone()))
    }
}

impl SimBridge {
    fn send(&self, request: Request) {
        match &self.thread {
            Some(thread) => thread.send(request),
            None => godot_error!("SimBridge: the sim is not running"),
        }
    }

    fn read<T: Default>(&self, f: impl Fn(&Snapshot) -> T) -> T {
        self.snapshot.as_ref().map(f).unwrap_or_default()
    }

    fn receive(&mut self, output: Output) {
        match output {
            Output::Snapshot(snapshot) => {
                self.snapshot = Some(snapshot);
                self.signals().snapshot_changed().emit();
            }
            Output::Events(events) => {
                let array: VarArray = events
                    .iter()
                    .map(|e| event_to_dict(e).to_variant())
                    .collect();
                self.signals().events_added().emit(&array);
            }
            Output::Saved(path) => {
                let path = GString::from(&path.display().to_string());
                self.signals().game_saved().emit(&path);
            }
            Output::Error(message) => {
                self.signals()
                    .command_failed()
                    .emit(&GString::from(&message));
            }
        }
    }
}

/// `{id, day, hour, kind, ...}`: kind `"met"` adds `a`, `b`; kind `"border"`
/// adds `drifter`, `eastward`. Wording is left to the UI.
fn event_to_dict(event: &Event) -> VarDictionary {
    let hours = event.tick.0 / TICKS_PER_HOUR;
    let mut dict = vdict! {
        "id" => to_i64(event.id.0),
        "day" => to_i64(hours / HOURS_PER_DAY),
        "hour" => to_i64(hours % HOURS_PER_DAY),
    };
    match event.kind {
        EventKind::DriftersMet { a, b } => {
            dict.set("kind", "met");
            dict.set("a", i64::from(a));
            dict.set("b", i64::from(b));
        }
        EventKind::BorderCrossed { drifter, eastward } => {
            dict.set("kind", "border");
            dict.set("drifter", i64::from(drifter));
            dict.set("eastward", eastward);
        }
    }
    dict
}

fn speed_index(speed: Speed) -> i64 {
    SPEEDS
        .iter()
        .position(|s| *s == speed)
        .and_then(|i| i64::try_from(i).ok())
        .unwrap_or(0)
}

fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// A different seed each launch. Picked here, outside the sim, so system time
/// never enters `sim-core`; the run itself is fully determined by this seed.
fn launch_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // Low 64 bits of the nanosecond clock; truncation intended.
    #[allow(clippy::cast_possible_truncation)]
    let seed = nanos as u64;
    seed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_index_round_trips_all_speeds() {
        for (i, speed) in SPEEDS.iter().enumerate() {
            assert_eq!(usize::try_from(speed_index(*speed)).ok(), Some(i));
        }
    }

    #[test]
    fn to_i64_saturates() {
        assert_eq!(to_i64(u64::MAX), i64::MAX);
    }
}
