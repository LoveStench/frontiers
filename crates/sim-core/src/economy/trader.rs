//! Trade ships as they really are (DESIGN.md §5b: physical transport):
//! where each one is, what it carries, its credits, and its own memory and
//! charts. Planning happens in `sim-ai` from what the trader has seen
//! (beliefs only, §16 item 3); this module only holds the truth and the
//! trader's side of trading.

use serde::{Deserialize, Serialize};

pub use sim_ai::contract::Crew;
pub use sim_ai::trader::{Me, Outlook, Plan};
pub use sim_beliefs::observe::{Cargo, LocalMarket, Sighting, expected_left, price_at, trust_pct};

use super::chart::Chart;
use super::hire::Hire;
use crate::hash::StateHasher;
use crate::rng::RngStream;

/// Most systems a trader steers clear of at once.
pub const AVOID_MAX: usize = 8;

/// The last time pirates raided a trader: when, leaving which system, what
/// they took and what the trader had paid for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaidNote {
    pub hour: u64,
    pub system: u16,
    /// (good, units) per lot taken.
    pub taken: Vec<(u8, u32)>,
    pub paid: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// At planet `world` of a system until hour `until` (§5f).
    Docked { system: u16, world: u16, until: u64 },
    /// On the lane `from` -> `to`, arriving at hour `arrive`; `rest` is the
    /// rest of the route after `to`, and `land` the planet to arrive at
    /// (`NO_WORLD`: the last system's port). A flight between two planets of
    /// one system has `from == to`.
    Travelling {
        from: u16,
        to: u16,
        depart: u64,
        arrive: u64,
        rest: Vec<u16>,
        land: u16,
    },
    /// Its ship was destroyed at `system` (DESIGN.md §7b physical pirates);
    /// a crew starts over in this slot at a hub from hour `until`.
    Lost { system: u16, until: u64 },
}

/// What decides a trader's moves (DESIGN.md §16 item 4: the player is a
/// trader with a different input source, never a special case).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pilot {
    /// The NPC planner: plans from its sightings after each dock period.
    Planner,
    /// Orders from outside (the player's UI, or a scripted bot). Waits
    /// docked until ordered; never sells or plans on its own.
    Commands,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trader {
    pub pilot: Pilot,
    /// A bulk freighter: carries only common goods, in a bigger hold.
    pub bulk: bool,
    pub place: Place,
    /// Lots carried, at most one per good; their units never exceed the
    /// hold's capacity.
    pub hold: Vec<Cargo>,
    pub credits: u64,
    pub memory: Vec<Sighting>,
    /// Most sightings it keeps.
    pub memory_cap: u32,
    /// Systems it steers clear of until a day, after pirates raided it
    /// there: (system, until day).
    #[serde(default)]
    pub avoid: Vec<(u16, u32)>,
    /// The last raid on it, if any.
    #[serde(default)]
    pub last_raid: Option<RaidNote>,
    /// The faction run it is hired for, if any.
    #[serde(default)]
    pub hire: Option<Hire>,
    pub chart: Chart,
    pub rng: RngStream,
    /// Who crews it: factions and worlds hold opinions of crews, so a new
    /// crew in this slot starts with none (DESIGN.md §5c).
    #[serde(default)]
    pub crew: u32,
    /// Its alignment: (principled + / mercenary -, merciful + / ruthless -),
    /// the running summary of its deeds (§5c).
    #[serde(default)]
    pub alignment: [i32; 2],
    /// Worlds that turned it away, and the day it will try them again.
    #[serde(default)]
    pub refused: Vec<(u16, u32)>,
    /// Deeds it did in space, to tell at the next world it docks at: (tag,
    /// day).
    #[serde(default)]
    pub told: Vec<(u8, u32)>,
    /// The contract it has taken, if any (§6b).
    #[serde(default)]
    pub job: Option<u32>,
    /// Board summaries friends told it of that are newer than its own
    /// sightings: (world, open contracts by kind, day seen). At most one
    /// per world it remembers (DESIGN.md §5c gossip).
    #[serde(default)]
    pub heard_boards: Vec<HeardBoard>,
}

/// A board summary heard from a friend: (world, open contracts by kind,
/// the day it was seen).
pub type HeardBoard = (u16, [u8; sim_beliefs::contract::KINDS], u32);

impl Trader {
    /// Remembers today's prices at every local market, keeping the newest
    /// `memory` sightings.
    pub fn observe(&mut self, here: u16, day: u32, local: &[LocalMarket], memory: u32) {
        sim_beliefs::observe::remember(&mut self.memory, here, day, local, memory);
    }

