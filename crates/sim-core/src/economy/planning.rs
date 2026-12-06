//! Phases 2 and 3 of the strategic hour (DESIGN.md §5b-3, §16 item 1):
//! every planner-piloted trader due to plan works out its plan against the
//! state at the start of the phase, then the plans are carried out in
//! trader order. Working a plan out reads shared state and changes only the
//! trader's own RNG stream, so plans can be made on several threads with
//! results identical to making them one by one (deterministic parallelism
//! with an ordered reduction).

use std::sync::OnceLock;

use sim_ai::contract;
use sim_data::economy::{MarketTuning, TraderTuning};

use crate::contracts::{Contracts, Offer};
use crate::reputation::Reputation;

use super::hire;
use super::routes::Routes;
use super::trader::{Outlook, Pilot, Place, Plan, Trader};
use super::world::WorldEconomy;
use super::{Economy, local_markets};

/// Most threads the planning pool uses. It takes at most half the cores, so
/// at fast-forward the front end's main and render threads keep theirs
/// (with every core but one, frames stalled on a 6-core machine).
const MAX_THREADS: usize = 4;

impl Economy {
    /// Phases 2 and 3: plan (in parallel if `parallel`), then act in order.
    pub(crate) fn step_plans(&mut self, hour: u64) {
        let plans = match pool().filter(|_| self.parallel) {
            Some(pool) => self.make_plans_pooled(hour, pool),
            None => self.make_plans(hour),
        };
        for (i, made) in plans.into_iter().enumerate() {
            if let Some((system, plan)) = made {
                self.carry_out(i, system, plan, hour);
            }
        }
    }

    /// Each trader's plan (`None` if it is not due), in trader order.
    fn make_plans(&mut self, hour: u64) -> Vec<Option<(u16, Plan)>> {
        let (traders, inputs) = self.split_for_planning();
        traders
            .iter_mut()
            .map(|t| due(t, hour).then(|| inputs.plan_docked(t)).flatten())
            .collect()
    }

    /// As `make_plans`, on the pool. The traders due this hour are dealt
    /// round-robin into one lane per pool thread plus one this thread works
    /// itself while the pool does the rest (handing the whole job to the
    /// pool cost more in waking and waiting than the planning saved).
    /// Results go back by trader index, so they match `make_plans` exactly.
    fn make_plans_pooled(
        &mut self,
        hour: u64,
        pool: &rayon::ThreadPool,
    ) -> Vec<Option<(u16, Plan)>> {
        let (traders, inputs) = self.split_for_planning();
        let n = traders.len();
        let lanes = pool.current_num_threads() + 1;
        let mut parts: Vec<Vec<(usize, &mut Trader)>> = (0..lanes).map(|_| Vec::new()).collect();
        let due_now = traders.iter_mut().enumerate().filter(|(_, t)| due(t, hour));
        for (k, d) in due_now.enumerate() {
            parts[k % lanes].push(d);
        }
        let mut made: Vec<Vec<Made>> = (0..lanes).map(|_| Vec::new()).collect();
        let work = |part: Vec<(usize, &mut Trader)>| -> Vec<Made> {
            part.into_iter()
                .map(|(i, t)| (i, inputs.plan_docked(t)))
                .collect()
        };
        let work = &work;
        pool.in_place_scope(|s| {
            let mut jobs = parts.into_iter().zip(made.iter_mut());
            let mine = jobs.next();
            for (part, slot) in jobs.filter(|(p, _)| !p.is_empty()) {
                s.spawn(move |_| *slot = work(part));
            }
            if let Some((part, slot)) = mine {
                *slot = work(part);
            }
        });
        let mut out = vec![None; n];
        for (i, plan) in made.into_iter().flatten() {
            out[i] = plan;
        }
        out
    }

    /// The planner's next run for docked trader `i`, without acting on it
    /// (a player bot drives a commanded trader this way in tests).
    #[cfg(test)]
    pub(crate) fn choose(&mut self, i: usize, system: u16) -> Plan {
        let (traders, inputs) = self.split_for_planning();
        let at = docked_world(&traders[i]);
        inputs.plan(&mut traders[i], (system, at))
    }

    /// The traders (mutable) and everything a plan reads (shared).
    fn split_for_planning(&mut self) -> (&mut [Trader], PlanInputs<'_>) {
        let inputs = PlanInputs {
            worlds: &self.worlds,
            short: &self.short,
            system_worlds: &self.system_worlds,
            world_system: &self.world_system,
            neighbours: &self.neighbours,
            routes: &self.routes,
            trading: &self.trading,
            bulk_goods: self.bulk_goods,
            bases: &self.bases,
            market: &self.market,
            day: self.day,
            contracts: &self.contracts,
            reputation: &self.reputation,
        };
        (&mut self.traders, inputs)
    }
}

