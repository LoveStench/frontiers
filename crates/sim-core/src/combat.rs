//! Ship-to-ship combat between two ships (DESIGN.md §11; Stage 3 is 1v1).
//!
//! Positioning is range plus each ship's bearing to the enemy (DESIGN.md
//! §11, positioning model). Weapons charge from the power the energy split
//! gives them and fire volleys; shields absorb; hits land on rooms through
//! the ship hit model (`ship::damage`). The same functions run in full
//! fidelity and abstract mode; only the step length differs.

mod bot;
mod step;
mod volley;

use serde::{Deserialize, Serialize};
use sim_data::scenario::Controller;
use sim_data::systems::Category;

use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};
use crate::ship::Ship;

pub use self::step::{prepare, resolve};

/// Stream subsystem tag for combat randomness (hit rolls, hit lanes).
const SUBSYSTEM_COMBAT: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RangeOrder {
    Close,
    Hold,
    Open,
}

/// Which side of the ship to turn toward the enemy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FacingOrder {
    Bow,
    Port,
    Starboard,
    Stern,
}

impl FacingOrder {
    /// The enemy bearing (degrees from the bow, port positive) this order aims for.
    #[must_use]
    pub fn target_bearing_deg(self) -> f64 {
        match self {
            FacingOrder::Bow => 0.0,
            FacingOrder::Port => 90.0,
            FacingOrder::Starboard => -90.0,
            FacingOrder::Stern => 180.0,
        }
    }
}

/// A ship's standing combat orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatOrders {
    /// Energy split in percent: guns, thrusters, shields (normalised on use).
    pub split: [u8; 3],
    pub range: RangeOrder,
    pub facing: FacingOrder,
    /// Fire at will (true) or hold fire.
    pub fire: bool,
}

impl Default for CombatOrders {
    fn default() -> Self {
        Self {
            split: [34, 33, 33],
            range: RangeOrder::Hold,
            facing: FacingOrder::Bow,
            fire: true,
        }
    }
}

/// A weapon's charge and ammunition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeaponState {
    /// Index of the weapon system on its ship.
    pub system: usize,
    /// Seconds of full-power charge built up.
    pub charge_s: f64,
    /// Volleys left; `None` for weapons that use no ammunition.
    pub ammo: Option<u32>,
}

/// One ship's side of the fight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatSide {
    pub controller: Controller,
    pub orders: CombatOrders,
    /// Bearing of the enemy from this ship's bow, degrees, port positive.
    pub bearing_deg: f64,
    pub shield_hp: f64,
    pub weapons: Vec<WeaponState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    /// The ship at this index won.
    Won(u8),
    Draw,
}

/// A fight between bubble ships 0 and 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    pub range_m: f64,
    pub sides: [CombatSide; 2],
    pub elapsed_s: f64,
    pub outcome: Option<Outcome>,
    rng: RngStream,
}

/// A change to one side's orders. Any input source sends these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatCommand {
    Split([u8; 3]),
    Range(RangeOrder),
    Facing(FacingOrder),
    Fire(bool),
}

impl Combat {
    /// A fight starting at `range_m`, both ships facing each other bow-on.
    #[must_use]
    pub fn new(
        ships: &[Ship],
        controllers: [Controller; 2],
        range_m: f64,
        seed: u64,
        stream: u64,
    ) -> Self {
        let side = |s: usize| CombatSide {
            controller: controllers[s],
            orders: CombatOrders::default(),
            bearing_deg: 0.0,
            shield_hp: ships.get(s).map_or(0.0, max_shield),
            weapons: ships.get(s).map_or_else(Vec::new, weapons_of),
        };
        Self {
            range_m,
            sides: [side(0), side(1)],
            elapsed_s: 0.0,
            outcome: None,
            rng: RngStream::derive(
                seed,
                StreamKey {
                    subsystem: SUBSYSTEM_COMBAT,
                    index: stream,
                },
            ),
        }
    }

    /// Applies an order change to `side` (0 or 1).
    pub fn command(&mut self, side: usize, command: CombatCommand) -> Result<(), String> {
        let orders = &mut self
            .sides
            .get_mut(side)
            .ok_or_else(|| format!("There is no side {side}."))?
            .orders;
        match command {
            CombatCommand::Split(split) => {
                if split.iter().map(|p| u32::from(*p)).sum::<u32>() == 0 {
                    return Err("The energy split needs at least one share above zero.".to_owned());
                }
                orders.split = split;
            }
            CombatCommand::Range(r) => orders.range = r,
            CombatCommand::Facing(f) => orders.facing = f,
            CombatCommand::Fire(f) => orders.fire = f,
        }
        Ok(())
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_f64(self.range_m);
        h.write_f64(self.elapsed_s);
        h.write_u64(match self.outcome {
            None => 0,
            Some(Outcome::Won(s)) => 1 + u64::from(s),
            Some(Outcome::Draw) => 9,
        });
        for side in &self.sides {
            let o = side.orders;
            h.write_bytes(&o.split);
            h.write_u64(o.range as u64 | (o.facing as u64) << 4 | u64::from(o.fire) << 8);
            h.write_f64(side.bearing_deg);
            h.write_f64(side.shield_hp);
            for w in &side.weapons {
                h.write_u64(w.system as u64);
                h.write_f64(w.charge_s);
                h.write_u64(w.ammo.map_or(u64::MAX, u64::from));
            }
        }
        self.rng.hash_into(h);
    }
}

/// Full shield strength: the sum of the ship's shield generators.
#[must_use]
pub fn max_shield(ship: &Ship) -> f64 {
    ship.layout()
        .systems
        .iter()
        .filter(|s| s.def.category == Category::Shield)
        .map(|s| s.def.shield_hp)
        .sum()
}

fn weapons_of(ship: &Ship) -> Vec<WeaponState> {
    ship.layout()
        .systems
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let w = s.def.weapon.as_ref()?;
            Some(WeaponState {
                system: i,
                charge_s: 0.0,
                ammo: (w.ammo > 0).then_some(w.ammo),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
