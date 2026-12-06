//! Contracts (DESIGN.md §6b; Stage 9 part 3): every world's board, who
//! pays, the money set aside, and the stranded crews rescues are posted
//! for. A contract is posted from real state, taken by one crew at the
//! planet that posted it, and paid where it is done (deliveries) or on
//! the way home (scouting, rescue, smuggling). The reward is set aside
//! from the payer when it is posted and goes back if no one does it.
//!
//! The board is truth; what a crew reads off it are `Offer`s
//! (`sim_beliefs::contract`), which carry everything clients show.

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::contracts::ContractsContent;

pub use sim_beliefs::contract::{Job, KINDS, Offer, Task};

use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};

/// RNG subsystem tag for contracts (never reuse or renumber).
const SUBSYSTEM_CONTRACTS: u32 = 12;

/// Who pays a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Payer {
    /// A faction, from its treasury.
    Faction(u8),
    /// An independent world, from its purse.
    World(u16),
}

/// The crew working a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taker {
    pub trader: u32,
    pub crew: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contract {
    pub offer: Offer,
    pub payer: Payer,
    /// A hub's big contract.
    pub big: bool,
    pub taker: Option<Taker>,
    /// The task is done; the crew is heading home to be paid.
    pub homeward: bool,
}

impl Contract {
    /// The contract as its crew knows it.
    #[must_use]
    pub fn job(&self) -> Job {
        Job {
            offer: self.offer,
            homeward: self.homeward,
        }
    }

    fn hash_into(&self, h: &mut StateHasher) {
        let o = &self.offer;
        h.write_u64(u64::from(o.id) << 32 | u64::from(o.at) << 16 | u64::from(o.at_system));
        h.write_u64(u64::from(o.task.kind()) << 40 | u64::from(o.posted) << 8);
        h.write_u64(o.reward ^ o.bond << 40 ^ u64::from(o.deadline) << 20);
        let (a, b) = match o.task {
            Task::Deliver {
                good,
                qty,
                to,
                to_system,
            }
            | Task::Smuggle {
                good,
                qty,
                to,
                to_system,
            } => (u64::from(good) << 32 | u64::from(qty), pair(to, to_system)),
            Task::Scout { system, world } | Task::Rescue { system, world } => {
                (0, pair(world, system))
            }
        };
        h.write_u64(a);
        h.write_u64(b);
        let payer = match self.payer {
            Payer::Faction(f) => u64::from(f),
            Payer::World(w) => 1 << 32 | u64::from(w),
        };
        h.write_u64(payer << 2 | u64::from(self.big) << 1 | u64::from(self.homeward));
        if let Some(t) = self.taker {
            h.write_u64(u64::from(t.trader) << 32 | u64::from(t.crew));
        }
    }
}

fn pair(a: u16, b: u16) -> u64 {
    u64::from(a) << 16 | u64::from(b)
}

/// The crew of a ship lost to pirates, stranded in its wreck (§7b, §6b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wreck {
    /// The lost trader's slot and its crew.
    pub trader: u32,
    pub crew: u32,
    pub system: u16,
    /// The day it was wrecked, and the last day its crew lasts.
    pub since: u32,
    pub until: u32,
    /// Factions that have heard of it (bitset by faction index).
    pub known: u32,
    /// The rescue posted for it, if any.
    pub contract: Option<u32>,
    /// The trader carrying its crew home, once picked up.
    pub aboard: Option<u32>,
}

/// The deed tags contracts earn (indices into the tag list).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractTags {
    pub aid: u8,
    pub explore: u8,
    pub rescue: u8,
    pub smuggle: u8,
    pub break_contract: u8,
}

/// Counts by contract kind, for the sweep and the chronicle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractStats {
    pub posted: [u64; KINDS],
    pub taken: [u64; KINDS],
    pub done: [u64; KINDS],
    pub failed: [u64; KINDS],
    /// Expired or withdrawn untaken.
    pub lapsed: [u64; KINDS],
    pub caught: u64,
    /// Credits paid out to crews.
    pub paid: u64,
    pub stranded: u64,
    pub rescued: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contracts {
    pub tuning: ContractsContent,
    /// Open and taken contracts, by id.
    pub list: Vec<Contract>,
    next_id: u32,
    pub wrecks: Vec<Wreck>,
    pub stats: ContractStats,
    pub tags: ContractTags,
    /// Goods each faction bans (bitset by good, by faction index).
    pub banned: Vec<u32>,
    /// Credits each faction has set aside for new contracts (by faction
    /// index): filled daily from its levy, drawn on as it posts.
    #[serde(default)]
    pub funds: Vec<u64>,
    rng: RngStream,
}

impl Contracts {
    /// Empty boards for factions `ids` (in faction index order).
    #[must_use]
    pub fn new(content: &Content, ids: &[String], seed: u64) -> Self {
        let r = &content.reputation;
        let tag = |name: &str| r.tag(name).unwrap_or(0);
        Self {
            tuning: content.contracts,
            list: Vec::new(),
            next_id: 0,
            wrecks: Vec::new(),
            stats: ContractStats::default(),
            tags: ContractTags {
                aid: tag("aid"),
                explore: tag("explore"),
                rescue: tag("rescue"),
                smuggle: tag("smuggle"),
                break_contract: tag("break_contract"),
            },
            banned: ids.iter().map(|id| banned_goods(content, id)).collect(),
            funds: vec![0; ids.len()],
            rng: RngStream::derive(
                seed,
                StreamKey {
                    subsystem: SUBSYSTEM_CONTRACTS,
                    index: 0,
                },
            ),
        }
    }

