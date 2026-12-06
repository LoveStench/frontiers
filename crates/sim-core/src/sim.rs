//! The simulation root: clock, world, truth log and the ship bubble.
//! Stepped only by the host.
//!
//! One clock (DESIGN.md §16): with no bubble the sim jumps a whole hour per
//! step; with a bubble open it steps one tick (1/20 s) at a time, and the
//! economy's hourly (traders) and daily (worlds) steps run when the clock
//! crosses their boundaries.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::factions::FactionTuning;

use crate::boarding::OfficerInput;
use crate::bubble::Bubble;
use crate::combat::CombatCommand;
use crate::config::{ConfigError, GenConfig};
use crate::contracts::Contracts;
use crate::economy::Economy;
use crate::economy::orders::{Order, OrderError};
use crate::event::{EventKind, EventLog};
use crate::factions::{self, Faction};
use crate::famine::FamineWatch;
use crate::fates;
use crate::fleets::Military;
use crate::galaxy::Galaxy;
use crate::hash::StateHasher;
use crate::hegemony::{self, HegemonyWatch};
use crate::history::History;
use crate::lever::{self, Lever, LeverError};
use crate::pirates::{self, Pirates};
use crate::reputation::Reputation;
use crate::ship::{Ship, ShipCommand, ShipCommandError};
use crate::time::{DAYS_PER_YEAR, HOURS_PER_DAY, TICKS_PER_HOUR, Tick};
use crate::war::{self, Wars};

/// Days in a game year, for day counts kept in `u32`.
const DAYS_PER_YEAR_U32: u32 = DAYS_PER_YEAR as u32;

/// The whole simulated state of a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sim {
    config: GenConfig,
    clock: Tick,
    /// Shared so snapshots can hand it to the UI without copying.
    galaxy: Arc<Galaxy>,
    economy: Economy,
    factions: Vec<Faction>,
    /// Each world's controller (faction index, `factions::INDEPENDENT`).
    control: Vec<u8>,
    /// The faction whose home region each world is in (or `INDEPENDENT`).
    cores: Vec<u8>,
    faction_tuning: FactionTuning,
    /// Every faction's fleets and the ships being built.
    military: Military,
    wars: Wars,
    /// Pirate cells and their havens.
    pirates: Pirates,
    /// True hegemony scores and the hegemon (§8.1).
    hegemony: HegemonyWatch,
    log: EventLog,
    history: History,
    famines: FamineWatch,
    /// Days events keep full detail before compaction (from content).
    full_detail_days: u32,
    /// The ship running in full fidelity, if any (the player's bubble).
    bubble: Option<Bubble>,
}

impl Sim {
    /// Generates a new run from a config and the content's galaxy data.
    pub fn new(config: GenConfig, content: &Content) -> Result<Self, ConfigError> {
        config.validate()?;
        let galaxy = Galaxy::generate(&config, content);
        let mut economy = Economy::new(&galaxy, content, config.seed);
        let mut factions = factions::place(&galaxy, content, config.seed);
        let control = start_factions(&galaxy, &mut economy, &mut factions, content);
        start_standing(content, (&factions, &control), config.seed, &mut economy);
        let cores = factions::cores(&galaxy, &factions);
        let pirates = Pirates::new(content, config.seed, economy.bases());
        let hegemony =
            HegemonyWatch::at_start((&galaxy, &economy), &control, factions.len(), content);
        let mut log = EventLog::default();
        log.push(
            Tick::ZERO,
            EventKind::GalaxyGenerated {
                systems: config.systems,
                attempts: galaxy.attempts,
            },
        );
        Ok(Self {
            config,
            clock: Tick::ZERO,
            galaxy: Arc::new(galaxy),
            economy,
            factions,
            cores,
            control,
            faction_tuning: content.faction_tuning,
            military: Military::new(content, config.seed),
            wars: Wars::default(),
            pirates,
            hegemony,
            log,
            history: History::default(),
            famines: FamineWatch::new(
                content.history.famine_after_days,
                content.history.famine_repeat_years * DAYS_PER_YEAR_U32,
            ),
            full_detail_days: content.history.full_detail_days,
            bubble: None,
        })
    }