    /// Credits paid per unit of `good` in the hold.
    #[must_use]
    pub fn paid_for(&self, good: u8) -> u32 {
        let lot = self.hold.iter().find(|c| c.good == good);
        lot.map_or(0, |c| c.paid)
    }

    /// Units in the hold, all goods together.
    #[must_use]
    pub fn held(&self) -> u32 {
        self.hold.iter().map(|c| c.qty).sum()
    }

    /// Adds `qty` units of `good` bought for `cost` credits in all, merging
    /// with a lot of the same good (paid becomes the average per unit).
    pub fn load(&mut self, good: u8, qty: u32, cost: u64, sell_at: u16) {
        if qty == 0 {
            return;
        }
        match self.hold.iter_mut().find(|c| c.good == good) {
            Some(c) => {
                let total = u64::from(c.paid) * u64::from(c.qty) + cost;
                c.qty += qty;
                c.paid = u32::try_from(total / u64::from(c.qty)).unwrap_or(u32::MAX);
                c.sell_at = sell_at;
            }
            None => self.hold.push(Cargo {
                good,
                qty,
                paid: u32::try_from(cost / u64::from(qty)).unwrap_or(u32::MAX),
                sell_at,
            }),
        }
    }

    /// Takes up to `qty` units of `good` out of the hold; returns how many.
    pub fn unload(&mut self, good: u8, qty: u32) -> u32 {
        let Some(i) = self.hold.iter().position(|c| c.good == good) else {
            return 0;
        };
        let taken = qty.min(self.hold[i].qty);
        self.hold[i].qty -= taken;
        if self.hold[i].qty == 0 {
            self.hold.remove(i);
        }
        taken
    }

    /// Loses `pct` % of every lot it carries (at least one unit of each),
    /// returning what was taken as (good, units).
    pub fn lose_share(&mut self, pct: u32) -> Vec<(u8, u32)> {
        let mut taken = Vec::new();
        for c in &mut self.hold {
            let units = (u64::from(c.qty) * u64::from(pct) / 100).max(1);
            let units = u32::try_from(units).unwrap_or(c.qty).min(c.qty);
            c.qty -= units;
            taken.push((c.good, units));
        }
        self.hold.retain(|c| c.qty > 0);
        taken
    }

    /// Pirates raid it leaving `system` at `hour`: it loses `pct` % of every
    /// lot, steers clear of the system until day `until`, and remembers the
    /// raid. Returns what was taken as (good, units).
    pub fn raided(
        &mut self,
        pct: u32,
        (system, hour): (u16, u64),
        (today, until): (u32, u32),
    ) -> Vec<(u8, u32)> {
        let paid_each: Vec<(u8, u32)> = self.hold.iter().map(|c| (c.good, c.paid)).collect();
        let taken = self.lose_share(pct);
        let paid = taken
            .iter()
            .map(|&(g, units)| {
                let each = paid_each.iter().find(|p| p.0 == g).map_or(0, |p| p.1);
                u64::from(units) * u64::from(each)
            })
            .sum();
        self.avoid_until(system, today, until);
        self.last_raid = Some(RaidNote {
            hour,
            system,
            taken: taken.clone(),
            paid,
        });
        taken
    }

    /// Where and when it remembers being raided, as (system, day);
    /// `memory` is how many days a raid is remembered.
    #[must_use]
    pub fn raid_reports(&self, memory: u32) -> Vec<(u16, u32)> {
        self.avoid
            .iter()
            .map(|&(s, until)| (s, until.saturating_sub(memory)))
            .collect()
    }

    /// Hears at a hub of pirates at `system`: steers clear of it until day
    /// `until`, unless it already does for as long.
    pub fn hear_of_raid(&mut self, system: u16, today: u32, until: u32) {
        let known = self.avoid.iter().any(|&(s, u)| s == system && u >= until);
        if until > today && !known {
            self.avoid_until(system, today, until);
        }
    }

    /// Steers clear of `system` until day `until` (forgetting expired
    /// ones; at most `AVOID_MAX` kept, the oldest dropped).
    pub fn avoid_until(&mut self, system: u16, today: u32, until: u32) {
        self.avoid.retain(|&(s, u)| u > today && s != system);
        if self.avoid.len() >= AVOID_MAX {
            self.avoid.remove(0);
        }
        self.avoid.push((system, until));
    }

    /// The freshest board summary it knows for world `w`, from its own
    /// sighting or a friend's: (open contracts by kind, day seen).
    #[must_use]
    pub fn board_of(&self, w: u16) -> Option<([u8; sim_beliefs::contract::KINDS], u32)> {
        let seen = self.memory.iter().find(|s| s.world == w)?;
        let heard = self.heard_boards.iter().find(|b| b.0 == w);
        match heard {
            Some(&(_, board, day)) if day > seen.day => Some((board, day)),
            _ => Some((seen.board, seen.day)),
        }
    }

