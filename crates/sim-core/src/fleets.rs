//! Fleets (DESIGN.md §7b fleets, war and supply; Stage 8c). A fleet is a
//! few warships under one faction. Every ship is a full `Ship` (one state,
//! two steppers, §16 item 2), so battles can be fought ship by ship; outside
//! battle a fleet's ships are not stepped.
//!
//! Ships are built at a faction's shipyard from goods bought on the market
//! (`build`), fleets move along lanes like traders but slower (`movement`),
//! and they live on supplies bought from worlds their owner holds
//! (`supply`).

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::fleets::{ClassDef, FleetTuning};

use crate::hash::StateHasher;
use crate::ship::Ship;

pub use build::Yard;

mod build;
mod movement;
mod supply;

/// One warship in a fleet: its class (index in `Military::classes`) and its
/// full state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FleetShip {
    pub class: u16,
    pub ship: Ship,
}

/// Where a fleet is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FleetPlace {
    At {
        system: u16,
    },
    Moving {
        from: u16,
        to: u16,
        depart: u64,
        arrive: u64,
        rest: Vec<u16>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fleet {
    pub id: u32,
    /// Faction index.
    pub owner: u8,
    pub ships: Vec<FleetShip>,
    pub place: FleetPlace,
    /// Where it has been told to be (it goes there and stays).
    pub station: u16,
    /// Supplies aboard: (good index, units), by good.
    pub stores: Vec<(u8, u32)>,
    /// Days in a row without supply.
    pub hungry_days: u32,
}

impl Fleet {
    /// The system it is in, if not under way.
    #[must_use]
    pub fn system(&self) -> Option<u16> {
        match self.place {
            FleetPlace::At { system } => Some(system),
            FleetPlace::Moving { .. } => None,
        }
    }

    /// Its strength: the class strength of each ship still able to fight.
    #[must_use]
    pub fn strength(&self, classes: &[ClassDef]) -> u32 {
        self.ships
            .iter()
            .filter(|s| s.ship.hull_fraction() > 0.3 && s.ship.crew_alive() > 0)
            .map(|s| classes.get(usize::from(s.class)).map_or(0, |c| c.strength))
            .sum()
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.id) << 8 | u64::from(self.owner));
        h.write_u64(u64::from(self.station) << 32 | u64::from(self.hungry_days));
        for (g, units) in &self.stores {
            h.write_u64(u64::from(*g) << 32 | u64::from(*units));
        }
        match &self.place {
            FleetPlace::At { system } => h.write_u64(u64::from(*system)),
            FleetPlace::Moving { to, arrive, .. } => h.write_u64(u64::from(*to) << 48 | arrive),
        }
        for s in &self.ships {
            h.write_u64(u64::from(s.class));
            s.ship.hash_into(h);
        }
    }
}

/// Every faction's fleets and yards, and what ships can be built.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Military {
    /// Classes in id order (from content).
    pub classes: Vec<ClassDef>,
    pub class_ids: Vec<String>,
    /// One built ship of each class, copied when a ship is built.
    prototypes: Vec<Ship>,
    /// Per class: (good index, units) to build one, and used a day.
    builds: Vec<Vec<(u8, u32)>>,
    supplies: Vec<Vec<(u8, u32)>>,
    pub tuning: FleetTuning,
    pub fleets: Vec<Fleet>,
    pub yards: Vec<Yard>,
    next_fleet: u32,
    /// The good index fleets spend on occupation.
    munitions: u8,
    /// Ships built so far (each gets its own random stream).
    built: u64,
    seed: u64,
}

impl Military {
    /// No fleets yet; prototypes built from each class's crew scenario (a
    /// class whose ship cannot be built is left out; lint rules that out).
    #[must_use]
    pub fn new(content: &Content, seed: u64) -> Self {
        let mut prototypes = Vec::new();
        let mut kept = Vec::new();
        for (id, c) in &content.fleets.classes {
            if let Ok(ship) = Ship::from_scenario(content, &c.scenario, seed, 0) {
                prototypes.push(ship);
                kept.push((id.clone(), c.clone()));
            }
        }
        let goods: Vec<&String> = content.economy.goods.keys().collect();
        let index = |list: &std::collections::BTreeMap<String, u32>| -> Vec<(u8, u32)> {
            list.iter()
                .filter_map(|(g, n)| {
                    let i = goods.iter().position(|k| *k == g)?;
                    Some((u8::try_from(i).ok()?, *n))
                })
                .collect()
        };
        Self {
            builds: kept.iter().map(|(_, c)| index(&c.build)).collect(),
            supplies: kept.iter().map(|(_, c)| index(&c.supply)).collect(),
            class_ids: kept.iter().map(|(id, _)| id.clone()).collect(),
            classes: kept.into_iter().map(|(_, c)| c).collect(),
            prototypes,
            tuning: content.fleets.tuning,
            fleets: Vec::new(),
            yards: Vec::new(),
            next_fleet: 1,
            munitions: u8::try_from(
                content
                    .economy
                    .goods
                    .keys()
                    .position(|g| g == "munitions")
                    .unwrap_or(0),
            )
            .unwrap_or(0),
            built: 0,
            seed,
        }
    }

    /// A new ship of class `class` with its own random stream.
    pub(crate) fn new_ship(&mut self, class: u16) -> Option<FleetShip> {
        let mut ship = self.prototypes.get(usize::from(class))?.clone();
        self.built += 1;
        ship.reseed(self.seed, 1_000_000 + self.built);
        Some(FleetShip { class, ship })
    }

    /// A new ship of `class` (for tests elsewhere in the crate).
    #[cfg(test)]
    pub(crate) fn new_ship_for_test(&mut self, class: u16) -> FleetShip {
        self.new_ship(class)
            .unwrap_or_else(|| panic!("no class {class}"))
    }

    /// The good fleets spend on occupation (the first good any class
    /// supplies besides food and fuel: munitions in the shipped content).
    #[must_use]
    pub fn munitions_good(&self) -> u8 {
        self.munitions
    }

    /// Faction `owner`'s fleets.
    pub fn fleets_of(&self, owner: u8) -> impl Iterator<Item = &Fleet> {
        self.fleets.iter().filter(move |f| f.owner == owner)
    }

    /// The total strength of faction `owner`'s fleets.
    #[must_use]
    pub fn strength_of(&self, owner: u8) -> u32 {
        self.fleets_of(owner)
            .map(|f| f.strength(&self.classes))
            .sum()
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.next_fleet) << 32 | self.built);
        for y in &self.yards {
            y.hash_into(h);
        }
        for f in &self.fleets {
            f.hash_into(h);
        }
    }
}

#[cfg(test)]
mod tests;
