//! `SimBridge`: the Godot node the UI talks to. Sends commands to the sim
//! thread and turns its snapshots and events into getters and signals.
//! Holds no game rules.

use std::sync::Arc;

use godot::prelude::*;
use sim_core::event::{Event, EventKind};
use sim_core::ship::ShipCommand;
use sim_core::time::{HOURS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_SECOND};
use sim_core::{BuildId, Command, GenConfig, Snapshot, Speed};
use sim_data::Content;

use crate::ship_dict;
use crate::sim_thread::{Output, Request, SimThread, coalesce};

/// Speeds in the order the UI numbers them (0 = x1 ... 3 = fast-forward).
const SPEEDS: [Speed; 4] = [Speed::X1, Speed::X3, Speed::X10, Speed::FastForward];

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct SimBridge {
    thread: Option<SimThread>,
    snapshot: Option<Snapshot>,
    /// Bumped whenever the bubble ship's layout changes (opened, loaded, closed).
    layout_serial: i64,
    base: Base<Node>,
}

#[godot_api]
impl INode for SimBridge {
    fn ready(&mut self) {
        let content = match Content::embedded() {
            Ok(content) => Arc::new(content),
            Err(errors) => {
                for e in errors {
                    godot_error!("SimBridge: bad content: {e}");
                }
                return;
            }
        };
        let config = GenConfig::with_seed(launch_seed());
        match SimThread::start(config, BuildId::current(sim_data::CONTENT_HASH), content) {
            Ok(thread) => self.thread = Some(thread),
            Err(message) => godot_error!("SimBridge: cannot start the sim: {message}"),
        }
    }

