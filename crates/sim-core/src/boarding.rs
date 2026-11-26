//! Boarding (DESIGN.md §9, §9b): your Security Officer against a ship's crew,
//! top-down and real-time, at 60 steps a second (three per tick). The ship
//! sim keeps running underneath (fires, venting, power); galaxy time is
//! stopped while a boarding is open. Units move at tile level.
//!
//! The officer is driven by `OfficerInput` from the UI each frame; enemies
//! by their own rules. Everything is deterministic given the inputs.

mod enemy;
pub mod grid;
mod officer;

pub use self::officer::Usable;
mod shoot;

use serde::{Deserialize, Serialize};
use sim_data::boarding::BoardingTuning;
use sim_data::scenario::BoardingDef;

use crate::event::EventKind;
use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};
use crate::ship::Ship;
use crate::ship::layout::BuildError;

/// Boarding steps per tick (20 Hz ticks, 60 Hz boarding).
pub const STEPS_PER_TICK: u32 = 3;
/// Stream subsystem tag for boarding randomness (spread, conduit hits).
const SUBSYSTEM_BOARDING: u32 = 5;
/// How long a shot's tracer stays in the state for drawing, s.
const TRACER_S: f64 = 0.1;

/// What the officer's player is doing this frame. Movement, aim and the
/// trigger are held states; the rest are one-shot presses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct OfficerInput {
    /// Movement direction (any length; clamped to 1).
    pub move_x: f64,
    pub move_y: f64,
    /// Aim angle, radians (0 = +x, y down).
    pub aim: f64,
    pub fire: bool,
    pub reload: bool,
    pub grenade: bool,
    pub medkit: bool,
    #[serde(rename = "use")]
    pub use_: bool,
    /// Switch to weapon 0 (rifle) or 1 (sidearm).
    pub weapon: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gun {
    pub magazine: u32,
    /// Spare magazines; `None` for unlimited.
    pub spares: Option<u32>,
    pub cooldown_s: f64,
    /// Seconds of reloading left; 0 when not reloading.
    pub reload_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Officer {
    pub pos: (f64, f64),
    pub aim: f64,
    pub health: f64,
    pub shield: f64,
    /// Seconds since last damaged (the shield recharges after a delay).
    pub since_hit_s: f64,
    /// 0 rifle, 1 sidearm.
    pub weapon: u8,
    pub guns: [Gun; 2],
    pub grenades: u32,
    pub medkits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyState {
    /// Holding its post.
    Guard,
    /// Fighting the officer.
    Engage,
    /// Going to fix something (engineers).
    Repair,
    /// Running from the officer (engineers).
    Flee,
    Surrendered,
    Dead,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Enemy {
    /// A kind in `boarding.toml` (`crew`, `elite`, `engineer`, `captain`).
    pub kind: String,
    pub pos: (f64, f64),
    pub post: (f64, f64),
    pub aim: f64,
    pub health: f64,
    pub state: EnemyState,
    pub cooldown_s: f64,
    /// Where the officer was last seen, if ever.
    pub last_seen: Option<(f64, f64)>,
    /// Tiles to walk through, next first.
    pub path: Vec<(i32, i32)>,
    pub repath_s: f64,
    /// Seconds of repair work done on the current job.
    pub work_s: f64,
}

/// A thrown incendiary grenade.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grenade {
    pub pos: (f64, f64),
    pub dir: (f64, f64),
    pub travel_left: f64,
    pub fuse_s: f64,
}

/// A shot's line, kept briefly for drawing tracers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tracer {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// 0 for the officer, 1 + enemy index for enemies.
    pub unit: u8,
    pub age_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoardingOutcome {
    /// The captain died and the crew gave up.
    Surrendered,
    /// Every enemy is dead.
    Cleared,
    /// The officer died; the raid is lost.
    OfficerDown,
}

/// A boarding of bubble ship `ship`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Boarding {
    pub ship: usize,
    pub officer: Officer,
    pub enemies: Vec<Enemy>,
    pub grenades: Vec<Grenade>,
    pub tracers: Vec<Tracer>,
    pub outcome: Option<BoardingOutcome>,
    /// Boarding time elapsed, s.
    pub elapsed_s: f64,
    /// What the officer could use right now (for the UI's prompt).
    pub usable: Option<Usable>,
    input: OfficerInput,
    tuning: BoardingTuning,
    rng: RngStream,
}

impl Boarding {
    /// A boarding of `target` (bubble ship index `ship`) as `def` describes.
    pub fn new(
        def: &BoardingDef,
        tuning: &BoardingTuning,
        target: &Ship,
        ship: usize,
        seed: u64,
        stream: u64,
    ) -> Result<Self, BuildError> {
        let layout = target.layout();
        let centre = |room: &str| -> Result<(f64, f64), BuildError> {
            let r = layout.room_index(room)?;
            Ok(layout.zones[layout.rooms[r].zones[0]].centre)
        };
        let enemies = def
            .enemies
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let (x, y) = centre(&e.room)?;
                // Spread units sharing a room so they do not stack.
                #[allow(clippy::cast_precision_loss)]
                let offset = (i % 3) as f64 * 0.8 - 0.8;
                Ok(enemy::spawn(&e.kind, (x + offset, y), tuning))
            })
            .collect::<Result<Vec<_>, BuildError>>()?;
        Ok(Self {
            ship,
            officer: officer::spawn(centre(&def.entry)?, tuning),
            enemies,
            grenades: Vec::new(),
            tracers: Vec::new(),
            outcome: None,
            elapsed_s: 0.0,
            usable: None,
            input: OfficerInput::default(),
            tuning: tuning.clone(),
            rng: RngStream::derive(
                seed,
                StreamKey {
                    subsystem: SUBSYSTEM_BOARDING,
                    index: stream,
                },
            ),
        })
    }

    #[must_use]
    pub fn tuning(&self) -> &BoardingTuning {
        &self.tuning
    }

    /// Takes the latest input: held states replace, presses are kept until used.
    pub fn set_input(&mut self, input: OfficerInput) {
        let pressed = self.input;
        self.input = OfficerInput {
            reload: pressed.reload || input.reload,
            grenade: pressed.grenade || input.grenade,
            medkit: pressed.medkit || input.medkit,
            use_: pressed.use_ || input.use_,
            weapon: input.weapon.or(pressed.weapon),
            ..input
        };
    }

    /// One boarding step of `dt` seconds on `ship` (the boarded ship).
    pub fn step(&mut self, ship: &mut Ship, dt: f64, events: &mut Vec<EventKind>) {
        self.tracers.retain_mut(|t| {
            t.age_s += dt;
            t.age_s < TRACER_S
        });
        if self.outcome.is_some() {
            return;
        }
        self.elapsed_s += dt;
        let input = self.input;
        self.input = OfficerInput {
            reload: false,
            grenade: false,
            medkit: false,
            use_: false,
            weapon: None,
            ..input
        };
        let live = crate::ship::view::live_rooms(ship);
        officer::step(self, ship, &live, input, dt, events);
        for e in 0..self.enemies.len() {
            enemy::step(self, ship, &live, e, dt, events);
        }
        shoot::step_grenades(self, ship, &live, dt, events);
        self.usable = officer::nearest_usable(ship, self.officer.pos, self.tuning.use_reach_tiles);
        self.decide_outcome(events);
    }

    fn decide_outcome(&mut self, events: &mut Vec<EventKind>) {
        let captain_dead = self
            .enemies
            .iter()
            .any(|e| e.kind == "captain" && e.state == EnemyState::Dead);
        let all_dead = self.enemies.iter().all(|e| e.state == EnemyState::Dead);
        let outcome = if self.officer.health <= 0.0 {
            Some(BoardingOutcome::OfficerDown)
        } else if all_dead {
            Some(BoardingOutcome::Cleared)
        } else if captain_dead {
            Some(BoardingOutcome::Surrendered)
        } else {
            None
        };
        let Some(o) = outcome else { return };
        self.outcome = Some(o);
        for e in self
            .enemies
            .iter_mut()
            .filter(|e| e.state != EnemyState::Dead)
        {
            e.state = EnemyState::Surrendered;
        }
        events.push(match o {
            BoardingOutcome::Surrendered => EventKind::Surrendered,
            BoardingOutcome::Cleared => EventKind::BoardingCleared,
            BoardingOutcome::OfficerDown => EventKind::OfficerDown,
        });
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        let o = &self.officer;
        for v in [
            o.pos.0,
            o.pos.1,
            o.aim,
            o.health,
            o.shield,
            o.since_hit_s,
            self.elapsed_s,
        ] {
            h.write_f64(v);
        }
        h.write_u64(u64::from(o.weapon) | u64::from(o.grenades) << 8 | u64::from(o.medkits) << 16);
        for g in &o.guns {
            h.write_u64(u64::from(g.magazine) | g.spares.map_or(u64::MAX >> 1, u64::from) << 16);
            h.write_f64(g.cooldown_s);
            h.write_f64(g.reload_s);
        }
        for e in &self.enemies {
            for v in [
                e.pos.0,
                e.pos.1,
                e.aim,
                e.health,
                e.cooldown_s,
                e.repath_s,
                e.work_s,
            ] {
                h.write_f64(v);
            }
            h.write_u64(e.state as u64 | (e.path.len() as u64) << 8);
        }
        for g in &self.grenades {
            for v in [g.pos.0, g.pos.1, g.travel_left, g.fuse_s] {
                h.write_f64(v);
            }
        }
        h.write_u64(self.outcome.map_or(0, |o| 1 + o as u64));
        self.rng.hash_into(h);
    }
}

#[cfg(test)]
mod tests;
