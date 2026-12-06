//! Contracts as crews work them (DESIGN.md §6b), for every pilot alike: a
//! crew takes a contract at the planet that posted it, and each time it
//! docks the job moves on. A delivery is paid when the goods are handed
//! over; scouting, rescue and smuggling when the crew is home again. A
//! contract out of time fails (`break_contract`, bond lost); one no one
//! took lapses and its reward goes back to the payer.

use super::Economy;
use super::trader::{Pilot, Place};
use crate::contracts::{Contract, Payer, Taker, Task, Wreck};
use crate::event::EventKind;
use crate::factions::INDEPENDENT;

/// Why a crew could not take a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeError {
    /// It is not docked.
    NotDocked,
    /// No such contract on the board, or someone has taken it.
    Gone,
    /// It was posted at another planet.
    NotHere,
    /// It already has a contract or a hire.
    Busy,
    /// The planet will not deal with its crew (§5c).
    Refused,
    /// It cannot put up the bond.
    Bond,
}

impl Economy {
    /// Trader `i` takes contract `id` at the planet it is docked at.
    pub fn take(&mut self, i: usize, id: u32, hour: u64) -> Result<(), TakeError> {
        let Place::Docked { system, world, .. } = self.traders[i].place else {
            return Err(TakeError::NotDocked);
        };
        let c = self.contracts.get(id).ok_or(TakeError::Gone)?;
        self.check_take(i, c, world)?;
        let (bond, kind) = (c.offer.bond, c.offer.task.kind());
        let t = &mut self.traders[i];
        t.credits -= bond;
        t.job = Some(id);
        let taker = Taker {
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            crew: t.crew,
        };
        if let Some(c) = self.contracts.get_mut(id) {
            c.taker = Some(taker);
        }
        self.contracts.stats.taken[usize::from(kind)] += 1;
        self.events.push(EventKind::ContractTaken {
            id,
            trader: taker.trader,
            kind,
        });
        self.progress_job(i, (system, world), hour);
        Ok(())
    }

    fn check_take(&self, i: usize, c: &Contract, world: u16) -> Result<(), TakeError> {
        let t = &self.traders[i];
        if c.taker.is_some() {
            return Err(TakeError::Gone);
        }
        if c.offer.at != world {
            return Err(TakeError::NotHere);
        }
        if t.job.is_some() || t.hire.is_some() {
            return Err(TakeError::Busy);
        }
        if !self.deals_with(t.crew, world) {
            return Err(TakeError::Refused);
        }
        if t.credits < c.offer.bond {
            return Err(TakeError::Bond);
        }
        Ok(())
    }

    /// Whether world `w` gives contracts to `crew` (its tier is above the
    /// refusing tier, and it does not turn the crew away).
    pub(crate) fn deals_with(&self, crew: u32, w: u16) -> bool {
        let tier = i32::from(self.reputation.world_tier(crew, w));
        tier > self.contracts.tuning.board.refuse_tier && !self.reputation.refuses(crew, w)
    }

    /// Trader `i` is docked at planet `world` of `system`: its job moves on
    /// if it can, and is paid if done and home.
    pub(super) fn progress_job(&mut self, i: usize, (system, world): (u16, u16), hour: u64) {
        let Some(id) = self.traders[i].job else {
            return;
        };
        let Some(c) = self.contracts.get(id).copied() else {
            self.traders[i].job = None;
            return;
        };
        if !c.homeward && !self.work(i, &c, (system, world), hour) {
            return;
        }
        let home = self.contracts.get(id).is_some_and(|c| c.homeward);
        if home && world == c.offer.at {
            self.settle_home(i, id, hour);
        }
    }

