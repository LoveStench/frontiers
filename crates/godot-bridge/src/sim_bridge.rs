//! `SimBridge`: the Godot node the UI talks to. Sends commands to the sim
//! thread and turns its snapshots and events into getters and signals.
//! Holds no game rules.

use std::sync::Arc;

use godot::prelude::*;
use sim_core::boarding::OfficerInput;
use sim_core::combat::CombatCommand;
use sim_core::economy::orders::Order;
use sim_core::event::{Event, EventKind};
use sim_core::ship::ShipCommand;
use sim_core::time::{HOURS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_SECOND};
use sim_core::{BuildId, Command, GenConfig, Snapshot, Speed};
use sim_data::Content;

use crate::sim_thread::{Output, Request, SimThread, coalesce};
use crate::{
    boarding_dict, combat_dict, economy_dict, factions_dict, galaxy_dict, player_dict, ship_dict,
};

/// Speeds in the order the UI numbers them (0 = x1 ... 3 = fast-forward).
const SPEEDS: [Speed; 4] = [Speed::X1, Speed::X3, Speed::X10, Speed::FastForward];

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct SimBridge {
    thread: Option<SimThread>,
    snapshot: Option<Snapshot>,
    /// Bumped whenever the bubble ship's layout changes (opened, loaded, closed).
    layout_serial: i64,
    /// Bumped whenever a different galaxy arrives (new game or load).
    galaxy_serial: i64,
    /// Bumped whenever the economy view changes (at most once a game hour).
    economy_serial: i64,
    /// Bumped whenever the factions view changes (at most once a game hour).
    factions_serial: i64,
    /// `(id, name)` of every good, in goods order.
    goods: Vec<(String, String)>,
    base: Base<Node>,
}

#[godot_api]
impl INode for SimBridge {
    fn ready(&mut self) {
        let content = match Content::embedded() {
            Ok(content) => {
                self.goods = content
                    .economy
                    .goods
                    .iter()
                    .map(|(id, g)| (id.clone(), g.name.clone()))
                    .collect();
                Arc::new(content)
            }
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
            self.receive(Output::Snapshot(Box::new(snapshot)));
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
        self.snapshot.as_ref().is_some_and(|s| !s.ships.is_empty())
    }

    /// Changes whenever `ship_layout()` would return a different layout.
    #[func]
    fn ship_layout_serial(&self) -> i64 {
        self.layout_serial
    }

    /// Bubble ship 0's fixed structure (empty when there is no ship).
    #[func]
    fn ship_layout(&self) -> VarDictionary {
        self.ship_layout_of(0)
    }

    /// Bubble ship 0's changing state (empty when there is no ship).
    #[func]
    fn ship_state(&self) -> VarDictionary {
        self.ship_state_of(0)
    }

    /// Ships in the bubble (0, 1 or 2).
    #[func]
    fn ship_count(&self) -> i64 {
        self.read(|s| to_i64(s.ships.len() as u64))
    }

    #[func]
    fn ship_layout_of(&self, ship: i64) -> VarDictionary {
        self.ship_view(ship)
            .map(|v| ship_dict::layout(&v.layout))
            .unwrap_or_default()
    }

    #[func]
    fn ship_state_of(&self, ship: i64) -> VarDictionary {
        self.ship_view(ship)
            .map(ship_dict::state)
            .unwrap_or_default()
    }

    #[func]
    fn has_combat(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| s.combat.is_some())
    }

    /// The fight (see `combat_dict::combat`); empty when there is none.
    #[func]
    fn combat_state(&self) -> VarDictionary {
        let Some(s) = self.snapshot.as_ref() else {
            return VarDictionary::new();
        };
        s.combat
            .as_ref()
            .map(|c| combat_dict::combat(c, &s.ships, s.abstract_mode))
            .unwrap_or_default()
    }

    /// Energy split for `side`, in percent.
    #[func]
    fn set_split(&self, side: i64, guns: i64, thrusters: i64, shields: i64) {
        self.combat(side, || {
            Some(CombatCommand::Split(combat_dict::split_from(
                guns, thrusters, shields,
            )?))
        });
    }

    /// `order`: close, hold or open.
    #[func]
    fn set_range_order(&self, side: i64, order: GString) {
        self.combat(side, || {
            Some(CombatCommand::Range(combat_dict::range_from_name(
                &order.to_string(),
            )?))
        });
    }

    /// `facing`: bow, port, starboard or stern.
    #[func]
    fn set_facing(&self, side: i64, facing: GString) {
        self.combat(side, || {
            Some(CombatCommand::Facing(combat_dict::facing_from_name(
                &facing.to_string(),
            )?))
        });
    }