    /// The config this run was generated from.
    #[must_use]
    pub fn config(&self) -> &GenConfig {
        &self.config
    }

    /// Current game time.
    #[must_use]
    pub fn clock(&self) -> Tick {
        self.clock
    }

    /// The truth log.
    #[must_use]
    pub fn log(&self) -> &EventLog {
        &self.log
    }

    /// The galaxy (read-only).
    #[must_use]
    pub fn galaxy(&self) -> &Galaxy {
        &self.galaxy
    }

    /// The economy (read-only).
    #[must_use]
    pub fn economy(&self) -> &Economy {
        &self.economy
    }

    /// The galaxy, shared (cheap to clone).
    #[must_use]
    pub fn galaxy_shared(&self) -> Arc<Galaxy> {
        Arc::clone(&self.galaxy)
    }

    /// The bubble, if one is open.
    #[must_use]
    pub fn bubble(&self) -> Option<&Bubble> {
        self.bubble.as_ref()
    }

    /// Ship `index` in the bubble, if any.
    #[must_use]
    pub fn ship(&self, index: usize) -> Option<&Ship> {
        self.bubble.as_ref().and_then(|b| b.ships.get(index))
    }

    /// Opens a bubble around one ship, replacing any open one.
    pub fn open_bubble(&mut self, ship: Ship) {
        self.open(Bubble::new(vec![ship], None));
    }

    /// Opens a bubble, replacing any open one.
    pub fn open(&mut self, bubble: Bubble) {
        self.bubble = Some(bubble);
        self.log.push(self.clock, EventKind::BubbleOpened);
    }

    /// Closes the bubble, if one is open.
    pub fn close_bubble(&mut self) {
        if self.bubble.take().is_some() {
            self.log.push(self.clock, EventKind::BubbleClosed);
        }
    }

    fn bubble_mut(&mut self) -> Result<&mut Bubble, ShipCommandError> {
        self.bubble
            .as_mut()
            .ok_or(ShipCommandError::BadValue("No ship is open."))
    }

    fn log_all(&mut self, events: Vec<EventKind>) {
        for e in &events {
            // A new leader may lift the old one's blacklists (§5c).
            if let EventKind::LeaderSucceeded { faction, .. } = e {
                self.economy.reputation.lift(*faction);
            }
        }
        let scene = factions::Scene {
            wars: &self.wars,
            tuning: &self.faction_tuning,
        };
        factions::react(&mut self.factions, &mut self.economy, &events, &scene);
        for kind in events {
            self.log.push(self.clock, kind);
        }
    }

    /// Applies a command to bubble ship `index`.
    pub fn apply_ship(
        &mut self,
        index: usize,
        command: &ShipCommand,
    ) -> Result<(), ShipCommandError> {
        let ship = self
            .bubble_mut()?
            .ships
            .get_mut(index)
            .ok_or(ShipCommandError::NoSuch {
                what: "ship",
                index,
            })?;
        let mut events = Vec::new();
        let result = ship.apply(command, &mut events);
        self.log_all(events);
        result
    }

    /// Makes the hour's trader plans on several threads (or not). Results
    /// are identical either way; see `economy::planning`.
    pub fn set_parallel_planning(&mut self, on: bool) {
        self.economy.parallel = on;
    }

    /// Carries out a trade order for the player's trader, at the current
    /// game hour (outside a bubble the clock rests on an hour boundary).
    pub fn apply_trade(&mut self, order: Order) -> Result<(), OrderError> {
        let player = self.economy.player.ok_or(OrderError::NotCommanded)?;
        let hour = self.clock.0 / TICKS_PER_HOUR;
        let result = self.economy.order(player, order, hour);
        self.drain_economy_events();
        result
    }

    fn drain_economy_events(&mut self) {
        let events = std::mem::take(&mut self.economy.events);
        self.log_all(events);
        self.return_refunds();
    }

    /// Changes a side's combat orders.
    pub fn apply_combat(&mut self, side: usize, command: CombatCommand) -> Result<(), String> {
        let bubble = self.bubble.as_mut().ok_or("No ship is open.")?;
        bubble
            .combat
            .as_mut()
            .ok_or("There is no fight in progress.")?
            .command(side, command)
    }

