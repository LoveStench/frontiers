//! The bubble: ships simulated in detail, an optional fight between ships 0
//! and 1, and the fidelity mode (DESIGN.md §16 item 2: one state, two steppers).
//!
//! Full fidelity steps everything every tick (1/20 s). Abstract mode steps
//! the same state once per `[combat] abstract_step_s`. Switching modes
//! converts nothing; switching to full first settles the partial step.

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::scenario::Controller;

use crate::boarding::{Boarding, OfficerInput, STEPS_PER_TICK};
use crate::combat::{self, Combat};
use crate::event::EventKind;
use crate::hash::StateHasher;
use crate::ship::layout::BuildError;
use crate::ship::{DT, Ship};
use crate::time::TICKS_PER_SECOND;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bubble {
    pub ships: Vec<Ship>,
    pub combat: Option<Combat>,
    /// A boarding of one bubble ship. While it exists, galaxy time is
    /// stopped and only ship time (`ship_ticks`) runs.
    pub boarding: Option<Boarding>,
    abstract_mode: bool,
    /// Ticks since the last abstract step.
    carry_ticks: u64,
    /// Ticks of ship time since the bubble opened.
    ship_ticks: u64,
}

impl Bubble {
    /// A bubble around `ships` (tagged 0, 1, ... in order), with an optional fight.
    #[must_use]
    pub fn new(mut ships: Vec<Ship>, combat: Option<Combat>) -> Self {
        for (i, ship) in ships.iter_mut().enumerate() {
            ship.set_tag(u8::try_from(i).unwrap_or(u8::MAX));
        }
        Self {
            ships,
            combat,
            boarding: None,
            abstract_mode: false,
            carry_ticks: 0,
            ship_ticks: 0,
        }
    }

    /// Ticks of ship time since the bubble opened.
    #[must_use]
    pub fn ship_ticks(&self) -> u64 {
        self.ship_ticks
    }

    /// Whether galaxy time is stopped (a boarding is open).
    #[must_use]
    pub fn stops_galaxy(&self) -> bool {
        self.boarding.is_some()
    }

    /// The bubble a content scenario describes: its ship, and if it names an
    /// opponent, that ship too and a fight between them. `stream` keeps the
    /// random streams of different bubbles in one run apart.
    pub fn from_scenario(
        content: &Content,
        id: &str,
        seed: u64,
        stream: u64,
    ) -> Result<Self, BuildError> {
        let scenario = content
            .scenarios
            .get(id)
            .ok_or_else(|| BuildError(format!("unknown scenario `{id}`")))?;
        let mut ships = vec![Ship::from_scenario(
            content,
            id,
            seed,
            stream.wrapping_mul(2),
        )?];
        let combat = match &scenario.opponent {
            Some(opponent) => {
                ships.push(Ship::from_scenario(
                    content,
                    &opponent.scenario,
                    seed,
                    stream.wrapping_mul(2) + 1,
                )?);
                let range = opponent
                    .start_range_m
                    .unwrap_or(content.ship_tuning.combat.start_range_m);
                let controllers = [scenario.controller, opponent.controller];
                Some(Combat::new(&ships, controllers, range, seed, stream))
            }
            None => None,
        };
        let mut bubble = Self::new(ships, combat);
        if let Some(def) = &scenario.boarding {
            let boarding =
                Boarding::new(def, &content.boarding, &bubble.ships[0], 0, seed, stream)?;
            bubble.boarding = Some(boarding);
        }
        Ok(bubble)
    }

    /// Hands the officer's latest input to the boarding, if one is open.
    pub fn set_boarding_input(&mut self, input: OfficerInput) -> bool {
        self.boarding.as_mut().map(|b| b.set_input(input)).is_some()
    }

    /// Sets who gives side `side` its combat orders (tests and tools).
    pub fn set_controller(&mut self, side: usize, controller: Controller) {
        if let Some(s) = self.combat.as_mut().and_then(|c| c.sides.get_mut(side)) {
            s.controller = controller;
        }
    }

    #[must_use]
    pub fn is_abstract(&self) -> bool {
        self.abstract_mode
    }

    /// Ticks per abstract step, from the ship tuning (at least one).
    fn abstract_ticks(&self) -> u64 {
        let seconds = self
            .ships
            .first()
            .map_or(1.0, |s| s.layout().tuning.combat.abstract_step_s);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let ticks = libm::round(seconds * TICKS_PER_SECOND as f64) as u64;
        ticks.max(1)
    }

    /// Advances one tick: a full step, or one tick toward the next abstract step.
    pub fn tick(&mut self, events: &mut Vec<EventKind>) {
        self.ship_ticks += 1;
        if let Some(b) = &mut self.boarding {
            // Boarding is always full fidelity: the ship at 20 Hz, the fight at 60 Hz.
            if let Some(ship) = self.ships.get_mut(b.ship) {
                ship.step(DT, events);
                for _ in 0..STEPS_PER_TICK {
                    b.step(ship, DT / f64::from(STEPS_PER_TICK), events);
                }
            }
            return;
        }
        if !self.abstract_mode {
            self.step(DT, events);
            return;
        }
        self.carry_ticks += 1;
        if self.carry_ticks >= self.abstract_ticks() {
            self.settle(events);
        }
    }

    /// Runs the pending partial abstract step, if any.
    fn settle(&mut self, events: &mut Vec<EventKind>) {
        if self.carry_ticks > 0 {
            #[allow(clippy::cast_precision_loss)]
            let dt = self.carry_ticks as f64 * DT;
            self.carry_ticks = 0;
            self.step(dt, events);
        }
    }

    /// Switches fidelity. Going to full first settles the partial step.
    pub fn set_abstract(&mut self, abstract_mode: bool, events: &mut Vec<EventKind>) {
        if abstract_mode == self.abstract_mode {
            return;
        }
        if !abstract_mode {
            self.settle(events);
        }
        self.abstract_mode = abstract_mode;
        events.push(EventKind::FidelityChanged { abstract_mode });
    }

    /// One step of `dt` seconds: combat orders and power requests, every
    /// ship's own step, then combat resolution.
    pub fn step(&mut self, dt: f64, events: &mut Vec<EventKind>) {
        if let Some(c) = &mut self.combat {
            combat::prepare(c, &mut self.ships);
        }
        for ship in &mut self.ships {
            ship.step(dt, events);
        }
        if let Some(c) = &mut self.combat {
            combat::resolve(c, &mut self.ships, dt, events);
        }
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        for ship in &self.ships {
            ship.hash_into(h);
        }
        if let Some(c) = &self.combat {
            c.hash_into(h);
        }
        if self.abstract_mode || self.carry_ticks > 0 {
            h.write_u64(1 + self.carry_ticks);
        }
        if let Some(b) = &self.boarding {
            h.write_u64(self.ship_ticks);
            b.hash_into(h);
        }
    }
}
