//! The day's contracts (DESIGN.md §6b): boards are reviewed, then posted
//! to from real state. Worlds post deliveries for their own shortages;
//! each faction posts big deliveries, scouting and smuggling at its hub,
//! chosen from its beliefs (`sim_ai::posting`). Factions pay from what
//! their treasuries hold above the reserve; rewards of contracts no one
//! did come back to them.

use sim_ai::posting::{self, Poster};

use super::Sim;
use crate::contracts::{Payer, Task};

/// What a faction chose to post today: a big delivery (world, good,
/// units), a scouting job (system, world) and a smuggling job (world,
/// good).
type Picks = (
    Option<(u16, u8, u32)>,
    Option<(u16, u16)>,
    Option<(u16, u8)>,
);

impl Sim {
    /// Reviews every board, then posts the day's contracts: the hubs' few
    /// first, then local deliveries from what is left of each fund.
    pub(super) fn contracts_day(&mut self) {
        self.economy.contracts_daily();
        self.fill_funds();
        let mut budgets = self.contract_budgets();
        let before = budgets.clone();
        for f in 0..self.factions.len() {
            self.post_for(f, &mut budgets);
        }
        self.economy.post_deliveries(&mut budgets);
        self.post_rescues(&mut budgets);
        for (f, (was, left)) in before.iter().zip(&budgets).enumerate() {
            let spent = was - left;
            if let Some(faction) = self.factions.get_mut(f) {
                faction.treasury = faction.treasury.saturating_sub(spent);
            }
            if let Some(fund) = self.economy.contracts.funds.get_mut(f) {
                *fund = fund.saturating_sub(spent);
            }
        }
        self.return_refunds();
    }

    /// Faction `f` posts at its hub's port, if it still holds it.
    fn post_for(&mut self, f: usize, budgets: &mut [u64]) {
        let Ok(me) = u8::try_from(f) else {
            return;
        };
        let hub = self.factions[f].hub;
        let port = self.economy.port(hub);
        if self.control.get(usize::from(port)) != Some(&me) {
            return;
        }
        let (big, scout, smuggle) = self.picks(f, port);
        let t = self.economy.contracts.tuning;
        let at = (port, hub);
        if let Some((to, good, lacks)) = big {
            let qty = lacks.min(t.delivery.max_units);
            let reward = self.value(good, qty, t.delivery.premium_pct);
            let bond = reward * u64::from(t.delivery.bond_pct) / 100;
            let task = self.cargo_task(good, qty, to, false);
            self.post_paid((me, at), task, (reward, bond), budgets);
        }
        if let Some((system, world)) = scout {
            let reward = u64::from(t.scout.reward);
            self.post_paid(
                (me, at),
                Task::Scout { system, world },
                (reward, 0),
                budgets,
            );
        }
        if let Some((to, good)) = smuggle {
            let qty = t.smuggle.units;
            let reward = self.value(good, qty, t.smuggle.reward_pct);
            let task = self.cargo_task(good, qty, to, true);
            self.post_paid((me, at), task, (reward, 0), budgets);
        }
    }

    /// What faction `f` (whose hub's port is `port`) chooses to post
    /// today, from its beliefs, within its open-contract limits.
    fn picks(&self, f: usize, port: u16) -> Picks {
        let e = &self.economy;
        let c = &e.contracts;
        let t = c.tuning;
        let faction = &self.factions[f];
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let p = Poster {
            me,
            hub: faction.hub,
            beliefs: &faction.beliefs,
            affinity: &faction.affinity,
            banned: &c.banned,
            control: self.faction_tuning.influence.control,
            routes: e.routes(),
            world_system: e.world_systems(),
            day: e.day,
        };
        let open = |w: u16, g: u8| c.delivery_open(w, g);
        let big = (c.count_at(port, true, Some(0)) < t.board.big_max)
            .then(|| posting::big_delivery(&p, &open))
            .flatten();
        let scout = (c.count_by(me, 1) < t.scout.per_faction)
            .then(|| posting::scout_target(&p, t.scout.stale_days))
            .flatten();
        let smuggle = (c.count_by(me, 3) < t.smuggle.per_faction)
            .then(|| posting::smuggle_target(&p))
            .flatten();
        (big, scout, smuggle)
    }

    /// `pct` % of `qty` units of `good` at its base price.
    fn value(&self, good: u8, qty: u32, pct: u32) -> u64 {
        let base = self.economy.bases().get(usize::from(good)).copied();
        u64::from(base.unwrap_or(0)) * u64::from(qty) * u64::from(pct) / 100
    }

    /// Carrying `qty` of `good` to world `to`: smuggled or delivered.
    fn cargo_task(&self, good: u8, qty: u32, to: u16, smuggle: bool) -> Task {
        let to_system = self.economy.world_system(usize::from(to));
        if smuggle {
            Task::Smuggle {
                good,
                qty,
                to,
                to_system,
            }
        } else {
            Task::Deliver {
                good,
                qty,
                to,
                to_system,
            }
        }
    }