    /// Does what contract `c` asks if trader `i` can here; false if the
    /// contract ended (delivered, or caught smuggling).
    fn work(&mut self, i: usize, c: &Contract, (system, world): (u16, u16), hour: u64) -> bool {
        let id = c.offer.id;
        match c.offer.task {
            Task::Deliver { good, qty, to, .. } if world == to && self.held(i, good) >= qty => {
                if !self.refuses(i, to) {
                    self.deliver(i, c, hour);
                    return false;
                }
            }
            Task::Smuggle { good, qty, to, .. } if world == to && self.held(i, good) >= qty => {
                return self.land_smuggled(i, c);
            }
            Task::Scout { system: s, .. } if s == system => self.homeward(id),
            Task::Rescue { system: s, .. } if s == system => {
                let wreck = self
                    .contracts
                    .wrecks
                    .iter_mut()
                    .find(|w| w.contract == Some(id));
                if let Some(w) = wreck.filter(|w| w.aboard.is_none()) {
                    w.aboard = Some(u32::try_from(i).unwrap_or(u32::MAX));
                    self.homeward(id);
                }
            }
            _ => {}
        }
        true
    }

    fn homeward(&mut self, id: u32) {
        if let Some(c) = self.contracts.get_mut(id) {
            c.homeward = true;
        }
    }

    /// Units of `good` in trader `i`'s hold.
    pub(crate) fn held(&self, i: usize, good: u8) -> u32 {
        self.traders[i]
            .hold
            .iter()
            .filter(|c| c.good == good)
            .map(|c| c.qty)
            .sum()
    }

    /// Hands a delivery over: sold into the world's stock at its price,
    /// the reward on top, and `aid` with the poster (several for a big one).
    fn deliver(&mut self, i: usize, c: &Contract, hour: u64) {
        let Task::Deliver { good, qty, to, .. } = c.offer.task else {
            return;
        };
        self.sell(i, to, good, qty, hour);
        let t = &self.contracts.tuning.delivery;
        let deeds = if c.big { t.big_deeds } else { 1 };
        for _ in 0..deeds {
            self.record(i, to, self.contracts.tags.aid);
        }
        self.pay(i, c.offer.id);
    }

    /// Smuggled goods reach world `to`: unless caught, the holder loses
    /// some of its hold there and the crew heads home; caught, the goods
    /// are taken, the world records it and the contract fails.
    fn land_smuggled(&mut self, i: usize, c: &Contract) -> bool {
        let Task::Smuggle { good, qty, to, .. } = c.offer.task else {
            return true;
        };
        let holder = self.reputation.owner(to);
        let k = usize::from(to);
        let patrolled = self.worlds[k]
            .forces
            .get(usize::from(holder))
            .is_some_and(|f| *f > 0);
        let s = &self.contracts.tuning.smuggle;
        let (pct, cut) = (
            if patrolled {
                s.caught_pct
            } else {
                s.caught_unpatrolled_pct
            },
            u16::try_from(s.influence).unwrap_or(u16::MAX),
        );
        self.traders[i].unload(good, qty);
        let tag = self.contracts.tags.smuggle;
        if self.contracts.chance(pct) {
            self.record(i, to, tag);
            self.contracts.stats.caught += 1;
            self.fail(c.offer.id, false, true);
            return false;
        }
        if let Some(v) = self.worlds[k].influence.get_mut(usize::from(holder)) {
            *v = v.saturating_sub(cut);
        }
        let t = &mut self.traders[i];
        self.reputation.align(&mut t.alignment, tag);
        self.homeward(c.offer.id);
        true
    }

    /// Trader `i` is home with contract `id` done: paid, and the poster
    /// records the deed; a rescued crew starts over here.
    fn settle_home(&mut self, i: usize, id: u32, hour: u64) {
        let Some(c) = self.contracts.get(id).copied() else {
            return;
        };
        let tags = self.contracts.tags;
        let tag = match c.offer.task {
            Task::Scout { .. } => tags.explore,
            Task::Rescue { .. } => tags.rescue,
            Task::Deliver { .. } | Task::Smuggle { .. } => tags.aid,
        };
        self.record(i, c.offer.at, tag);
        if matches!(c.offer.task, Task::Rescue { .. }) {
            self.bring_home(i, &c, hour);
        }
        self.pay(i, id);
    }

