//! Contracts as anyone reading a board sees them (DESIGN.md §6b). Clients
//! do not lie: the task, reward, bond and deadline are all on the board.
//! Who pays and the money set aside stay with the sim.

use serde::{Deserialize, Serialize};

/// What a contract asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    /// Bring `qty` of `good` to world `to` (in `to_system`).
    Deliver {
        good: u8,
        qty: u32,
        to: u16,
        to_system: u16,
    },
    /// Go to `system` (landing at `world`), then bring the news home.
    Scout { system: u16, world: u16 },
    /// Pick up the stranded crew of the wreck in `system` (landing at
    /// `world`) and bring it home.
    Rescue { system: u16, world: u16 },
    /// Get `qty` of `good`, banned there, into world `to` (in
    /// `to_system`), then come home to be paid.
    Smuggle {
        good: u8,
        qty: u32,
        to: u16,
        to_system: u16,
    },
}

impl Task {
    /// 0 delivery, 1 scouting, 2 rescue, 3 smuggling.
    #[must_use]
    pub fn kind(&self) -> u8 {
        match self {
            Self::Deliver { .. } => 0,
            Self::Scout { .. } => 1,
            Self::Rescue { .. } => 2,
            Self::Smuggle { .. } => 3,
        }
    }

    /// The good and units it needs carried, if any.
    #[must_use]
    pub fn cargo(&self) -> Option<(u8, u32)> {
        match *self {
            Self::Deliver { good, qty, .. } | Self::Smuggle { good, qty, .. } => Some((good, qty)),
            Self::Scout { .. } | Self::Rescue { .. } => None,
        }
    }
}

/// Kinds of contract.
pub const KINDS: usize = 4;

/// One contract on a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub id: u32,
    pub task: Task,
    /// The planet that posted it (accepted there; paid there unless it is
    /// a delivery, paid on delivery).
    pub at: u16,
    pub at_system: u16,
    pub reward: u64,
    /// Taken from the crew on accepting; back when done, lost on failing.
    pub bond: u64,
    pub posted: u32,
    /// The last day it can be done.
    pub deadline: u32,
}

/// A contract a crew has taken, and how far along it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub offer: Offer,
    /// The task is done and the crew is heading home to be paid.
    pub homeward: bool,
}