    /// Boards for every faction in the content, in id order (the
    /// economy's own until the sim places its factions).
    #[must_use]
    pub fn of_content(content: &Content, seed: u64) -> Self {
        let ids: Vec<String> = content.factions.keys().cloned().collect();
        Self::new(content, &ids, seed)
    }

    /// Puts `offer` (its id filled in here) on the board; returns the id.
    pub fn post(&mut self, mut offer: Offer, payer: Payer, big: bool) -> u32 {
        offer.id = self.next_id;
        self.next_id += 1;
        self.stats.posted[usize::from(offer.task.kind())] += 1;
        self.list.push(Contract {
            offer,
            payer,
            big,
            taker: None,
            homeward: false,
        });
        offer.id
    }

    /// Contract `id`, if it is on the board.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&Contract> {
        let k = self.list.binary_search_by_key(&id, |c| c.offer.id).ok()?;
        self.list.get(k)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Contract> {
        let k = self.list.binary_search_by_key(&id, |c| c.offer.id).ok()?;
        self.list.get_mut(k)
    }

    /// Takes contract `id` off the board.
    pub fn remove(&mut self, id: u32) -> Option<Contract> {
        let k = self.list.binary_search_by_key(&id, |c| c.offer.id).ok()?;
        Some(self.list.remove(k))
    }

    /// Untaken contracts posted at any of `worlds`.
    pub fn open_at<'a>(&'a self, worlds: &'a [u16]) -> impl Iterator<Item = &'a Contract> + 'a {
        self.list
            .iter()
            .filter(|c| c.taker.is_none() && worlds.contains(&c.offer.at))
    }

    /// Open contracts at `world` (big ones or local ones) of `kind`, taken
    /// or not.
    #[must_use]
    pub fn count_at(&self, world: u16, big: bool, kind: Option<u8>) -> u32 {
        let n = self.list.iter().filter(|c| {
            c.offer.at == world && c.big == big && kind.is_none_or(|k| c.offer.task.kind() == k)
        });
        u32::try_from(n.count()).unwrap_or(u32::MAX)
    }

    /// The summary of `world`'s board a visitor writes down: untaken
    /// contracts there, by kind.
    #[must_use]
    pub fn board(&self, world: u16) -> [u8; KINDS] {
        let mut b = [0u8; KINDS];
        for c in self
            .list
            .iter()
            .filter(|c| c.offer.at == world && c.taker.is_none())
        {
            let k = usize::from(c.offer.task.kind());
            b[k] = b[k].saturating_add(1);
        }
        b
    }

    /// Contracts paid by faction `f` of `kind`, taken or not.
    #[must_use]
    pub fn count_by(&self, f: u8, kind: u8) -> u32 {
        let n = self
            .list
            .iter()
            .filter(|c| c.payer == Payer::Faction(f) && c.offer.task.kind() == kind);
        u32::try_from(n.count()).unwrap_or(u32::MAX)
    }

    /// Whether a delivery of `good` to `to` is on the board.
    #[must_use]
    pub fn delivery_open(&self, to: u16, good: u8) -> bool {
        self.list.iter().any(|c| {
            matches!(c.offer.task, Task::Deliver { to: t, good: g, .. } if t == to && g == good)
        })
    }

    /// A roll below `pct` (of 100).
    pub fn chance(&mut self, pct: u32) -> bool {
        self.rng.below(100) < u64::from(pct)
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.next_id));
        h.write_u64(self.list.len() as u64);
        for c in &self.list {
            c.hash_into(h);
        }
        for w in &self.wrecks {
            h.write_u64(u64::from(w.trader) << 32 | u64::from(w.crew));
            h.write_u64(u64::from(w.system) << 48 | u64::from(w.since) << 16);
            h.write_u64(u64::from(w.until) << 32 | u64::from(w.known));
            let contract = w.contract.map_or(0, |c| 1 << 32 | u64::from(c));
            let aboard = w.aboard.map_or(0, |a| 1 << 32 | u64::from(a));
            h.write_u64(contract);
            h.write_u64(aboard);
        }
        for f in &self.funds {
            h.write_u64(*f);
        }
        let s = &self.stats;
        for row in [s.posted, s.taken, s.done, s.failed, s.lapsed] {
            for n in row {
                h.write_u64(n);
            }
        }
        for n in [s.caught, s.paid, s.stranded, s.rescued] {
            h.write_u64(n);
        }
        self.rng.hash_into(h);
    }
}

/// The goods faction `id` bans, as a bitset by good index.
fn banned_goods(content: &Content, id: &str) -> u32 {
    let Some(f) = content.factions.get(id) else {
        return 0;
    };
    let goods: Vec<&String> = content.economy.goods.keys().collect();
    f.banned
        .iter()
        .filter_map(|b| goods.iter().position(|g| *g == b))
        .filter(|&g| g < 32)
        .fold(0, |bits, g| bits | 1 << g)
}

#[cfg(test)]
mod tests;