    /// The stranded crew trader `i` carried home starts over at the
    /// planet that posted its rescue, with what it had (§10b).
    fn bring_home(&mut self, i: usize, c: &Contract, hour: u64) {
        let by = u32::try_from(i).unwrap_or(u32::MAX);
        let id = c.offer.id;
        let found = self
            .contracts
            .wrecks
            .iter()
            .position(|w| w.contract == Some(id) && w.aboard == Some(by));
        let Some(k) = found else {
            return;
        };
        let w = self.contracts.wrecks.remove(k);
        self.restart_kept(&w, (c.offer.at_system, c.offer.at), hour);
        self.contracts.stats.rescued += 1;
        self.events.push(EventKind::CrewRescued {
            trader: w.trader,
            by,
        });
    }

    /// A rescued crew starts over in its slot at planet `world` of
    /// `system`, keeping its credits, charts, memory and standing.
    fn restart_kept(&mut self, w: &Wreck, (system, world): (u16, u16), hour: u64) {
        let dock = u64::from(self.trading.dock_hours);
        let Some(t) = self.traders.get_mut(w.trader as usize) else {
            return;
        };
        if !matches!(t.place, Place::Lost { .. }) || t.crew != w.crew {
            return;
        }
        t.hold.clear();
        t.hire = None;
        t.job = None;
        t.chart.add(system);
        t.place = Place::Docked {
            system,
            world,
            until: hour + dock,
        };
    }

    /// Pays trader `i` contract `id`'s reward and its bond back, and takes
    /// the contract off the board.
    fn pay(&mut self, i: usize, id: u32) {
        let Some(c) = self.contracts.remove(id) else {
            return;
        };
        let t = &mut self.traders[i];
        t.credits += c.offer.reward + c.offer.bond;
        t.job = None;
        let kind = c.offer.task.kind();
        let s = &mut self.contracts.stats;
        s.done[usize::from(kind)] += 1;
        s.paid += c.offer.reward;
        self.events.push(EventKind::ContractDone {
            id,
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            kind,
        });
    }

    /// Contract `id` fails: the reward and any bond go to the payer; if
    /// `deed`, its crew broke it (a `break_contract` deed where it was
    /// posted).
    pub(crate) fn fail(&mut self, id: u32, deed: bool, caught: bool) {
        let Some(c) = self.contracts.remove(id) else {
            return;
        };
        self.refund(c.payer, c.offer.reward + c.offer.bond);
        let kind = c.offer.task.kind();
        self.contracts.stats.failed[usize::from(kind)] += 1;
        let Some(tk) = c.taker else {
            return;
        };
        let k = tk.trader as usize;
        let same = self.traders.get(k).is_some_and(|t| t.crew == tk.crew);
        if same && self.traders[k].job == Some(id) {
            self.traders[k].job = None;
        }
        if deed {
            let tag = self.contracts.tags.break_contract;
            self.reputation.deed(tk.crew, tag, c.offer.at, self.day);
            if same {
                self.reputation.align(&mut self.traders[k].alignment, tag);
            }
        }
        self.events.push(EventKind::ContractFailed {
            id,
            trader: tk.trader,
            kind,
            caught,
        });
    }

    /// Credits back to a contract's payer: into a world's purse at once,
    /// or queued for the sim to return to a faction's treasury.
    pub(crate) fn refund(&mut self, payer: Payer, credits: u64) {
        match payer {
            Payer::World(w) => {
                if let Some(world) = self.worlds.get_mut(usize::from(w)) {
                    world.purse += credits;
                }
            }
            Payer::Faction(f) => self.refunds.push((f, credits)),
        }
    }