    /// The planet it is docked at, if any.
    #[must_use]
    pub fn docked_world(&self) -> Option<u16> {
        match self.place {
            Place::Docked { world, .. } => Some(world),
            Place::Travelling { .. } | Place::Lost { .. } => None,
        }
    }

    /// Whether it remembers world `w` turning it away (until a day after
    /// `day`).
    #[must_use]
    pub fn refused_at(&self, w: u16, day: u32) -> bool {
        self.refused.iter().any(|&(r, until)| r == w && until > day)
    }

    /// World `w` turned it away on `today`: it keeps clear until `until`
    /// (forgetting refusals that are over).
    pub fn turned_away(&mut self, w: u16, today: u32, until: u32) {
        self.refused.retain(|&(r, u)| u > today && r != w);
        self.refused.push((w, until));
    }

    /// Decides the next run from the local markets and memory only.
    pub fn plan(&mut self, o: &Outlook) -> Plan {
        self.plan_scored(o).0
    }

    /// As `plan`, with the run's expected score per trip hour.
    pub fn plan_scored(&mut self, o: &Outlook) -> (Plan, u64) {
        // Built inline so the memory borrow and the RNG borrow stay apart.
        let me = Me {
            bulk: self.bulk,
            credits: self.credits,
            cargo: self.hold.first().copied(),
            memory: &self.memory,
            avoid: &self.avoid,
            refused: &self.refused,
        };
        me.plan_scored(&mut self.rng, o)
    }

    /// What it knows of itself for contracts, with a hold of `capacity`
    /// carrying the goods in the bitset `carries`.
    #[must_use]
    pub fn crew_view(&self, capacity: u32, carries: u32) -> Crew<'_> {
        Crew {
            credits: self.credits,
            hold: &self.hold,
            room: capacity.saturating_sub(self.held()),
            carries,
            principled: self.alignment[0],
            memory: &self.memory,
            avoid: &self.avoid,
        }
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.pilot == Pilot::Commands));
        h.write_u64(u64::from(self.chart.count()));
        h.write_u64(u64::from(self.bulk));
        self.hash_place(h);
        self.hash_hold(h);
        h.write_u64(self.credits);
        for &(s, until) in &self.avoid {
            h.write_u64(u64::from(s) << 32 | u64::from(until));
        }
        if let Some(r) = &self.last_raid {
            h.write_u64(r.hour);
            h.write_u64(u64::from(r.system) << 48 | r.paid);
        }
        if let Some(hire) = &self.hire {
            hire.hash_into(h);
        }
        h.write_u64(self.memory.len() as u64);
        self.rng.hash_into(h);
        self.hash_crew(h);
    }

    fn hash_crew(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.crew));
        for a in self.alignment {
            h.write_u64(u64::from(a.cast_unsigned()));
        }
        for &(w, until) in &self.refused {
            h.write_u64(u64::from(w) << 32 | u64::from(until));
        }
        for &(tag, day) in &self.told {
            h.write_u64(u64::from(tag) << 32 | u64::from(day));
        }
        if let Some(id) = self.job {
            h.write_u64(1 << 40 | u64::from(id));
        }
        for &(w, board, day) in &self.heard_boards {
            h.write_u64(u64::from(w) << 32 | u64::from(day));
            h.write_u64(u64::from(u32::from_le_bytes(board)));
        }
    }

    fn hash_place(&self, h: &mut StateHasher) {
        match &self.place {
            Place::Docked {
                system,
                world,
                until,
            } => {
                h.write_u64(u64::from(*system) << 16 | u64::from(*world));
                h.write_u64(*until);
            }
            Place::Travelling {
                from,
                to,
                arrive,
                rest,
                land,
                ..
            } => {
                h.write_u64(u64::from(*land) << 32 | u64::from(*from) << 16 | u64::from(*to));
                h.write_u64(*arrive);
                h.write_u64(rest.len() as u64);
            }
            Place::Lost { system, until } => {
                h.write_u64(u64::MAX - u64::from(*system));
                h.write_u64(*until);
            }
        }
    }

    fn hash_hold(&self, h: &mut StateHasher) {
        for c in &self.hold {
            h.write_u64(u64::from(c.good) << 48 | u64::from(c.qty) << 16 | u64::from(c.sell_at));
            h.write_u64(u64::from(c.paid));
        }
    }
}