    /// Switches the bubble between full fidelity and abstract stepping.
    pub fn set_abstract(&mut self, abstract_mode: bool) -> Result<(), ShipCommandError> {
        let mut events = Vec::new();
        self.bubble_mut()?.set_abstract(abstract_mode, &mut events);
        self.log_all(events);
        Ok(())
    }

    /// Hands the boarding officer the player's latest input.
    pub fn set_boarding_input(&mut self, input: OfficerInput) -> Result<(), ShipCommandError> {
        if self.bubble_mut()?.set_boarding_input(input) {
            Ok(())
        } else {
            Err(ShipCommandError::BadValue("No boarding is in progress."))
        }
    }

    /// Advances one tick (1/20 s). While a boarding is open galaxy time is
    /// stopped: only the bubble's ship time moves.
    pub fn step_tick(&mut self) {
        if let Some(bubble) = self.bubble.as_mut().filter(|b| b.stops_galaxy()) {
            let mut events = Vec::new();
            bubble.tick(&mut events);
            self.log_all(events);
            return;
        }
        self.clock = Tick(self.clock.0.saturating_add(1));
        if let Some(bubble) = &mut self.bubble {
            let mut events = Vec::new();
            bubble.tick(&mut events);
            self.log_all(events);
        }
        if self.clock.is_hour_boundary() {
            self.strategic_step();
        }
    }