    #[func]
    fn set_fire(&self, side: i64, at_will: bool) {
        self.combat(side, || Some(CombatCommand::Fire(at_will)));
    }

    /// Switch the bubble to abstract (true) or full-fidelity (false) stepping.
    #[func]
    fn set_abstract(&self, abstract_mode: bool) {
        self.send(Request::Command(Command::SetAbstract(abstract_mode)));
    }

    #[func]
    fn has_boarding(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| s.boarding.is_some())
    }

    /// The boarding (see `boarding_dict::boarding`); empty when there is none.
    #[func]
    fn boarding_state(&self) -> VarDictionary {
        self.snapshot
            .as_ref()
            .and_then(|s| s.boarding.as_ref())
            .map(boarding_dict::boarding)
            .unwrap_or_default()
    }

    /// Ship time in the bubble, ticks (runs while galaxy time is stopped).
    #[func]
    fn ship_ticks(&self) -> i64 {
        self.read(|s| to_i64(s.ship_ticks))
    }

    /// The officer's input this frame. `weapon` is -1 for no switch.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn boarding_input(
        &self,
        move_dir: Vector2,
        aim: f64,
        fire: bool,
        reload: bool,
        grenade: bool,
        medkit: bool,
        use_: bool,
        weapon: i64,
    ) {
        let input = OfficerInput {
            move_x: f64::from(move_dir.x),
            move_y: f64::from(move_dir.y),
            aim,
            fire,
            reload,
            grenade,
            medkit,
            use_,
            weapon: u8::try_from(weapon).ok(),
        };
        self.send(Request::Command(Command::Boarding(input)));
    }

    #[func]
    fn is_abstract(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| s.abstract_mode)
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

    /// The seed string for seed number `number` with the current galaxy's
    /// shape (system and region counts); empty before the first snapshot.
    #[func]
    fn seed_for_number(&self, number: i64) -> GString {
        let build = BuildId::current(sim_data::CONTENT_HASH);
        let current = self.read(|s| s.seed.clone());
        let Ok(config) = sim_core::seed::decode(&current, &build) else {
            return GString::new();
        };
        let config = GenConfig {
            seed: number.cast_unsigned(),
            ..config
        };
        GString::from(&sim_core::seed::encode(&config, &build))
    }

    /// Changes whenever `galaxy_state()` would return a different galaxy.
    #[func]
    fn galaxy_serial(&self) -> i64 {
        self.galaxy_serial
    }

    /// The galaxy (see `galaxy_dict::galaxy`); empty before the first snapshot.
    #[func]
    fn galaxy_state(&self) -> VarDictionary {
        self.read(|s| galaxy_dict::galaxy(&s.galaxy))
    }

    /// Changes whenever `economy_state()` would return something new.
    #[func]
    fn economy_serial(&self) -> i64 {
        self.economy_serial
    }

    /// Markets and traders (see `economy_dict::economy`); empty before the
    /// first snapshot.
    #[func]
    fn economy_state(&self) -> VarDictionary {
        self.read(|s| economy_dict::economy(&s.economy))
    }

    /// One world's market (see `economy_dict::economy`), without building
    /// the whole economy; empty for an unknown world.
    #[func]
    fn market_state(&self, world: i64) -> VarDictionary {
        self.read(|s| {
            usize::try_from(world)
                .ok()
                .and_then(|w| s.economy.markets.get(w))
                .map(economy_dict::market)
                .unwrap_or_default()
        })
    }

    /// `[{id, name}]` for every good, in the order the economy's per-good
    /// arrays use.
    #[func]
    fn goods(&self) -> VarArray {
        self.goods
            .iter()
            .map(|(id, name)| vdict! { "id" => id.as_str(), "name" => name.as_str() }.to_variant())
            .collect()
    }

    /// Changes whenever `factions_state()` would return something new.
    #[func]
    fn factions_serial(&self) -> i64 {
        self.factions_serial
    }

    /// Factions' beliefs and the latest headlines (see
    /// `factions_dict::factions`); empty before the first snapshot.
    #[func]
    fn factions_state(&self) -> VarDictionary {
        self.read(|s| factions_dict::factions(&s.factions))
    }

    /// The player's trader (see `player_dict::player`); empty with none.
    #[func]
    fn player_state(&self) -> VarDictionary {
        self.read(|s| player_dict::player(&s.economy))
    }

    /// What buying (or selling) `qty` of `good` at `world` would come to at
    /// today's stock: `{ok, total, price_after}`.
    #[func]
    fn quote(&self, world: i64, good: i64, qty: i64, sell: bool) -> VarDictionary {
        self.read(|s| player_dict::quote(&s.economy, world, good, qty, sell))
    }

    #[func]
    fn buy(&self, world: i64, good: i64, qty: i64) {
        self.trade(|| {
            Some(Order::Buy {
                world: u16::try_from(world).ok()?,
                good: u8::try_from(good).ok()?,
                qty: u32::try_from(qty).ok()?,
            })
        });
    }

    #[func]
    fn sell(&self, world: i64, good: i64, qty: i64) {
        self.trade(|| {
            Some(Order::Sell {
                world: u16::try_from(world).ok()?,
                good: u8::try_from(good).ok()?,
                qty: u32::try_from(qty).ok()?,
            })
        });
    }

    #[func]
    fn travel_to(&self, system: i64) {
        self.trade(|| {
            Some(Order::TravelTo {
                system: u16::try_from(system).ok()?,
                world: None,
            })
        });
    }

    /// Travel to planet `world` of `system` (a flight within the system you
    /// are docked in).
    #[func]
    fn travel_to_world(&self, system: i64, world: i64) {
        self.trade(|| {
            Some(Order::TravelTo {
                system: u16::try_from(system).ok()?,
                world: Some(u16::try_from(world).ok()?),
            })
        });
    }

    /// The toll demand waiting for the player's answer (`{}` if none).
    #[func]
    fn toll_demand(&self) -> VarDictionary {
        self.read(|s| player_dict::toll(s.toll.as_ref()))
    }

    /// Answer the waiting toll demand.
    #[func]
    fn answer_toll(&self, pay: bool) {
        self.send(Request::Command(Command::Toll { pay }));
    }

    /// Stop at the next system on the route.
    #[func]
    fn stop_travel(&self) {
        self.trade(|| Some(Order::Stop));
    }

    /// The galaxy's §14b rule checks: `[{id, pass, detail}]`.
    #[func]
    fn galaxy_rules(&self) -> VarArray {
        self.read(|s| galaxy_dict::rules(&s.galaxy_checks))
    }
}

