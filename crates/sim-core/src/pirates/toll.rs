//! Tolls (DESIGN.md §7b, Draft 62; Draft 70): a clan whose pack stops a
//! trade ship may demand a toll instead of attacking. Paying buys a few
//! days' passage from that clan and nothing else; running after a demand is
//! a refusal and is remembered, and a clan refused often enough attacks
//! without asking until its grudge fades. Crews answer at once by the same
//! rule (`escape`); a commanded trader's demand waits for its answer, and
//! flying on without one counts as refusing (its escape then follows the
//! same rule as every crew's, until the player screens exist).

use serde::{Deserialize, Serialize};
use sim_ai::pirate::stop::{self, Choice, Stop};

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
    /// The system it was stopped at.
    pub system: u16,
    pub toll: u64,
    /// Its cargo's value at base prices.
    pub value: u64,
    /// Times it has refused this clan (as the clan still remembers).
    pub refusals: u32,
    /// Ships in the pack that stopped it.
    pub ships: u32,
    /// On refusing: the chance (%) of losing cargo, and the share (%) of
    /// each lot lost then, as its crew would answer.
    pub refuse_pct: u32,
    pub refuse_take_pct: u32,
}

impl Pirates {
    /// Clan `c`'s pack of `ships` stops trader `i`: a demand, or an attack
    /// if its temperament says so or the trader has refused it too often.
    pub(super) fn stop(
        &mut self,
        c: usize,
        ships: u32,
        (i, hour): (usize, u64),
        economy: &mut Economy,
        events: &mut Vec<EventKind>,
    ) {
        let trader = u32::try_from(i).unwrap_or(u32::MAX);
        let refusals = self.refusals(c, trader, economy.day);
        let asks = self.temper(c).map_or(0, |t| t.demand_pct);
        let asked = refusals < self.tuning.grudge_refusals && self.rng.below(100) < u64::from(asks);
        let value = cargo_value(economy, i);
        let waits = economy.traders[i].pilot == Pilot::Commands && self.demand.is_none();
        if asked && waits {
            self.demand_of(c, (i, ships), (value, refusals), economy, events);
            return;
        }
        let choice = self.crew_choice((i, ships), asked, value, economy);
        let toll = self.toll(value);
        self.settle_stop(c, (i, hour), (ships, asked, toll), choice, economy, events);
    }

    /// Leaves a demand waiting for commanded trader `i`'s answer.
    fn demand_of(
        &mut self,
        c: usize,
        (i, ships): (usize, u32),
        (value, refusals): (u64, u32),
        economy: &Economy,
        events: &mut Vec<EventKind>,
    ) {
        let refuse = self.crew_choice((i, ships), false, value, economy);
        let (refuse_pct, refuse_take_pct) = self.refusal_terms(refuse, ships, economy.fill_pct(i));
        let demand = Demand {
            cell: self.cells[c].id,
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            system: self.cells[c].system,
            toll: self.toll(value),
            value,
            refusals,
            ships,
            refuse_pct,
            refuse_take_pct,
        };
        events.push(EventKind::TollDemanded {
            cell: demand.cell,
            trader: demand.trader,
            system: demand.system,
            toll: demand.toll,
        });
        self.demand = Some(demand);
    }

    /// What trader `i`'s crew does when stopped by `ships` pirates (paying
    /// only open if `asked`).
    pub(super) fn crew_choice(
        &self,
        (i, ships): (usize, u32),
        asked: bool,
        value: u64,
        economy: &Economy,
    ) -> Choice {
        let s = Stop {
            asked,
            value,
            ships,
            fill_pct: economy.fill_pct(i),
            toll_pct: self.tuning.toll_pct,
            surrender_pct: self.tuning.raid_take_pct,
        };
        stop::choose(&self.tuning.escape, &s)
    }

    /// The chance (%) of losing cargo after `choice`, and the share lost.
    fn refusal_terms(&self, choice: Choice, ships: u32, fill_pct: u32) -> (u32, u32) {
        let e = &self.tuning.escape;
        let caught = |dump| 100 - stop::escape_pct(e, ships, fill_pct, dump).min(100);
        match choice {
            Choice::Pay | Choice::Surrender => (100, self.tuning.raid_take_pct),
            Choice::Run => (caught(0), e.fail_take_pct),
            Choice::DumpAndRun => (caught(e.dump_share_pct), e.fail_take_pct),
        }
    }

    /// Clan 0 stops trader `i` with a pack of `ships` and asks for a toll.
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
        self.stop(0, 2, (i, 0), economy, events);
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

    /// Carries out the answer to `demand`: paying, or refusing (the crew
    /// then answers the attack by the same rule as every crew).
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
        let choice = if pay {
            Choice::Pay
        } else {
            self.crew_choice((i, demand.ships), false, demand.value, economy)
        };
        let stop = (demand.ships, true, demand.toll);
        self.settle_stop(c, (i, hour), stop, choice, economy, events);
    }

    /// Takes the toll in credits, or in cargo from a trader that cannot
    /// afford it (fenced at the haven).
    pub(super) fn take_toll(&mut self, c: usize, i: usize, toll: u64, economy: &mut Economy) {
        let cell = &mut self.cells[c];
        let trader = &mut economy.traders[i];
        if trader.credits >= toll {
            trader.credits -= toll;
            cell.take(toll);
            return;
        }
        let taken = trader.lose_share(self.tuning.toll_pct);
        let value = fence(cell.haven, &taken, economy);
        cell.take(value * u64::from(self.tuning.fence_pct) / 100);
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

    pub(super) fn remember_refusal(&mut self, c: usize, trader: u32, today: u32) {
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