    /// Whether trader `i` keeps lot `good` rather than selling it at
    /// `world`: it is cargo for its contract, bound elsewhere.
    pub(super) fn keeps(&self, i: usize, world: u16, good: u8) -> bool {
        let job = self.traders[i].job.and_then(|id| self.contracts.get(id));
        job.is_some_and(|c| match c.offer.task {
            Task::Deliver { good: g, to, .. } | Task::Smuggle { good: g, to, .. } => {
                g == good && to != world
            }
            Task::Scout { .. } | Task::Rescue { .. } => false,
        })
    }

    /// The day's review of every contract: lapsed ones go back to their
    /// payers, ones out of time fail, ones whose crew was lost fail without
    /// a deed (no one is left to blame), and stranded crews no one reached
    /// are lost.
    pub(crate) fn contracts_daily(&mut self) {
        let today = self.day;
        let ids: Vec<u32> = self.contracts.list.iter().map(|c| c.offer.id).collect();
        for id in ids {
            self.review(id, today);
        }
        let wrecks = &mut self.contracts.wrecks;
        wrecks.retain(|w| w.aboard.is_some() || w.until >= today);
    }

    fn review(&mut self, id: u32, today: u32) {
        let Some(c) = self.contracts.get(id).copied() else {
            return;
        };
        let Some(tk) = c.taker else {
            if self.lapsed(&c, today) {
                self.lapse(id);
            }
            return;
        };
        let t = self.traders.get(tk.trader as usize);
        let working = t.is_some_and(|t| t.job == Some(id) && t.crew == tk.crew);
        if !working {
            self.fail(id, false, false);
        } else if c.offer.deadline < today {
            self.fail(id, true, false);
        } else if !c.homeward && self.wreck_gone(&c, today) {
            self.withdraw_taken(id);
        }
    }

    /// Whether untaken contract `c` is no longer worth posting: out of
    /// time, the shortage it was for is over, or its stranded crew is gone.
    fn lapsed(&self, c: &Contract, today: u32) -> bool {
        if c.offer.deadline < today || self.wreck_gone(c, today) {
            return true;
        }
        match c.offer.task {
            Task::Deliver { good, to, .. } if !c.big => {
                self.shortages(usize::from(to)) >> good & 1 == 0
            }
            _ => false,
        }
    }

    /// Whether a rescue's stranded crew has run out of time.
    fn wreck_gone(&self, c: &Contract, today: u32) -> bool {
        if !matches!(c.offer.task, Task::Rescue { .. }) {
            return false;
        }
        let id = c.offer.id;
        let wreck = self
            .contracts
            .wrecks
            .iter()
            .find(|w| w.contract == Some(id));
        wreck.is_none_or(|w| w.aboard.is_none() && w.until < today)
    }

    /// An untaken contract lapses: its reward goes back.
    fn lapse(&mut self, id: u32) {
        if let Some(c) = self.contracts.remove(id) {
            self.refund(c.payer, c.offer.reward);
            self.contracts.stats.lapsed[usize::from(c.offer.task.kind())] += 1;
        }
    }

    /// A taken contract that can no longer be done through no fault of its
    /// crew is taken down: bond back to the crew, reward to the payer.
    fn withdraw_taken(&mut self, id: u32) {
        let Some(c) = self.contracts.remove(id) else {
            return;
        };
        self.refund(c.payer, c.offer.reward);
        self.contracts.stats.lapsed[usize::from(c.offer.task.kind())] += 1;
        if let Some(tk) = c.taker
            && let Some(t) = self.traders.get_mut(tk.trader as usize)
        {
            t.credits += c.offer.bond;
            t.job = None;
        }
    }