impl SimBridge {
    fn send(&self, request: Request) {
        match &self.thread {
            Some(thread) => thread.send(request),
            None => godot_error!("SimBridge: the sim is not running"),
        }
    }

    fn ship_view(&self, ship: i64) -> Option<&sim_core::ship::view::ShipView> {
        let i = index(ship)?;
        self.snapshot.as_ref().and_then(|s| s.ships.get(i))
    }

    /// Sends a command to ship 0 (the debug views' tools act on it), or
    /// reports a bad argument from the UI.
    fn ship(&self, build: impl FnOnce() -> Option<ShipCommand>) {
        match build() {
            Some(command) => self.send(Request::Command(Command::Ship { ship: 0, command })),
            None => godot_error!("SimBridge: invalid ship command arguments"),
        }
    }

    /// Sends a trade order for the player, or reports a bad argument.
    fn trade(&self, build: impl FnOnce() -> Option<Order>) {
        match build() {
            Some(order) => self.send(Request::Command(Command::Trade(order))),
            None => godot_error!("SimBridge: invalid trade order arguments"),
        }
    }

    /// Sends a combat order for `side`, or reports a bad argument from the UI.
    fn combat(&self, side: i64, build: impl FnOnce() -> Option<CombatCommand>) {
        match (index(side), build()) {
            (Some(side), Some(command)) => {
                self.send(Request::Command(Command::Combat { side, command }))
            }
            _ => godot_error!("SimBridge: invalid combat order arguments"),
        }
    }

    fn read<T: Default>(&self, f: impl Fn(&Snapshot) -> T) -> T {
        self.snapshot.as_ref().map(f).unwrap_or_default()
    }

    /// Bumps each serial whose part of the snapshot changed.
    fn bump_serials(&mut self, snapshot: &Snapshot) {
        let old = self.snapshot.as_ref();
        if layout_changed(old, snapshot) {
            self.layout_serial += 1;
        }
        if !old.is_some_and(|o| Arc::ptr_eq(&o.galaxy, &snapshot.galaxy)) {
            self.galaxy_serial += 1;
        }
        if !old.is_some_and(|o| Arc::ptr_eq(&o.economy, &snapshot.economy)) {
            self.economy_serial += 1;
        }
        if !old.is_some_and(|o| Arc::ptr_eq(&o.factions, &snapshot.factions)) {
            self.factions_serial += 1;
        }
    }