    /// Faction `me` posts `task` at its hub's port `at` (world, system) if
    /// its budget covers the reward, which is set aside.
    fn post_paid(
        &mut self,
        (me, at): (u8, (u16, u16)),
        task: Task,
        (reward, bond): (u64, u64),
        budgets: &mut [u64],
    ) {
        let Some(budget) = budgets.get_mut(usize::from(me)) else {
            return;
        };
        if reward == 0 || *budget < reward {
            return;
        }
        *budget -= reward;
        let t = &self.economy.contracts.tuning;
        let days = match task {
            Task::Deliver { .. } => t.delivery.big_days,
            Task::Scout { .. } => t.scout.days,
            Task::Rescue { .. } => t.rescue.stranded_days,
            Task::Smuggle { .. } => t.smuggle.days,
        };
        let big = matches!(task, Task::Deliver { .. });
        let offer = self.economy.offer(task, at, (reward, bond), days);
        self.economy.contracts.post(offer, Payer::Faction(me), big);
    }

    /// News of stranded crews reaches faction hubs: a ship docking at a hub
    /// carrying a sighting of the wreck's system taken since the wreck
    /// (it passed by), or a wreck in the hub's own system.
    pub(super) fn hear_of_wrecks(&mut self, i: usize, system: u16) {
        let e = &mut self.economy;
        let memory = &e.traders[i].memory;
        for (f, faction) in self.factions.iter().enumerate() {
            if faction.hub != system || f >= 32 {
                continue;
            }
            for w in &mut e.contracts.wrecks {
                let seen = w.system == system
                    || memory
                        .iter()
                        .any(|s| s.system == w.system && s.day >= w.since);
                if seen {
                    w.known |= 1 << f;
                }
            }
        }
    }

    /// Each stranded crew a faction has heard of and that no rescue is
    /// posted for: the nearest such faction that values rescue posts one
    /// at its hub, lasting as long as the crew does.
    fn post_rescues(&mut self, budgets: &mut [u64]) {
        let tag = self.economy.contracts.tags.rescue;
        for k in 0..self.economy.contracts.wrecks.len() {
            let w = self.economy.contracts.wrecks[k];
            if w.contract.is_some() || w.aboard.is_some() {
                continue;
            }
            let Some(f) = self.rescuer(&w, tag) else {
                continue;
            };
            let hub = self.factions[usize::from(f)].hub;
            let at = (self.economy.port(hub), hub);
            let task = Task::Rescue {
                system: w.system,
                world: self.economy.port(w.system),
            };
            let reward = u64::from(self.economy.contracts.tuning.rescue.reward);
            let before = self.economy.contracts.list.len();
            self.post_paid((f, at), task, (reward, 0), budgets);
            if self.economy.contracts.list.len() > before
                && let Some(c) = self.economy.contracts.list.last_mut()
            {
                c.offer.deadline = w.until;
                self.economy.contracts.wrecks[k].contract = Some(c.offer.id);
            }
        }
    }

    /// The faction nearest wreck `w` that has heard of it, values rescue
    /// (deed tag `tag`) and still holds its hub's port.
    fn rescuer(&self, w: &crate::contracts::Wreck, tag: u8) -> Option<u8> {
        let routes = self.economy.routes();
        let mut best: Option<(u32, u8)> = None;
        for (f, faction) in self.factions.iter().enumerate() {
            let Ok(me) = u8::try_from(f) else {
                break;
            };
            let port = self.economy.port(faction.hub);
            let holds = self.control.get(usize::from(port)) == Some(&me);
            let cares = self.economy.reputation.weight(me, tag) > 0;
            let heard = f < 32 && w.known >> f & 1 == 1;
            let hours = routes.hours(faction.hub, w.system);
            if holds && cares && heard && best.is_none_or(|(b, _)| hours < b) {
                best = Some((hours, me));
            }
        }
        best.map(|(_, f)| f)
    }

    /// Each faction's contract fund takes `levy_pct` % of its daily levy,
    /// up to `fund_days` of it.
    fn fill_funds(&mut self) {
        let b = self.economy.contracts.tuning.board;
        for i in 0..self.factions.len() {
            let levy = self.accounts(i).0;
            let funds = &mut self.economy.contracts.funds;
            if funds.len() <= i {
                funds.resize(i + 1, 0);
            }
            let cap = levy * u64::from(b.fund_days);
            funds[i] = (funds[i] + levy * u64::from(b.levy_pct) / 100).min(cap);
        }
    }

    /// What each faction may set aside for contracts today: its contract
    /// fund, as far as its treasury above its reserve (x `reserve_pct` %)
    /// covers it.
    fn contract_budgets(&self) -> Vec<u64> {
        let pct = u64::from(self.economy.contracts.tuning.board.reserve_pct);
        let funds = &self.economy.contracts.funds;
        (0..self.factions.len())
            .map(|i| {
                let f = &self.factions[i];
                let spare = f.treasury.saturating_sub(f.reserve * pct / 100);
                spare.min(funds.get(i).copied().unwrap_or(0))
            })
            .collect()
    }

    /// Rewards and bonds of contracts that lapsed or failed go back to the
    /// factions that posted them.
    pub(super) fn return_refunds(&mut self) {
        for (f, credits) in std::mem::take(&mut self.economy.refunds) {
            if let Some(faction) = self.factions.get_mut(usize::from(f)) {
                faction.treasury += credits;
            }
        }
    }
}

#[cfg(test)]
mod tests;