/// A trader's index and its plan (with the system it is docked in).
type Made = (usize, Option<(u16, Plan)>);

/// Whether trader `t` plans this hour: a planner docked and done waiting.
fn due(t: &Trader, hour: u64) -> bool {
    t.pilot == Pilot::Planner && matches!(t.place, Place::Docked { until, .. } if hour >= until)
}

/// The planet trader `t` is docked at.
#[cfg(test)]
fn docked_world(t: &Trader) -> u16 {
    match t.place {
        Place::Docked { world, .. } => world,
        Place::Travelling { .. } | Place::Lost { .. } => super::orders::NO_WORLD,
    }
}

/// What a planner reads: the markets as they stand and the public rules.
struct PlanInputs<'a> {
    worlds: &'a [WorldEconomy],
    short: &'a [u32],
    system_worlds: &'a [Vec<u16>],
    world_system: &'a [u16],
    neighbours: &'a [Vec<u16>],
    routes: &'a Routes,
    trading: &'a TraderTuning,
    bulk_goods: u32,
    bases: &'a [u32],
    market: &'a MarketTuning,
    day: u32,
    contracts: &'a Contracts,
    reputation: &'a Reputation,
}

impl PlanInputs<'_> {
    /// Trader `t`'s plan, docked at `system`, from the local markets and its
    /// own memory only (beliefs only, §16 item 3).
    /// A docked trader's plan, with the system it is docked in.
    fn plan_docked(&self, t: &mut Trader) -> Option<(u16, Plan)> {
        let Place::Docked { system, world, .. } = t.place else {
            return None;
        };
        Some((system, self.plan(t, (system, world))))
    }

    fn plan(&self, t: &mut Trader, (system, at): (u16, u16)) -> Plan {
        let here = &self.system_worlds[usize::from(system)];
        let mut local = local_markets(self.worlds, self.short, here);
        // Planets that turned it away are no market to it (§5c).
        local.retain(|m| !t.refused_at(m.world, self.day));
        let outlook = Outlook {
            here: system,
            at,
            day: self.day,
            local: &local,
            neighbours: &self.neighbours[usize::from(system)],
            routes: self.routes,
            tuning: self.trading,
            bulk_goods: self.bulk_goods,
            bases: self.bases,
            market: self.market,
        };
        let job = t.job.and_then(|id| self.contracts.get(id));
        if let Some(c) = job {
            return contract::next_step(&self.crew(t), &c.job(), &outlook);
        }
        if let Some(h) = t.hire {
            let capacity = self.trading.capacity;
            let run = hire::next_run(t, &h, (at, capacity), &local, self.world_system);
            if let Some(plan) = run {
                return plan;
            }
            t.hire = None;
        }
        let (plan, score) = t.plan_scored(&outlook);
        let offers = self.offers(t, here);
        let rules = self.rules();
        contract::pick(&self.crew(t), &offers, &outlook, &rules, score).unwrap_or(plan)
    }

    /// Trader `t` as it knows itself, for contracts.
    fn crew<'t>(&self, t: &'t Trader) -> contract::Crew<'t> {
        let (capacity, carries) = if t.bulk {
            (self.trading.bulk_capacity, self.bulk_goods)
        } else {
            (self.trading.capacity, u32::MAX)
        };
        t.crew_view(capacity, carries)
    }

    /// The contracts open at the planets `here` that would be given to
    /// trader `t`'s crew (§5c: none at Marked or worse).
    fn offers(&self, t: &Trader, here: &[u16]) -> Vec<Offer> {
        let refuse = self.contracts.tuning.board.refuse_tier;
        let deals = |w: u16| {
            i32::from(self.reputation.world_tier(t.crew, w)) > refuse
                && !self.reputation.refuses(t.crew, w)
                && !t.refused_at(w, self.day)
        };
        self.contracts
            .open_at(here)
            .filter(|c| deals(c.offer.at))
            .map(|c| c.offer)
            .collect()
    }

    /// The public rules crews weigh contracts by.
    fn rules(&self) -> contract::Rules {
        let s = &self.contracts.tuning.smuggle;
        contract::Rules {
            principled_max: s.principled_max,
            caught_pct: s.caught_pct,
            caught_unpatrolled_pct: s.caught_unpatrolled_pct,
        }
    }
}

/// The planning pool, built once; `None` if the platform refuses threads
/// (planning then runs on the calling thread, with the same results).
pub(crate) fn pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        rayon::ThreadPoolBuilder::new()
            .num_threads((cores / 2).clamp(1, MAX_THREADS))
            .thread_name(|i| format!("sim-plan-{i}"))
            .build()
            .ok()
    })
    .as_ref()
}

#[cfg(test)]
mod tests;
