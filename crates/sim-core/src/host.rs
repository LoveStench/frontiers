//! Runs a `Sim` for a front end: commands in, snapshots and events out
//! (DESIGN.md §16, sim/UI boundary).
//!
//! Pure and single-threaded: the caller owns the thread and passes in elapsed
//! real time, so no system time enters `sim-core`. Speed only changes how many
//! steps run per real second, never the step size. With no bubble x1 is one
//! game hour per real minute; with a bubble open x1 is real time (1:1,
//! DESIGN.md §5e).

use std::cell::RefCell;
use std::sync::Arc;

use sim_data::Content;

use crate::boarding::{Boarding, OfficerInput};
use crate::bubble::Bubble;
use crate::build_id::BuildId;
use crate::combat::{self, Combat, CombatCommand};
use crate::config::GenConfig;
use crate::economy::orders::{Order, OrderError};
use crate::economy::view::EconomyView;
use crate::event::{Event, EventId};
use crate::factions_view::FactionsView;
use crate::galaxy::{Galaxy, RuleCheck};
use crate::save::{self, SaveError};
use crate::seed::{self, SeedError};
use crate::ship::view::ShipView;
use crate::ship::{Ship, ShipCommand, ShipCommandError};
use crate::sim::Sim;
use crate::time::{TICKS_PER_SECOND, Tick};

/// Real microseconds per game hour at x1 with no bubble (1 hour per minute).
pub const MICROS_PER_HOUR_AT_X1: u64 = 60_000_000;
/// Real microseconds per tick at x1 with a bubble open (real time).
pub const MICROS_PER_TICK_AT_X1: u64 = 1_000_000 / TICKS_PER_SECOND;
/// Ticks per fast-forward batch with a bubble open (one game minute).
const BUBBLE_BATCH_TICKS: u64 = TICKS_PER_SECOND * 60;
/// Hours per fast-forward batch with no bubble.
const GALAXY_BATCH_HOURS: u64 = 24;

/// Time compression setting (DESIGN.md §5e).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    X1,
    X3,
    X10,
    /// As fast as the host's per-frame budget allows.
    FastForward,
}

impl Speed {
    /// Speed multiple, or `None` for fast-forward.
    #[must_use]
    pub fn multiplier(self) -> Option<u64> {
        match self {
            Speed::X1 => Some(1),
            Speed::X3 => Some(3),
            Speed::X10 => Some(10),
            Speed::FastForward => None,
        }
    }
}

/// A request from the front end.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    SetPaused(bool),
    SetSpeed(Speed),
    /// Start a new run from a seed string.
    NewGame(String),
    /// Replace the run with one loaded from save bytes.
    Load(Vec<u8>),
    /// Open a bubble for a scenario from content (a duel if it names an opponent).
    OpenScenario(String),
    CloseBubble,
    /// A command to bubble ship `ship`.
    Ship {
        ship: usize,
        command: ShipCommand,
    },
    /// An order change for combat side `side`.
    Combat {
        side: usize,
        command: CombatCommand,
    },
    /// Switch the bubble to abstract (true) or full-fidelity (false) stepping.
    SetAbstract(bool),
    /// The boarding officer's input for this frame.
    Boarding(OfficerInput),
    /// A trade order for the player's trader.
    Trade(Order),
    /// The player's answer to a pirate clan's toll demand.
    Toll {
        pay: bool,
    },
}

/// Why a command failed. The message is shown to the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    Seed(SeedError),
    Save(SaveError),
    Ship(ShipCommandError),
    Scenario(String),
    Combat(String),
    Trade(OrderError),
    /// A toll demand must be answered before time runs on.
    DemandWaiting,
    /// There is no toll demand to answer.
    NoDemand,
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Seed(e) => e.fmt(f),
            HostError::Save(e) => e.fmt(f),
            HostError::Ship(e) => e.fmt(f),
            HostError::Scenario(message) | HostError::Combat(message) => f.write_str(message),
            HostError::Trade(e) => e.fmt(f),
            HostError::DemandWaiting => f.write_str("Answer the pirates first."),
            HostError::NoDemand => f.write_str("Nobody is asking for a toll."),
        }
    }
}

impl std::error::Error for HostError {}