    /// Advances `ticks` ticks.
    pub fn step_ticks(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step_tick();
        }
    }

    /// Advances one strategic hour: a single jump with no bubble, otherwise
    /// every tick of the hour.
    pub fn step_hour(&mut self) {
        if self.bubble.is_some() {
            self.step_ticks(TICKS_PER_HOUR - self.clock.0 % TICKS_PER_HOUR);
        } else {
            self.clock = Tick((self.clock.0 / TICKS_PER_HOUR + 1).saturating_mul(TICKS_PER_HOUR));
            self.strategic_step();
        }
    }

    /// The hourly step (traders, then news to hubs), and the daily step
    /// (worlds, factions watching their hubs, compaction) at midnight.
    fn strategic_step(&mut self) {
        let hour = self.clock.0 / TICKS_PER_HOUR;
        let patrolled = self.patrolled();
        let mut events = Vec::new();
        let catch = (hour, patrolled.as_slice());
        self.pirates
            .intercept(&mut self.economy, catch, &mut events);
        self.log_all(events);
        self.economy.step_hour(hour);
        self.military.move_hour(&self.economy, hour);
        self.battles();
        self.raids(&patrolled);
        self.restart_crews(hour);
        self.deliver_news();
        self.drain_economy_events();
        if self.clock.is_day_boundary() {
            self.economy.step_day();
            self.drain_economy_events();
            let hungry = self.economy.hungry_worlds();
            let famines = self.famines.daily(&hungry, self.economy.day);
            self.log_all(famines);
            self.watch_hubs();
            self.faction_day();
            self.fate_day();
            self.reputation_day();
            self.contracts_day();
            self.supply_day(hour);
            self.hegemony_day();
            self.military_day();
            self.pirate_day();
            self.compact_history();
        }
    }

    /// Ships that docked this hour hand their sightings and the pirates
    /// they met to any hub there, and hear of the pirates reported there.
    fn deliver_news(&mut self) {
        let today = self.economy.day;
        let arrivals = std::mem::take(&mut self.economy.arrivals);
        for &(i, system) in &arrivals {
            let t = &self.economy.traders[i];
            let raids = t.raid_reports(self.economy.raid_memory_days);
            factions::deliver(&mut self.factions, system, (&t.memory, &raids), today);
            self.hear_deeds(i, system);
            self.hear_raids(i, system);
            self.hear_of_wrecks(i, system);
        }
    }

    /// Trader `i`, docked at `system`, brings any faction hub there news of
    /// the deeds done at every world it carries a sighting of (§5c).
    fn hear_deeds(&mut self, i: usize, system: u16) {
        let e = &mut self.economy;
        for (f, faction) in self.factions.iter().enumerate() {
            if faction.hub != system {
                continue;
            }
            for s in &e.traders[i].memory {
                e.reputation.hear(f, s.world, s.day);
            }
        }
    }

    fn watch_hubs(&mut self) {
        let today = self.economy.day;
        for (k, f) in self.factions.iter_mut().enumerate() {
            let hub = f.hub;
            factions::watch(f, hub, &self.economy.local(hub), today);
            let worlds = self.economy.worlds_of(hub).to_vec();
            for w in worlds {
                self.economy.reputation.hear(k, w, today);
            }
        }
    }

    /// Worlds' holders as they stand today, and the day's drift (§5c).
    fn reputation_day(&mut self) {
        let today = self.economy.day;
        let r = &mut self.economy.reputation;
        r.set_owners(&self.control);
        r.daily(today);
    }

    /// Levies, decisions, pacts, wars, leaders and worlds changing hands.
    fn faction_day(&mut self) {
        let mut events = Vec::new();
        let strengths = self.strengths();
        let chokepoints = self.galaxy.chokepoints();
        let ground = factions::Ground {
            cores: &self.cores,
            strengths: &strengths,
            tuning: &self.faction_tuning,
            supply_reach: self.military.tuning.supply_reach_hours,
            hegemony: &self.hegemony.scores,
            hegemon: self.hegemony.hegemon,
            chokepoints: &chokepoints,
        };
        factions::daily(
            &mut self.factions,
            &mut self.economy,
            (&mut self.control, &mut self.wars),
            &ground,
            &mut events,
        );
        self.log_all(events);
    }

    /// Beaten factions meet their fates, and some come back.
    fn fate_day(&mut self) {
        let mut events = Vec::new();
        let mut realm = fates::Realm {
            factions: &mut self.factions,
            economy: &mut self.economy,
            control: &self.control,
            military: &mut self.military,
            wars: &mut self.wars,
            pirates: &mut self.pirates,
            tuning: &self.faction_tuning,
        };
        fates::daily(&mut realm, &mut events);
        self.log_all(events);
    }

    /// Suppliers' hired freighters (after the factions have acted).
    fn supply_day(&mut self, hour: u64) {
        let mut events = Vec::new();
        let front = factions::supply::Front {
            wars: &self.wars,
            military: &self.military,
            hour,
        };
        let economy = &mut self.economy;
        factions::supply::daily(&mut self.factions, economy, &front, &mut events);
        self.log_all(events);
    }

    /// Today's true hegemony scores; the hegemon beginning or ending.
    fn hegemony_day(&mut self) {
        let strengths = self.strengths();
        let all = hegemony::measures(
            (&self.galaxy, &self.economy),
            &self.control,
            &strengths,
            &self.faction_tuning,
        );
        let today = self.economy.day;
        let events = self.hegemony.daily(&all, today, &self.faction_tuning);
        self.log_all(events);
    }

    /// Applies a dev-only test lever (DESIGN.md §1 pillar 7) to a run that
    /// has not started: changes where it starts, never a rule.
    pub fn apply_lever(&mut self, lever: Lever, content: &Content) -> Result<(), LeverError> {
        if self.clock != Tick::ZERO {
            return Err(LeverError::NotAtStart);
        }
        match lever {
            Lever::Hegemon { faction } => {
                if usize::from(faction) >= self.factions.len() {
                    return Err(LeverError::UnknownFaction(faction));
                }
                let world = (self.galaxy.as_ref(), &mut self.economy);
                lever::make_hegemon(world, &mut self.factions, faction, &self.faction_tuning);
                let hub = self.factions[usize::from(faction)].hub;
                let fleets = self.military.tuning.fleets_max;
                self.military.grant_fleets(faction, hub, fleets);
            }
            Lever::Fall { faction } => {
                if usize::from(faction) >= self.factions.len() {
                    return Err(LeverError::UnknownFaction(faction));
                }
                lever::dispossess(&mut self.economy, faction);
            }
        }
        self.restart_control(content);
        Ok(())
    }

    /// Control, peaks and hegemony scores from the influence as it stands
    /// (after a lever).
    fn restart_control(&mut self, content: &Content) {
        let t = &self.faction_tuning;
        self.control = self
            .economy
            .worlds
            .iter()
            .map(|w| factions::controller(&w.influence, t))
            .collect();
        for (f, faction) in self.factions.iter_mut().enumerate() {
            let held = self
                .control
                .iter()
                .filter(|&&c| usize::from(c) == f)
                .count();
            faction.peak_worlds = u32::try_from(held).unwrap_or(0);
        }
        let n = self.factions.len();
        let world = (self.galaxy.as_ref(), &self.economy);
        self.hegemony = HegemonyWatch::at_start(world, &self.control, n, content);
    }

    /// True hegemony scores and the hegemon.
    #[must_use]
    pub fn hegemony(&self) -> &HegemonyWatch {
        &self.hegemony
    }

    /// Faction `f`'s levy and upkeep for a day.
    #[must_use]
    pub fn accounts(&self, f: usize) -> (u64, u64) {
        let Some(faction) = self.factions.get(f) else {
            return (0, 0);
        };
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        crate::factions::accounts(
            &self.economy,
            &self.control,
            (me, faction.hub),
            &self.faction_tuning,
        )
    }

    /// Each faction's own fleet strength.
    fn strengths(&self) -> Vec<u32> {
        (0..self.factions.len())
            .map(|f| {
                self.military
                    .strength_of(u8::try_from(f).unwrap_or(u8::MAX))
            })
            .collect()
    }

    /// The hour's pirate stops on lanes ships set out along (the list is
    /// cleared); `patrolled`: systems with a faction fleet in them.
    fn raids(&mut self, patrolled: &[bool]) {
        let mut events = Vec::new();
        let hour = self.clock.0 / TICKS_PER_HOUR;
        let catch = (hour, patrolled);
        self.pirates
            .raid_hour(&mut self.economy, catch, &mut events);
        self.log_all(events);
    }

    /// The pirates' day: fleets hunt them, then clans form, pay, grow or
    /// starve, move on and fight.
    fn pirate_day(&mut self) {
        let mut events = Vec::new();
        self.pirates.hunted(
            (&mut self.factions, &mut self.military),
            (&self.economy, &self.control),
            &mut events,
        );
        let homes = self.home_regions();
        let ground = pirates::Ground {
            economy: &self.economy,
            control: &self.control,
            homes: &homes,
            factions: u8::try_from(self.factions.len()).unwrap_or(u8::MAX),
        };
        self.pirates.day(&ground, &mut self.military, &mut events);
        self.log_all(events);
    }

    /// The faction whose home region each system is in.
    fn home_regions(&self) -> Vec<Option<u8>> {
        self.galaxy
            .systems
            .iter()
            .map(|s| {
                let home = |f: &factions::Faction| s.region == Some(f.region);
                let f = self.factions.iter().position(home)?;
                u8::try_from(f).ok()
            })
            .collect()
    }

    /// The toll demand waiting for an answer, if any.
    #[must_use]
    pub fn toll_demand(&self) -> Option<&pirates::Demand> {
        self.pirates.demand.as_ref()
    }

    /// Has a clan stop the player's loaded ship and ask for a toll.
    #[cfg(test)]
    pub(crate) fn stop_player_for_tests(&mut self) {
        let Some(i) = self.economy.player else {
            return;
        };
        self.economy.traders[i].load(0, 100, 1_000, 0);
        let mut events = Vec::new();
        self.pirates
            .ask_for_tests(i, &mut self.economy, &mut events);
        self.log_all(events);
    }

    /// Answers the waiting toll demand; false if there is none.
    pub fn answer_toll(&mut self, pay: bool) -> bool {
        let mut events = Vec::new();
        let hour = self.clock.0 / TICKS_PER_HOUR;
        let answered = self
            .pirates
            .answer(pay, (&mut self.economy, hour), &mut events);
        self.log_all(events);
        answered
    }

    /// Pirate cells and their havens.
    #[must_use]
    pub fn pirates(&self) -> &Pirates {
        &self.pirates
    }

    /// The hour's battles between fleets of factions at war.
    fn battles(&mut self) {
        let mut events = Vec::new();
        let withdraw = war::battle::battles(
            &mut self.military,
            &mut self.wars,
            &self.faction_tuning.war,
            self.config.seed,
            &mut events,
        );
        for (owner, system) in withdraw {
            let hub = self
                .factions
                .get(usize::from(owner))
                .map_or(system, |f| f.hub);
            for f in &mut self.military.fleets {
                if f.owner == owner && f.system() == Some(system) {
                    f.station = hub;
                }
            }
        }
        self.log_all(events);
    }

    /// Shipbuilding, war weariness, occupation, supply (blockades), what
    /// fleets anyone can see, and the factions' navy orders and stations.
    fn military_day(&mut self) {
        let mut events = Vec::new();
        self.military
            .build_day(&mut self.economy, &mut self.factions, &mut events);
        self.wars.daily();
        self.occupy();
        let positions = war::occupation::positions(&self.military);
        let wars = &self.wars;
        let blocked = |owner: u8, system: u16| {
            positions
                .iter()
                .any(|&(o, s)| s == system && wars.at_war(owner, o))
        };
        let at_war = |owner: u8| !wars.enemies_of(owner).is_empty();
        self.military.supply_day(
            &mut self.economy,
            (&mut self.factions, &self.control),
            (&blocked, &at_war),
            &mut events,
        );
        war::occupation::update_forces(&self.military, &mut self.economy, self.factions.len());
        let strengths = self.strengths();
        let chokepoints = self.galaxy.chokepoints();
        let w = factions::World {
            economy: &self.economy,
            control: &self.control,
            cores: &self.cores,
            tuning: &self.faction_tuning,
            today: self.economy.day,
            wars: &self.wars,
            strengths: &strengths,
            supply_reach: self.military.tuning.supply_reach_hours,
            chokepoints: &chokepoints,
        };
        factions::navy::navy_day(&self.factions, &mut self.military, &w);
        self.log_all(events);
    }

    /// Fleets holding enemy systems take influence there.
    fn occupy(&mut self) {
        let t = &self.faction_tuning;
        let munitions = self.military.munitions_good();
        war::occupation::occupy(
            &mut self.military,
            &self.wars,
            &mut self.economy,
            (&self.control, &self.cores),
            (&t.war, munitions, t.influence.max, t.war.occupy_core_pct),
        );
    }

    /// Each faction's shipyard world (where it builds its ships), if any.
    #[must_use]
    pub fn shipyards(&self) -> Vec<Option<u16>> {
        self.factions
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let me = u8::try_from(i).unwrap_or(u8::MAX);
                factions::navy::shipyard_of(f, me, &self.economy, &self.control)
            })
            .collect()
    }

    /// The wars under way and truces.
    #[must_use]
    pub fn wars(&self) -> &Wars {
        &self.wars
    }

    /// Every faction's fleets and the ships being built.
    #[must_use]
    pub fn military(&self) -> &Military {
        &self.military
    }

    /// Each world's controller (faction index, `factions::INDEPENDENT`).
    #[must_use]
    pub fn control(&self) -> &[u8] {
        &self.control
    }

    /// How factions act (from content).
    #[must_use]
    pub fn faction_tuning(&self) -> &FactionTuning {
        &self.faction_tuning
    }

    /// Every 30 days, folds events older than the full-detail window into
    /// the history (headlines into the chronicle).
    fn compact_history(&mut self) {
        let day = self.clock.0 / (TICKS_PER_HOUR * HOURS_PER_DAY);
        let keep = u64::from(self.full_detail_days) * HOURS_PER_DAY * TICKS_PER_HOUR;
        if !day.is_multiple_of(30) || self.clock.0 < keep {
            return;
        }
        let old = self.log.drain_before(Tick(self.clock.0 - keep));
        self.history.absorb(old, is_headline);
    }

    /// Advances `hours` strategic hours.
    pub fn step_hours(&mut self, hours: u64) {
        for _ in 0..hours {
            self.step_hour();
        }
    }

    /// The factions (belief holders and their hubs).
    #[must_use]
    pub fn factions(&self) -> &[Faction] {
        &self.factions
    }

    /// The chronicle and per-decade counts of compacted events.
    #[must_use]
    pub fn history(&self) -> &History {
        &self.history
    }

    /// Portable hash of the full state (the golden-hash tests compare this).
    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.write_u64(self.config.seed);
        h.write_u64(u64::from(self.config.systems));
        h.write_u64(u64::from(self.config.regions));
        h.write_u64(self.clock.0);
        self.galaxy.hash_into(&mut h);
        self.economy.hash_into(&mut h);
        for f in &self.factions {
            f.hash_into(&mut h);
        }
        self.military.hash_into(&mut h);
        self.wars.hash_into(&mut h);
        self.pirates.hash_into(&mut h);
        self.hegemony.hash_into(&mut h);
        self.log.hash_into(&mut h);
        // Written only when open, so runs without a bubble keep their hash.
        if let Some(bubble) = &self.bubble {
            h.write_u64(0x5B1B);
            bubble.hash_into(&mut h);
        }
        h.finish()
    }
}