    /// Once per frame: the newest snapshot only, all new events in one batch,
    /// then saves and errors. Several sim publishes in one frame cost the UI
    /// one update.
    fn process(&mut self, _delta: f64) {
        let outputs = self
            .thread
            .as_ref()
            .map(SimThread::drain)
            .unwrap_or_default();
        let batch = coalesce(outputs);
        if let Some(snapshot) = batch.snapshot {
            self.receive(Output::Snapshot(snapshot));
        }
        if !batch.events.is_empty() {
            self.receive(Output::Events(batch.events));
        }
        for output in batch.rest {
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

    /// Game ticks since the start of the run (20 per game second).
    #[func]
    fn tick(&self) -> i64 {
        self.read(|s| to_i64(s.tick.0))
    }

    #[func]
    fn ticks_per_second(&self) -> i64 {
        to_i64(TICKS_PER_SECOND)
    }

    /// Opens the ship bubble for a content scenario (e.g. `skiff_debug`).
    #[func]
    fn open_scenario(&self, id: GString) {
        self.send(Request::Command(Command::OpenScenario(id.to_string())));
    }

    #[func]
    fn close_bubble(&self) {
        self.send(Request::Command(Command::CloseBubble));
    }

    #[func]
    fn has_ship(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| s.ship.is_some())
    }

    /// Changes whenever `ship_layout()` would return a different layout.
    #[func]
    fn ship_layout_serial(&self) -> i64 {
        self.layout_serial
    }

    /// The bubble ship's fixed structure (empty when there is no ship).
    #[func]
    fn ship_layout(&self) -> VarDictionary {
        self.ship_view()
            .map(|v| ship_dict::layout(&v.layout))
            .unwrap_or_default()
    }

    /// The bubble ship's changing state (empty when there is no ship).
    #[func]
    fn ship_state(&self) -> VarDictionary {
        self.ship_view().map(ship_dict::state).unwrap_or_default()
    }

    #[func]
    fn breach(&self, zone: i64, area_m2: f64) {
        self.ship(|| {
            Some(ShipCommand::Breach {
                zone: index(zone)?,
                area_m2,
            })
        });
    }

    #[func]
    fn start_fire(&self, zone: i64) {
        self.ship(|| Some(ShipCommand::StartFire { zone: index(zone)? }));
    }

    #[func]
    fn set_conduit_intact(&self, conduit: i64, intact: bool) {
        self.ship(|| {
            let conduit = index(conduit)?;
            Some(if intact {
                ShipCommand::RepairConduit { conduit }
            } else {
                ShipCommand::CutConduit { conduit }
            })
        });
    }

    #[func]
    fn set_breaker(&self, conduit: i64, closed: bool) {
        self.ship(|| {
            Some(ShipCommand::SetBreaker {
                conduit: index(conduit)?,
                closed,
            })
        });
    }

    /// `state`: 0 open, 1 closed, 2 sealed.
    #[func]
    fn set_door(&self, door: i64, state: i64) {
        self.ship(|| {
            Some(ShipCommand::SetDoor {
                door: index(door)?,
                state: ship_dict::door_from_code(state)?,
            })
        });
    }

    /// `order`: idle, go_to, man_post, fight_fire or patch_breach; `target`
    /// is a zone (or a system for man_post).
    #[func]
    fn order_crew(&self, crew: i64, order: GString, target: i64) {
        self.ship(|| {
            let order = ship_dict::order_from_parts(&order.to_string(), target)?;
            Some(ShipCommand::Order {
                crew: index(crew)?,
                order,
            })
        });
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

    fn ship_view(&self) -> Option<&sim_core::ship::view::ShipView> {
        self.snapshot.as_ref().and_then(|s| s.ship.as_ref())
    }

    /// Sends a ship command, or reports a bad argument from the UI.
    fn ship(&self, build: impl FnOnce() -> Option<ShipCommand>) {
        match build() {
            Some(command) => self.send(Request::Command(Command::Ship(command))),
            None => godot_error!("SimBridge: invalid ship command arguments"),
        }
    }

    fn read<T: Default>(&self, f: impl Fn(&Snapshot) -> T) -> T {
        self.snapshot.as_ref().map(f).unwrap_or_default()
    }

    fn receive(&mut self, output: Output) {
        match output {
            Output::Snapshot(snapshot) => {
                if layout_changed(self.snapshot.as_ref(), &snapshot) {
                    self.layout_serial += 1;
                }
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

/// `{id, tick, day, hour, kind, ...}`. Toy kinds: `"met"` adds `a`, `b`;
/// `"border"` adds `drifter`, `eastward`. Ship kinds add the index they name
/// (`zone`, `door`, `conduit`, `system` or `crew`) and, where one applies,
/// `value`. Wording is left to the UI.
fn event_to_dict(event: &Event) -> VarDictionary {
    let hours = event.tick.0 / TICKS_PER_HOUR;
    let mut dict = vdict! {
        "id" => to_i64(event.id.0),
        "tick" => to_i64(event.tick.0),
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
        ref ship => {
            let (kind, key, index, value) = ship_event_parts(ship);
            dict.set("kind", kind);
            if !key.is_empty() {
                dict.set(key, index);
            }
            dict.set("value", value);
        }
    }
    dict
}

/// `(kind, index key, index, value)` for ship and bubble events.
fn ship_event_parts(kind: &EventKind) -> (&'static str, &'static str, i64, i64) {
    use EventKind as E;
    match *kind {
        E::BubbleOpened => ("bubble_opened", "", 0, 0),
        E::BubbleClosed => ("bubble_closed", "", 0, 0),
        E::Breached { zone, area_cm2 } => ("breached", "zone", zone.into(), area_cm2.into()),
        E::BreachSealed { zone } => ("breach_sealed", "zone", zone.into(), 0),
        E::FireStarted { zone } => ("fire_started", "zone", zone.into(), 0),
        E::FireOut { zone } => ("fire_out", "zone", zone.into(), 0),
        E::ConduitChanged { conduit, intact } => {
            ("conduit", "conduit", conduit.into(), intact.into())
        }
        E::DoorChanged { door, state } => ("door", "door", door.into(), state.into()),
        E::PowerChanged { system, on } => ("power", "system", system.into(), on.into()),
        E::SystemOverheated { system } => ("overheated", "system", system.into(), 0),
        E::SystemRecovered { system } => ("recovered", "system", system.into(), 0),
        E::CrewDied { crew } => ("crew_died", "crew", crew.into(), 0),
        E::CrewBlocked { crew } => ("crew_blocked", "crew", crew.into(), 0),
        E::DriftersMet { .. } | E::BorderCrossed { .. } => ("other", "", 0, 0),
    }
}

/// Whether the ship layout differs between two snapshots (by identity).
fn layout_changed(old: Option<&Snapshot>, new: &Snapshot) -> bool {
    let old_layout = old.and_then(|s| s.ship.as_ref()).map(|v| &v.layout);
    let new_layout = new.ship.as_ref().map(|v| &v.layout);
    match (old_layout, new_layout) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    }
}

/// A non-negative index from GDScript.
fn index(value: i64) -> Option<usize> {
    usize::try_from(value).ok()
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