    fn receive(&mut self, output: Output) {
        match output {
            Output::Snapshot(snapshot) => {
                self.bump_serials(&snapshot);
                self.snapshot = Some(*snapshot);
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

/// `{id, tick, day, hour, kind, ...}`. `"galaxy_generated"` adds `systems` and
/// `attempts`. Ship kinds add the index they name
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
    if player_dict::trade_event(&event.kind, &mut dict) {
        return dict;
    }
    match event.kind {
        EventKind::GalaxyGenerated { systems, attempts } => {
            dict.set("kind", "galaxy_generated");
            dict.set("systems", i64::from(systems));
            dict.set("attempts", i64::from(attempts));
        }
        ref ship => {
            let (kind, ship, key, index, value) = ship_event_parts(ship);
            dict.set("kind", kind);
            dict.set("ship", i64::from(ship));
            if !key.is_empty() {
                dict.set(key, index);
            }
            dict.set("value", value);
        }
    }
    dict
}

/// `(kind, ship, index key, index, value)` for ship, combat and bubble events.
fn ship_event_parts(kind: &EventKind) -> (&'static str, u8, &'static str, i64, i64) {
    use EventKind as E;
    if let Some(parts) = boarding_event_parts(kind) {
        return parts;
    }
    match *kind {
        E::BubbleOpened => ("bubble_opened", 0, "", 0, 0),
        E::BubbleClosed => ("bubble_closed", 0, "", 0, 0),
        E::Breached {
            ship,
            zone,
            area_cm2,
        } => ("breached", ship, "zone", zone.into(), area_cm2.into()),
        E::BreachSealed { ship, zone } => ("breach_sealed", ship, "zone", zone.into(), 0),
        E::FireStarted { ship, zone } => ("fire_started", ship, "zone", zone.into(), 0),
        E::FireOut { ship, zone } => ("fire_out", ship, "zone", zone.into(), 0),
        E::ConduitChanged {
            ship,
            conduit,
            intact,
        } => ("conduit", ship, "conduit", conduit.into(), intact.into()),
        E::DoorChanged { ship, door, state } => ("door", ship, "door", door.into(), state.into()),
        E::PowerChanged { ship, system, on } => ("power", ship, "system", system.into(), on.into()),
        E::SystemOverheated { ship, system } => ("overheated", ship, "system", system.into(), 0),
        E::SystemRecovered { ship, system } => ("recovered", ship, "system", system.into(), 0),
        E::SystemBroken { ship, system } => ("broken", ship, "system", system.into(), 0),
        E::SystemRepaired { ship, system } => ("repaired", ship, "system", system.into(), 0),
        E::CrewDied { ship, crew } => ("crew_died", ship, "crew", crew.into(), 0),
        E::CrewBlocked { ship, crew } => ("crew_blocked", ship, "crew", crew.into(), 0),
        E::VolleyFired { ship, system } => ("volley_fired", ship, "system", system.into(), 0),
        E::VolleyMissed { ship } => ("volley_missed", ship, "", 0, 0),
        E::VolleyHit {
            ship,
            absorbed,
            hull,
        } => ("volley_hit", ship, "absorbed", absorbed.into(), hull.into()),
        E::ShieldDown { ship } => ("shield_down", ship, "", 0, 0),
        E::CombatEnded { winner } => ("combat_ended", 0, "", 0, winner.into()),
        E::FidelityChanged { abstract_mode } => ("fidelity", 0, "", 0, abstract_mode.into()),
        _ => ("other", 0, "", 0, 0),
    }
}
/// Boarding events: `unit` 0 is the officer, 1 + i is enemy i.
fn boarding_event_parts(kind: &EventKind) -> Option<(&'static str, u8, &'static str, i64, i64)> {
    use EventKind as E;
    Some(match *kind {
        E::ShotFired { unit } => ("shot", 0, "unit", unit.into(), 0),
        E::UnitHit { unit, damage } => ("unit_hit", 0, "unit", unit.into(), damage.into()),
        E::UnitKilled { unit } => ("unit_killed", 0, "unit", unit.into(), 0),
        E::ShieldBroken => ("shield_broken", 0, "", 0, 0),
        E::ReloadStarted { weapon } => ("reload", 0, "weapon", weapon.into(), 0),
        E::MedkitUsed => ("medkit", 0, "", 0, 0),
        E::GrenadeThrown => ("grenade_thrown", 0, "", 0, 0),
        E::GrenadeExploded { zone } => ("grenade_exploded", 0, "zone", zone.into(), 0),
        E::Used => ("used", 0, "", 0, 0),
        E::Surrendered => ("surrendered", 0, "", 0, 0),
        E::BoardingCleared => ("boarding_cleared", 0, "", 0, 0),
        E::OfficerDown => ("officer_down", 0, "", 0, 0),
        _ => return None,
    })
}

/// Whether any bubble ship's layout differs between two snapshots (by identity).
fn layout_changed(old: Option<&Snapshot>, new: &Snapshot) -> bool {
    let old = old.map_or(&[][..], |s| &s.ships[..]);
    old.len() != new.ships.len()
        || old
            .iter()
            .zip(&new.ships)
            .any(|(a, b)| !Arc::ptr_eq(&a.layout, &b.layout))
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
