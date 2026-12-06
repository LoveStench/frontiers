//! What a trader sees and remembers (DESIGN.md §5b-3, §5d): the markets in
//! the system it is docked at, its own cargo, and sightings of markets it
//! has left, with the rules for estimating a remembered market later.

use serde::{Deserialize, Serialize};
use sim_data::economy::MarketTuning;

use crate::contract::KINDS;
use crate::market::{self, Demand};

/// One market seen on the dock: its stock of each good, the stock it wanted
/// (0 where it was not buying), and which goods it needs. From these and
/// the public price rule a trader estimates what the market will pay by the
/// time it gets there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sighting {
    pub world: u16,
    pub system: u16,
    pub day: u32,
    pub stock: Vec<u32>,
    pub target: Vec<u32>,
    pub needed: u32,
    /// People living there (news, §5c).
    pub people: u64,
    /// Goods it was short of, as a bitset (news, §5c).
    pub short: u32,
    /// How well its needs were met, % (visible: empty shelves, idle
    /// works, hungry people).
    pub met_pct: u32,
    /// Each faction's influence there (by faction index), as anyone
    /// visiting sees it (flags, officials, garrisons; §7b territory).
    pub influence: Vec<u16>,
    /// Each faction's fleet strength in the world's system (by faction
    /// index), as anyone there sees it.
    pub forces: Vec<u16>,
    /// Contracts open on its board, by kind (`contract::Task::kind`), as
    /// anyone docked there sees them (DESIGN.md §6b: sightings carry a
    /// summary of each board, with its age).
    #[serde(default)]
    pub board: [u8; KINDS],
}

/// One lot in a trader's own hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cargo {
    pub good: u8,
    pub qty: u32,
    /// Credits paid per unit.
    pub paid: u32,
    /// The world it is taking the cargo to.
    pub sell_at: u16,
}

/// A market a docked trader can see right now (borrowed from the world it
/// observes, so building one costs nothing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalMarket<'a> {
    pub world: u16,
    /// Price of each good (what buying one costs, and what selling earns).
    pub prices: &'a [u32],
    /// Stock the market wants of each good (0: it does not buy that good).
    pub target: &'a [u64],
    pub stock: &'a [u64],
    /// The market's own daily use of each good.
    pub use_per_day: &'a [u64],
    /// Goods it needs (rather than merely wants), as a bitset.
    pub needed: u32,
    /// People living there.
    pub people: u64,
    /// Goods it is short of, as a bitset.
    pub short: u32,
    /// How well its needs were met yesterday, %.
    pub met_pct: u32,
    /// Each faction's influence there, by faction index.
    pub influence: &'a [u16],
    /// Each faction's fleet strength in its system, by faction index.
    pub forces: &'a [u16],
    /// Contracts open on its board, by kind.
    pub board: [u8; KINDS],
}

impl LocalMarket<'_> {
    /// Whether the market buys good `g`.
    #[must_use]
    pub fn buys(&self, g: usize) -> bool {
        self.target.get(g).is_some_and(|t| *t > 0)
    }

    /// Units of good `g` it will sell: only stock above what it wants to
    /// hold, so a world never sells what it needs.
    #[must_use]
    pub fn for_sale(&self, g: usize) -> u64 {
        self.stock[g].saturating_sub(self.target[g])
    }
}

/// Remembers today's markets at `here` in `memory`, keeping the newest
/// `cap` sightings. A newer sighting of a world replaces the old one and
/// goes last, since memory order breaks ties in planning; a world new to a
/// full memory pushes out the oldest sighting (the first on a tie). Either
/// way the sighting it replaces lends it its buffers.
pub fn remember(memory: &mut Vec<Sighting>, here: u16, day: u32, local: &[LocalMarket], cap: u32) {
    let keep = usize::try_from(cap).unwrap_or(usize::MAX);
    for m in local {
        let replaced = match memory.iter().position(|s| s.world == m.world) {
            Some(i) => Some(memory.remove(i)),
            None if keep > 0 && memory.len() >= keep => oldest(memory).map(|i| memory.remove(i)),
            None => None,
        };
        let (mut stock, mut target, mut influence, mut forces) = replaced.map_or_else(
            || (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
            |old| (old.stock, old.target, old.influence, old.forces),
        );
        let small = |v: &u64| u32::try_from(*v).unwrap_or(u32::MAX);
        stock.clear();
        stock.extend(m.stock.iter().map(small));
        target.clear();
        target.extend(m.target.iter().map(small));
        influence.clear();
        influence.extend_from_slice(m.influence);
        forces.clear();
        forces.extend_from_slice(m.forces);
        memory.push(Sighting {
            world: m.world,
            system: here,
            day,
            stock,
            target,
            needed: m.needed,
            people: m.people,
            short: m.short,
            met_pct: m.met_pct,
            influence,
            forces,
            board: m.board,
        });
    }
    while memory.len() > keep {
        if let Some(i) = oldest(memory) {
            memory.remove(i);
        }
    }
}

/// The oldest sighting in `memory` (the first on a tie).
fn oldest(memory: &[Sighting]) -> Option<usize> {
    (0..memory.len()).min_by_key(|&i| memory[i].day)
}

impl Sighting {
    /// Becomes a copy of `other`, reusing its own buffers.
    pub fn copy_from(&mut self, other: &Self) {
        self.world = other.world;
        self.system = other.system;
        self.day = other.day;
        self.stock.clone_from(&other.stock);
        self.target.clone_from(&other.target);
        self.needed = other.needed;
        self.people = other.people;
        self.short = other.short;
        self.met_pct = other.met_pct;
        self.influence.clone_from(&other.influence);
        self.forces.clone_from(&other.forces);
        self.board = other.board;
    }
}

/// How far a sighting `age_days` old is trusted (%), never below half.
#[must_use]
pub fn trust_pct(age_days: u32, stale_pct_per_day: u32) -> u32 {
    100 - age_days.saturating_mul(stale_pct_per_day).min(50)
}

/// The stock of good `g` a market seen in `s` is expected to hold `days`
/// later, assuming it kept using its wanted stock over `cover` days.
#[must_use]
pub fn expected_left(s: &Sighting, g: usize, days: u64, cover: u64) -> u64 {
    let target = u64::from(s.target[g]);
    u64::from(s.stock[g]).saturating_sub(target / cover.max(1) * days)
}

/// The public price rule applied to stock `left` of good `g` at the market
/// seen in `s`.
#[must_use]
pub fn price_at(s: &Sighting, g: usize, left: u64, bases: &[u32], m: &MarketTuning) -> u32 {
    let demand = Demand {
        base: bases[g],
        target: u64::from(s.target[g]),
        need: s.needed & 1 << g != 0,
    };
    market::price(demand, left, m)
}