/// Immutable view of the run for the front end.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub tick: Tick,
    pub day: u64,
    pub hour_of_day: u64,
    pub state_hash: u64,
    pub event_count: u64,
    pub paused: bool,
    pub speed: Speed,
    pub seed: String,
    /// The galaxy (shared; the same `Arc` until a new game or load).
    pub galaxy: Arc<Galaxy>,
    /// The galaxy's §14b rule checks (for the dev god view).
    pub galaxy_checks: Arc<Vec<RuleCheck>>,
    /// Markets and traders (shared; rebuilt at most once per game hour).
    pub economy: Arc<EconomyView>,
    /// Factions' beliefs and the latest headlines (dev view; hourly).
    pub factions: Arc<FactionsView>,
    /// The toll demand waiting for the player's answer, with the clan's
    /// name and temperament.
    pub toll: Option<TollView>,
    /// Every bubble ship, in bubble order (empty with no bubble).
    pub ships: Vec<ShipView>,
    pub combat: Option<CombatView>,
    pub abstract_mode: bool,
    /// The boarding in progress, if any.
    pub boarding: Option<Boarding>,
    /// Ship time in the bubble, ticks (runs while galaxy time is stopped).
    pub ship_ticks: u64,
}

/// A toll demand as the front end sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TollView {
    pub clan: String,
    pub temper: String,
    pub system: u16,
    pub toll: u64,
    pub value: u64,
    pub refusals: u32,
    /// Refusals at which the clan attacks on sight.
    pub refusals_max: u32,
    /// On refusing, the chance (%) of losing cargo and the share of each lot
    /// lost then, as the player's crew would answer the attack (the player
    /// does not choose how yet: run, dump and run, or surrender).
    pub raid_pct: u32,
    pub take_pct: u32,
    /// The trader cannot afford it: it would be taken in cargo.
    pub in_cargo: bool,
}

impl TollView {
    fn of(sim: &Sim) -> Option<Self> {
        let d = sim.toll_demand()?;
        let p = sim.pirates();
        let c = p.cells.iter().position(|c| c.id == d.cell);
        let credits = usize::try_from(d.trader)
            .ok()
            .and_then(|i| sim.economy().traders.get(i))
            .map_or(0, |t| t.credits);
        Some(Self {
            clan: p.clan_name(d.cell).to_owned(),
            temper: c
                .and_then(|c| p.temper(c))
                .map_or_else(String::new, |t| t.id.clone()),
            system: d.system,
            toll: d.toll,
            value: d.value,
            refusals: d.refusals,
            refusals_max: p.tuning.grudge_refusals,
            raid_pct: d.refuse_pct,
            take_pct: d.refuse_take_pct,
            in_cargo: credits < d.toll,
        })
    }
}

/// The fight as the front end sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatView {
    pub combat: Combat,
    pub hull: [f64; 2],
    pub shield_max: [f64; 2],
    pub crew_alive: [usize; 2],
}

impl CombatView {
    fn of(combat: &Combat, ships: &[Ship]) -> Self {
        let pick =
            |f: &dyn Fn(&Ship) -> f64| [ships.first().map_or(0.0, f), ships.get(1).map_or(0.0, f)];
        Self {
            combat: combat.clone(),
            hull: pick(&|s| s.hull_fraction()),
            shield_max: pick(&combat::max_shield),
            crew_alive: [
                ships.first().map_or(0, Ship::crew_alive),
                ships.get(1).map_or(0, Ship::crew_alive),
            ],
        }
    }
}

/// Owns the sim and its run controls.
#[derive(Debug)]
pub struct Host {
    sim: Sim,
    build: BuildId,
    content: Arc<Content>,
    paused: bool,
    speed: Speed,
    /// Real microseconds not yet spent on a whole step.
    carry_micros: u64,
    /// First event the front end has not been sent.
    next_event: EventId,
    /// The current galaxy's rule checks, worked out once per galaxy.
    galaxy_checks: Arc<Vec<RuleCheck>>,
    /// The economy view and the game hour it was built at.
    economy_view: RefCell<Option<(u64, Arc<EconomyView>)>>,
    /// The factions view and the game hour it was built at.
    factions_view: RefCell<Option<(u64, Arc<FactionsView>)>>,
}

impl Host {
    /// A paused host running a new sim from `config`.
    pub fn new(
        config: GenConfig,
        build: BuildId,
        content: Arc<Content>,
    ) -> Result<Self, HostError> {
        let sim =
            Sim::new(config, &content).map_err(|e| HostError::Seed(SeedError::BadConfig(e)))?;
        Ok(Self::with_sim(sim, build, content))
    }