/// Factions claim their home regions and look at their own markets; returns
/// each world's controller.
fn start_factions(
    galaxy: &Galaxy,
    economy: &mut Economy,
    factions: &mut [Faction],
    content: &Content,
) -> Vec<u8> {
    let t = &content.faction_tuning;
    factions::claim_homes(galaxy, economy, factions, t);
    let control: Vec<u8> = economy
        .worlds
        .iter()
        .map(|w| factions::controller(&w.influence, t))
        .collect();
    for (f, faction) in factions.iter_mut().enumerate() {
        let held = control.iter().filter(|&&c| usize::from(c) == f).count();
        faction.peak_worlds = u32::try_from(held).unwrap_or(0);
        for (s, sys) in galaxy.systems.iter().enumerate() {
            let Ok(system) = u16::try_from(s) else {
                continue;
            };
            if sys.region == Some(faction.region) {
                factions::watch(faction, system, &economy.local(system), 0);
            }
        }
    }
    control
}

/// Whether an event belongs in the chronicle: the galaxy's creation,
/// worlds changing hands, pacts signed, lapsed or broken, leaders
/// succeeding, and famines starting and ending (not one recurring at a
/// world that had a famine within `famine_repeat_years`).
#[must_use]
pub fn is_headline(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::GalaxyGenerated { .. }
            | EventKind::WorldChangedHands { .. }
            | EventKind::PactSigned { .. }
            | EventKind::PactLapsed { .. }
            | EventKind::PactBroken { .. }
            | EventKind::LeaderSucceeded { .. }
            | EventKind::WarDeclared { .. }
            | EventKind::PeaceMade { .. }
            | EventKind::BattleFought { .. }
            | EventKind::PirateCellFormed { .. }
            | EventKind::PirateCellGone { .. }
            | EventKind::ClanAbsorbed { .. }
            | EventKind::ClanScattered { .. }
            | EventKind::FactionAbsorbed { .. }
            | EventKind::FactionCollapsed { .. }
            | EventKind::FactionReturned { .. }
            | EventKind::HegemonyBegan { .. }
            | EventKind::HegemonyEnded { .. }
            | EventKind::FavoursBegan { .. }
            | EventKind::FavoursFailed { .. }
            | EventKind::CoalitionJoined { .. }
            | EventKind::CoalitionLeft { .. }
            | EventKind::FamineBegan {
                recurring: false,
                ..
            }
            | EventKind::FamineEnded {
                recurring: false,
                ..
            }
    )
}

mod contracts;
mod crews;

#[cfg(test)]
mod tests;

/// Reputation and contract boards for the placed factions (in their index
/// order), each world known by its holder at the start.
fn start_standing(
    content: &Content,
    (factions, control): (&[factions::Faction], &[u8]),
    seed: u64,
    economy: &mut Economy,
) {
    let ids: Vec<String> = factions.iter().map(|f| f.id.clone()).collect();
    let mut r = Reputation::new(content, &ids, control.len(), seed);
    r.set_owners(control);
    economy.reputation = r;
    economy.contracts = Contracts::new(content, &ids, seed);
}
