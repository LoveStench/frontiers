//! Hired freighters (DESIGN.md §7b Merchants): a trader a faction has hired
//! to take one good from a market to another faction's yard. It is the same
//! ship flying the same lanes as before (raided, tolled and charted like
//! any other); the hire only decides its next runs. At the yard it waits
//! while an enemy fleet blockades the system. The profit goes to the
//! faction, less the freighter's fee.

use serde::{Deserialize, Serialize};
use sim_ai::supply::Run;

use super::Economy;
use super::trader::{LocalMarket, Pilot, Place, Plan, Trader};
use crate::hash::StateHasher;

/// A trader's hire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hire {
    /// The faction that hired it, and the one it supplies.
    pub by: u8,
    pub to: u8,
    pub good: u8,
    pub source: u16,
    pub yard: u16,
    pub until_day: u32,
    /// % of the profit the faction takes.
    pub share_pct: u32,
    /// An enemy fleet sits at the yard's system (it cannot unload).
    pub blocked: bool,
}

impl Hire {
    pub fn hash_into(&self, h: &mut StateHasher) {
        let who = u64::from(self.by) << 16 | u64::from(self.to) << 8 | u64::from(self.good);
        h.write_u64(who << 1 | u64::from(self.blocked));
        h.write_u64(u64::from(self.source) << 48 | u64::from(self.yard) << 32);
        h.write_u64(u64::from(self.until_day) << 32 | u64::from(self.share_pct));
    }
}

/// A hired freighter sold its goods at the yard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivery {
    pub by: u8,
    pub to: u8,
    pub good: u8,
    pub qty: u32,
    /// The faction's share of the profit.
    pub profit: u64,
}

/// Where hired trader `t` goes next from planet `at`, seeing only the local
/// markets; `None` if the hire cannot go on (nothing left to buy).
pub(super) fn next_run(
    t: &Trader,
    hire: &Hire,
    (at, capacity): (u16, u32),
    local: &[LocalMarket],
    system_of: &[u16],
) -> Option<Plan> {
    let system = |w: u16| system_of.get(usize::from(w)).copied();
    if t.hold.iter().any(|c| c.good == hire.good) {
        if at == hire.yard {
            return Some(Plan::Wait);
        }
        return Some(Plan::Carry {
            sell_at: hire.yard,
            system: system(hire.yard)?,
        });
    }
    if at != hire.source {
        return Some(Plan::Fetch {
            world: hire.source,
            system: system(hire.source)?,
        });
    }
    let here = local.iter().find(|m| m.world == at)?;
    let g = usize::from(hire.good);
    let spare = here.stock.get(g)?.saturating_sub(*here.target.get(g)?);
    (spare > 0).then_some(Plan::Buy {
        world: at,
        good: hire.good,
        qty: capacity,
        sell_at: hire.yard,
        system: system(hire.yard)?,
    })
}

impl Economy {
    /// The first freighter free for hire at `system`: a docked planner with
    /// an empty hold that can carry any good.
    #[must_use]
    pub fn free_freighter(&self, system: u16) -> Option<usize> {
        self.traders.iter().position(|t| {
            let here = matches!(t.place, Place::Docked { system: s, .. } if s == system);
            let free = t.hire.is_none() && t.hold.is_empty() && !t.bulk;
            t.pilot == Pilot::Planner && here && free
        })
    }

    /// Most units one such freighter carries.
    #[must_use]
    pub fn freighter_capacity(&self) -> u32 {
        self.trading.capacity
    }

    /// Hires trader `i` for `run`, until `until_day`.
    pub fn hire(
        &mut self,
        i: usize,
        (by, to): (u8, u8),
        run: Run,
        (until_day, share_pct): (u32, u32),
    ) {
        self.traders[i].hire = Some(Hire {
            by,
            to,
            good: run.good,
            source: run.source,
            yard: run.yard,
            until_day,
            share_pct,
            blocked: false,
        });
    }

    /// Ends trader `i`'s hire. One waiting at the yard sells there.
    pub fn release(&mut self, i: usize, hour: u64) {
        let Some(hire) = self.traders[i].hire.take() else {
            return;
        };
        if let Place::Docked { world, .. } = self.traders[i].place
            && world == hire.yard
        {
            self.sell_all(i, world, hour);
        }
    }

    /// A hired trader waiting at its yard unloads if it can; if the yard no
    /// longer buys the good, the hire is over.
    pub(super) fn unload_hire(&mut self, i: usize, hour: u64) {
        let Some(hire) = self.traders[i].hire else {
            return;
        };
        let at_yard =
            matches!(self.traders[i].place, Place::Docked { world, .. } if world == hire.yard);
        if at_yard && !hire.blocked {
            self.sell_all(i, hire.yard, hour);
            self.traders[i].hire = None;
        }
    }

    /// Whether trader `i` may not unload at `world`: its hire is there and
    /// blockaded.
    pub(super) fn blockaded(&self, i: usize, world: u16) -> bool {
        let hire = self.traders[i].hire;
        hire.is_some_and(|h| h.blocked && h.yard == world)
    }

    /// Trader `i` sold `qty` of `good` (bought at `paid` each) at `world`
    /// for `earned`: if that was its hire, the faction gets its share and
    /// the hire is done.
    pub(super) fn settle_hire(
        &mut self,
        i: usize,
        (world, good): (u16, u8),
        (qty, paid, earned): (u32, u32, u64),
    ) {
        let t = &mut self.traders[i];
        let Some(hire) = t.hire.filter(|h| h.yard == world && h.good == good) else {
            return;
        };
        t.hire = None;
        let made = earned.saturating_sub(u64::from(qty) * u64::from(paid));
        let profit = (made * u64::from(hire.share_pct) / 100).min(t.credits);
        t.credits -= profit;
        self.deliveries.push(Delivery {
            by: hire.by,
            to: hire.to,
            good,
            qty,
            profit,
        });
    }
}

#[cfg(test)]
mod tests;
