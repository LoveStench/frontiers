//! Phases 2 and 3 of the strategic hour (DESIGN.md §5b-3, §16 item 1):
//! every planner-piloted trader due to plan works out its plan against the
//! state at the start of the phase, then the plans are carried out in
//! trader order. Working a plan out reads shared state and changes only the
//! trader's own RNG stream, so plans can be made on several threads with
//! results identical to making them one by one (deterministic parallelism
//! with an ordered reduction).

use std::sync::OnceLock;

use rayon::prelude::*;

use sim_data::economy::{MarketTuning, TraderTuning};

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
        let plans = if self.parallel {
            match pool() {
                Some(pool) => pool.install(|| self.make_plans(hour, true)),
                None => self.make_plans(hour, false),
            }
        } else {
            self.make_plans(hour, false)
        };
        for (i, made) in plans.into_iter().enumerate() {
            if let Some((system, plan)) = made {
                self.carry_out(i, system, plan, hour);
            }
        }
    }

    /// Each trader's plan (`None` if it is not due), in trader order.
    fn make_plans(&mut self, hour: u64, parallel: bool) -> Vec<Option<(u16, Plan)>> {
        let (traders, inputs) = self.split_for_planning();
        let plan_one = |t: &mut Trader| -> Option<(u16, Plan)> {
            let Place::Docked { system, until } = t.place else {
                return None;
            };
            if t.pilot != Pilot::Planner || hour < until {
                return None;
            }
            Some((system, inputs.plan(t, system)))
        };
        if parallel {
            // Only the few traders due this hour go to the pool, split one
            // each, so the threads share the real work evenly.
            let n = traders.len();
            let due: Vec<(usize, &mut Trader)> = traders
                .iter_mut()
                .enumerate()
                .filter(|(_, t)| {
                    matches!(t.place, Place::Docked { until, .. } if hour >= until)
                        && t.pilot == Pilot::Planner
                })
                .collect();
            let made: Vec<(usize, Option<(u16, Plan)>)> = due
                .into_par_iter()
                .with_max_len(1)
                .map(|(i, t)| (i, plan_one(t)))
                .collect();
            let mut out = vec![None; n];
            for (i, plan) in made {
                out[i] = plan;
            }
            out
        } else {
            traders.iter_mut().map(plan_one).collect()
        }
    }

    /// The planner's next run for docked trader `i`, without acting on it
    /// (a player bot drives a commanded trader this way in tests).
    #[cfg(test)]
    pub(crate) fn choose(&mut self, i: usize, system: u16) -> Plan {
        let (traders, inputs) = self.split_for_planning();
        inputs.plan(&mut traders[i], system)
    }

    /// The traders (mutable) and everything a plan reads (shared).
    fn split_for_planning(&mut self) -> (&mut [Trader], PlanInputs<'_>) {
        let inputs = PlanInputs {
            worlds: &self.worlds,
            short: &self.short,
            system_worlds: &self.system_worlds,
            neighbours: &self.neighbours,
            routes: &self.routes,
            trading: &self.trading,
            bulk_goods: self.bulk_goods,
            bases: &self.bases,
            market: &self.market,
            day: self.day,
        };
        (&mut self.traders, inputs)
    }
}

/// What a planner reads: the markets as they stand and the public rules.
struct PlanInputs<'a> {
    worlds: &'a [WorldEconomy],
    short: &'a [u32],
    system_worlds: &'a [Vec<u16>],
    neighbours: &'a [Vec<u16>],
    routes: &'a Routes,
    trading: &'a TraderTuning,
    bulk_goods: u32,
    bases: &'a [u32],
    market: &'a MarketTuning,
    day: u32,
}

impl PlanInputs<'_> {
    /// Trader `t`'s plan, docked at `system`, from the local markets and its
    /// own memory only (beliefs only, §16 item 3).
    fn plan(&self, t: &mut Trader, system: u16) -> Plan {
        let here = &self.system_worlds[usize::from(system)];
        let local = local_markets(self.worlds, self.short, here);
        let outlook = Outlook {
            here: system,
            day: self.day,
            local: &local,
            neighbours: &self.neighbours[usize::from(system)],
            routes: self.routes,
            tuning: self.trading,
            bulk_goods: self.bulk_goods,
            bases: self.bases,
            market: self.market,
        };
        t.plan(&outlook)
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