    fn with_sim(mut sim: Sim, build: BuildId, content: Arc<Content>) -> Self {
        sim.set_parallel_planning(true);
        let checks = sim.galaxy().check(sim.config(), &content);
        Self {
            galaxy_checks: Arc::new(checks),
            economy_view: RefCell::new(None),
            factions_view: RefCell::new(None),
            sim,
            build,
            content,
            paused: true,
            speed: Speed::X1,
            carry_micros: 0,
            next_event: EventId(0),
        }
    }

    /// The running sim (read-only).
    #[must_use]
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// Whether the run is paused.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Whether a fast-forward frame should run batches until its budget is spent.
    #[must_use]
    pub fn is_fast_forward(&self) -> bool {
        !self.paused && self.speed == Speed::FastForward
    }

    /// Applies one command.
    pub fn apply(&mut self, command: Command) -> Result<(), HostError> {
        match command {
            Command::SetPaused(paused) => self.set_paused(paused)?,
            Command::SetSpeed(speed) => self.speed = speed,
            Command::NewGame(seed_string) => {
                let config = seed::decode(&seed_string, &self.build).map_err(HostError::Seed)?;
                let sim = Sim::new(config, &self.content)
                    .map_err(|e| HostError::Seed(SeedError::BadConfig(e)))?;
                self.replace_sim(sim);
            }
            Command::Load(bytes) => {
                let sim = save::decode(&bytes, &self.build).map_err(HostError::Save)?;
                self.replace_sim(sim);
            }
            Command::OpenScenario(id) => self.open_scenario(&id)?,
            Command::CloseBubble => self.sim.close_bubble(),
            Command::Ship { ship, command } => self
                .sim
                .apply_ship(ship, &command)
                .map_err(HostError::Ship)?,
            Command::Combat { side, command } => self
                .sim
                .apply_combat(side, command)
                .map_err(HostError::Combat)?,
            Command::SetAbstract(on) => self.sim.set_abstract(on).map_err(HostError::Ship)?,
            Command::Boarding(input) => self
                .sim
                .set_boarding_input(input)
                .map_err(HostError::Ship)?,
            Command::Trade(order) => {
                // Prices change within the hour, so the cached view is stale.
                self.economy_view.replace(None);
                self.sim.apply_trade(order).map_err(HostError::Trade)?;
            }
            Command::Toll { pay } => self.answer_toll(pay)?,
        }
        if self.paused {
            self.carry_micros = 0;
        }
        Ok(())
    }

    /// Time cannot run on past a toll demand waiting for an answer.
    fn set_paused(&mut self, paused: bool) -> Result<(), HostError> {
        if !paused && self.sim.toll_demand().is_some() {
            return Err(HostError::DemandWaiting);
        }
        self.paused = paused;
        Ok(())
    }

    fn answer_toll(&mut self, pay: bool) -> Result<(), HostError> {
        // The toll or raid changes credits and hold within the hour.
        self.economy_view.replace(None);
        if self.sim.answer_toll(pay) {
            Ok(())
        } else {
            Err(HostError::NoDemand)
        }
    }

    /// Steps up to `hours` hours, pausing as soon as a toll demand waits
    /// for an answer (flying on would be refusing). Returns hours run.
    fn step_hours(&mut self, hours: u64) -> u64 {
        for done in 0..hours {
            if self.sim.toll_demand().is_some() {
                self.paused = true;
                self.carry_micros = 0;
                return done;
            }
            self.sim.step_hour();
        }
        if self.sim.toll_demand().is_some() {
            self.paused = true;
            self.carry_micros = 0;
        }
        hours
    }

    fn open_scenario(&mut self, id: &str) -> Result<(), HostError> {
        let seed = self.sim.config().seed;
        let bubble = Bubble::from_scenario(&self.content, id, seed, self.sim.clock().0)
            .map_err(|e| HostError::Scenario(e.to_string()))?;
        self.sim.open(bubble);
        self.carry_micros = 0;
        Ok(())
    }

    fn replace_sim(&mut self, sim: Sim) {
        let build = self.build.clone();
        let content = Arc::clone(&self.content);
        *self = Self::with_sim(sim, build, content);
    }

    /// Save-file bytes for the current run.
    pub fn save(&self) -> Result<Vec<u8>, HostError> {
        save::encode(&self.sim, &self.build).map_err(HostError::Save)
    }