    /// Trader `i`'s ship is lost (DESIGN.md §7b): any crew it was carrying
    /// home is lost with it, and a planner's own crew may be left stranded
    /// in the wreck for a rescue (true if it is).
    pub(super) fn wreck(&mut self, i: usize, system: u16) -> bool {
        let by = u32::try_from(i).unwrap_or(u32::MAX);
        self.contracts.wrecks.retain(|w| w.aboard != Some(by));
        let t = &self.traders[i];
        if t.pilot != Pilot::Planner {
            return false;
        }
        let r = self.contracts.tuning.rescue;
        if !self.contracts.chance(r.stranded_pct) {
            return false;
        }
        let wreck = Wreck {
            trader: by,
            crew: t.crew,
            system,
            since: self.day,
            until: self.day + r.stranded_days,
            known: 0,
            contract: None,
            aboard: None,
        };
        self.contracts.wrecks.push(wreck);
        self.contracts.stats.stranded += 1;
        true
    }

    /// The day's local deliveries: each world short of a good it needs
    /// posts for it, paid by its holder from `budgets` (by faction, what
    /// each may spend on contracts; spending comes off) or, independent,
    /// from its purse.
    pub(crate) fn post_deliveries(&mut self, budgets: &mut [u64]) {
        for w in 0..self.worlds.len() {
            let Ok(w) = u16::try_from(w) else {
                break;
            };
            let wanted = self.shortages(usize::from(w)) & self.worlds[usize::from(w)].needed;
            for g in (0..32u8).filter(|g| wanted >> g & 1 == 1) {
                if self.contracts.count_at(w, false, None) >= self.contracts.tuning.board.local_max
                {
                    break;
                }
                if !self.contracts.delivery_open(w, g) {
                    self.post_delivery(w, g, budgets);
                }
            }
        }
    }

    fn post_delivery(&mut self, w: u16, g: u8, budgets: &mut [u64]) {
        let d = self.contracts.tuning.delivery;
        let world = &self.worlds[usize::from(w)];
        let lacks = world
            .target(usize::from(g))
            .saturating_sub(world.stock[usize::from(g)]);
        let qty = u32::try_from(lacks.min(u64::from(d.max_units))).unwrap_or(0);
        if qty == 0 {
            return;
        }
        let hungry = world.fed_pct < self.production.met_for_decline_pct;
        let pct = if hungry {
            d.hungry_premium_pct
        } else {
            d.premium_pct
        };
        let base = u64::from(self.bases[usize::from(g)]);
        let reward = base * u64::from(qty) * u64::from(pct) / 100;
        let holder = self.reputation.owner(w);
        let Some(payer) = self.set_aside(holder, w, reward, budgets) else {
            return;
        };
        let to_system = self.world_system[usize::from(w)];
        let task = Task::Deliver {
            good: g,
            qty,
            to: w,
            to_system,
        };
        let offer = self.offer(task, (w, to_system), (reward, 0), d.days);
        self.contracts.post(offer, payer, false);
    }

    /// Sets `reward` aside from world `w`'s holder (from `budgets`) or, if
    /// independent, its purse; the payer, if it can afford it.
    fn set_aside(&mut self, holder: u8, w: u16, reward: u64, budgets: &mut [u64]) -> Option<Payer> {
        if holder == INDEPENDENT {
            let purse = &mut self.worlds[usize::from(w)].purse;
            *purse = purse.checked_sub(reward)?;
            return Some(Payer::World(w));
        }
        let budget = budgets.get_mut(usize::from(holder))?;
        *budget = budget.checked_sub(reward)?;
        Some(Payer::Faction(holder))
    }

    /// A new offer for `task` posted at `at` (world, system) today.
    pub(crate) fn offer(
        &self,
        task: Task,
        (at, at_system): (u16, u16),
        (reward, bond): (u64, u64),
        days: u32,
    ) -> crate::contracts::Offer {
        crate::contracts::Offer {
            id: 0,
            task,
            at,
            at_system,
            reward,
            bond,
            posted: self.day,
            deadline: self.day + days,
        }
    }
}

#[cfg(test)]
mod tests;
