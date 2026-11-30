//! Tolls (DESIGN.md §7b, Draft 62): a clan that stops a trade ship may
//! demand a toll instead of attacking. Paying buys passage and nothing
//! else; refusing means an attack and is remembered, and a clan refused
//! often enough attacks without asking until its grudge fades. NPC traders
//! answer at once; a commanded trader's demand waits for its answer, and
//! flying on without one counts as refusing.

use serde::{Deserialize, Serialize};
use sim_ai::pirate::{self, Terms};

use super::{Pirates, Refusal, fence};
use crate::economy::Economy;
use crate::economy::trader::Pilot;
use crate::event::EventKind;

/// A toll demanded of a commanded trader, waiting for its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demand {
    /// The clan, by id.
    pub cell: u16,
    pub trader: u32,
    /// The system it was leaving.
    pub system: u16,
    pub toll: u64,
    /// Its cargo's value at base prices.
    pub value: u64,
    /// Times it has refused this clan (as the clan still remembers).
    pub refusals: u32,
}

impl Pirates {
    /// Clan `c` stops trader `i`: a demand, or an attack if its temperament
    /// says so or the trader has refused it too often.
    pub(super) fn stop(
        &mut self,
        c: usize,
        (i, hour): (usize, u64),
        economy: &mut Economy,
        events: &mut Vec<EventKind>,
    ) {
        let trader = u32::try_from(i).unwrap_or(u32::MAX);
        let refusals = self.refusals(c, trader, economy.day);
        let asks = self.temper(c).map_or(0, |t| t.demand_pct);
        let demands = refusals < self.tuning.grudge_refusals
            && self.rng.below(100) < u64::from(asks)
            && self.demand.is_none();
        if !demands {
            self.attack(c, (i, hour), economy, events);
            return;
        }
        let value = cargo_value(economy, i);
        let demand = Demand {
            cell: self.cells[c].id,
            trader,
            system: self.cells[c].system,
            toll: self.toll(value),
            value,
            refusals,
        };
        if economy.traders[i].pilot == Pilot::Commands {
            events.push(EventKind::TollDemanded {
                cell: demand.cell,
                trader,
                system: demand.system,
                toll: demand.toll,
            });
            self.demand = Some(demand);
            return;
        }
        let terms = Terms {
            toll: demand.toll,
            value,
            raid_pct: self.tuning.refuse_raid_pct,
            take_pct: self.tuning.raid_take_pct,
        };
        self.settle_demand(demand, pirate::pays(&terms), (economy, hour), events);
    }

    /// Clan 0 stops trader `i` and asks for a toll.
    #[cfg(test)]
    pub(crate) fn ask_for_tests(
        &mut self,
        i: usize,
        economy: &mut Economy,
        events: &mut Vec<EventKind>,
    ) {
        for t in &mut self.tuning.tempers {
            t.demand_pct = 100;
        }
        self.stop(0, (i, 0), economy, events);
    }

    /// The toll for cargo worth `value`.
    #[must_use]
    pub fn toll(&self, value: u64) -> u64 {
        (value * u64::from(self.tuning.toll_pct) / 100).max(1)
    }

    /// The commanded trader's answer to the waiting demand; false if there
    /// is none.
    pub fn answer(
        &mut self,
        pay: bool,
        (economy, hour): (&mut Economy, u64),
        events: &mut Vec<EventKind>,
    ) -> bool {
        let Some(demand) = self.demand.take() else {
            return false;
        };
        self.settle_demand(demand, pay, (economy, hour), events);
        true
    }

    /// A demand still unanswered when the next hour comes has been refused.
    pub(super) fn refuse_unanswered(
        &mut self,
        economy: &mut Economy,
        hour: u64,
        events: &mut Vec<EventKind>,
    ) {
        self.answer(false, (economy, hour), events);
    }

    /// Carries out the answer to `demand`.
    fn settle_demand(
        &mut self,
        demand: Demand,
        pay: bool,
        (economy, hour): (&mut Economy, u64),
        events: &mut Vec<EventKind>,
    ) {
        let i = usize::try_from(demand.trader).unwrap_or(usize::MAX);
        // The clan may be gone by the time an answer comes.
        let Some(c) = self.cells.iter().position(|c| c.id == demand.cell) else {
            return;
        };
        if pay {
            self.take_toll(c, i, demand.toll, economy);
            events.push(EventKind::TollPaid {
                cell: demand.cell,
                trader: demand.trader,
                toll: demand.toll,
            });
            return;
        }
        self.remember_refusal(c, demand.trader, economy.day);
        events.push(EventKind::TollRefused {
            cell: demand.cell,
            trader: demand.trader,
        });
        self.attack(c, (i, hour), economy, events);
    }

    /// Takes the toll in credits, or in cargo from a trader that cannot
    /// afford it (fenced at the haven).
    fn take_toll(&mut self, c: usize, i: usize, toll: u64, economy: &mut Economy) {
        let cell = &mut self.cells[c];
        let trader = &mut economy.traders[i];
        if trader.credits >= toll {
            trader.credits -= toll;
            cell.credits += toll;
            return;
        }
        let taken = trader.lose_share(self.tuning.toll_pct);
        let value = fence(cell.haven, &taken, economy);
        cell.credits += value * u64::from(self.tuning.fence_pct) / 100;
    }

    /// How many refusals by `trader` clan `c` still holds against it: one
    /// is forgotten every `grudge_fade_days`.
    #[must_use]
    pub fn refusals(&self, c: usize, trader: u32, today: u32) -> u32 {
        let fade = self.tuning.grudge_fade_days.max(1);
        self.cells[c]
            .refusals
            .iter()
            .find(|r| r.trader == trader)
            .map_or(0, |r| {
                r.count.saturating_sub(today.saturating_sub(r.last) / fade)
            })
    }

    fn remember_refusal(&mut self, c: usize, trader: u32, today: u32) {
        let count = self.refusals(c, trader, today) + 1;
        let list = &mut self.cells[c].refusals;
        list.retain(|r| r.trader != trader);
        list.push(Refusal {
            trader,
            count,
            last: today,
        });
    }
}

/// What trader `i`'s cargo is worth at base prices (public).
fn cargo_value(economy: &Economy, i: usize) -> u64 {
    economy.traders[i]
        .hold
        .iter()
        .map(|c| {
            let base = economy.bases().get(usize::from(c.good)).copied();
            u64::from(c.qty) * u64::from(base.unwrap_or(0))
        })
        .sum()
}
