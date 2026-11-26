//! `bench-combat`: cost of the Skiff duel (two ships plus combat) per full
//! fidelity tick, and of a whole abstract fight, against docs/performance.md.

use std::time::Instant;

use sim_core::bubble::Bubble;
use sim_core::time::TICKS_PER_SECOND;
use sim_data::Content;
use sim_data::scenario::Controller;

/// Budget per full-fidelity duel tick: two ships at 50 µs each.
pub const BUDGET_NS_PER_DUEL_TICK: u64 = 100_000;
/// Ticks a fight may last before the benchmark stops it.
const LIMIT_TICKS: u64 = 1000 * TICKS_PER_SECOND;

/// Runs `fights` duels between bots in each mode and prints `PERF` lines.
pub fn bench_combat(fights: u64) -> Result<(), String> {
    let content = Content::embedded().map_err(|e| format!("{e:?}"))?;
    let fights = fights.max(1);
    let (full_ns, full_ticks) = run(&content, fights, false)?;
    let (abstract_ns, abstract_ticks) = run(&content, fights, true)?;
    let per_tick = full_ns / full_ticks.max(1);
    let status = if per_tick <= BUDGET_NS_PER_DUEL_TICK {
        "OK"
    } else {
        "OVER"
    };
    println!("PERF combat.full fights={fights} ticks={full_ticks} mean_ns_per_tick={per_tick}");
    println!(
        "PERF combat.abstract fights={fights} ticks={abstract_ticks} mean_us_per_fight={}",
        abstract_ns / 1000 / fights
    );
    println!("PERF combat.budget budget_ns_per_tick={BUDGET_NS_PER_DUEL_TICK} status={status}");
    Ok(())
}

/// Total nanoseconds and ticks for `fights` duels to their end.
fn run(content: &Content, fights: u64, abstract_mode: bool) -> Result<(u64, u64), String> {
    let mut nanos = 0u64;
    let mut ticks = 0u64;
    for seed in 0..fights {
        let mut b =
            Bubble::from_scenario(content, "skiff_duel", seed, 0).map_err(|e| e.to_string())?;
        b.set_controller(0, Controller::BotBalanced);
        b.set_abstract(abstract_mode, &mut Vec::new());
        let mut events = Vec::new();
        let start = Instant::now();
        let mut n = 0;
        while n < LIMIT_TICKS && !b.combat.as_ref().is_some_and(|c| c.outcome.is_some()) {
            b.tick(&mut events);
            events.clear();
            n += 1;
        }
        ticks += n;
        nanos += u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    }
    Ok((nanos, ticks))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_combat_one_fight_runs() {
        assert_eq!(bench_combat(1), Ok(()));
    }
}