    /// Real microseconds per step at the current speed (hours with no
    /// bubble, ticks with one), or `None` when paused or fast-forwarding.
    fn micros_per_step(&self) -> Option<u64> {
        let multiplier = self.speed.multiplier().filter(|_| !self.paused)?;
        let base = if self.sim.bubble().is_some() {
            MICROS_PER_TICK_AT_X1
        } else {
            MICROS_PER_HOUR_AT_X1
        };
        Some(base / multiplier)
    }

    /// Runs the steps that `elapsed_micros` of real time buys at the current
    /// fixed speed. Returns steps run (hours, or ticks in a bubble).
    pub fn advance(&mut self, elapsed_micros: u64) -> u64 {
        let Some(per_step) = self.micros_per_step() else {
            return 0;
        };
        let total = self.carry_micros.saturating_add(elapsed_micros);
        let steps = total / per_step;
        self.carry_micros = total % per_step;
        if self.sim.bubble().is_some() {
            self.sim.step_ticks(steps);
            steps
        } else {
            self.step_hours(steps)
        }
    }

    /// Runs exactly `hours` hours (tools and tests).
    pub fn run_hours(&mut self, hours: u64) {
        self.sim.step_hours(hours);
    }

    /// One fast-forward batch: a game minute in a bubble, a game day outside.
    pub fn run_batch(&mut self) {
        if self.sim.bubble().is_some() {
            self.sim.step_ticks(BUBBLE_BATCH_TICKS);
        } else {
            self.step_hours(GALAXY_BATCH_HOURS);
        }
    }

    /// Fraction of the next step already elapsed at fixed speed, in `0..1000`.
    #[must_use]
    pub fn step_progress_permille(&self) -> u64 {
        self.micros_per_step()
            .map_or(0, |per| self.carry_micros * 1000 / per)
    }

    /// An immutable snapshot of the run.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let tick = self.sim.clock();
        Snapshot {
            tick,
            day: tick.day(),
            hour_of_day: tick.hour_of_day(),
            state_hash: self.sim.state_hash(),
            event_count: self.sim.log().len(),
            paused: self.paused,
            speed: self.speed,
            seed: seed::encode(self.sim.config(), &self.build),
            galaxy: self.sim.galaxy_shared(),
            galaxy_checks: Arc::clone(&self.galaxy_checks),
            economy: self.economy_view(),
            factions: self.factions_view(),
            toll: TollView::of(&self.sim),
            ships: self
                .sim
                .bubble()
                .map_or_else(Vec::new, |b| b.ships.iter().map(ShipView::of).collect()),
            combat: self
                .sim
                .bubble()
                .and_then(|b| Some(CombatView::of(b.combat.as_ref()?, &b.ships))),
            abstract_mode: self.sim.bubble().is_some_and(Bubble::is_abstract),
            boarding: self.sim.bubble().and_then(|b| b.boarding.clone()),
            ship_ticks: self.sim.bubble().map_or(0, Bubble::ship_ticks),
        }
    }

    /// The factions view for the current game hour, building it if needed.
    fn factions_view(&self) -> Arc<FactionsView> {
        let hour = self.sim.clock().0 / crate::time::TICKS_PER_HOUR;
        let mut cache = self.factions_view.borrow_mut();
        match cache.as_ref() {
            Some((h, view)) if *h == hour => Arc::clone(view),
            _ => {
                let view = Arc::new(FactionsView::of(&self.sim));
                *cache = Some((hour, Arc::clone(&view)));
                view
            }
        }
    }

    /// The economy view for the current game hour, building it if needed.
    fn economy_view(&self) -> Arc<EconomyView> {
        let hour = self.sim.clock().0 / crate::time::TICKS_PER_HOUR;
        let mut cache = self.economy_view.borrow_mut();
        match cache.as_ref() {
            Some((h, view)) if *h == hour => Arc::clone(view),
            _ => {
                let view = Arc::new(EconomyView::of(self.sim.economy(), hour));
                *cache = Some((hour, Arc::clone(&view)));
                view
            }
        }
    }

    /// Events logged since the last call, oldest first.
    pub fn take_new_events(&mut self) -> Vec<Event> {
        let events = self.sim.log().since(self.next_event).to_vec();
        self.next_event = EventId(self.sim.log().len());
        events
    }
}

#[cfg(test)]
mod tests;
