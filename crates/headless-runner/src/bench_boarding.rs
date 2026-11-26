//! `bench-boarding`: cost of one boarding tick (the ship at 20 Hz plus three
//! 60 Hz boarding steps) with the officer firing, against docs/performance.md.

use std::time::Instant;

use sim_core::boarding::OfficerInput;
use sim_core::bubble::Bubble;
use sim_core::time::TICKS_PER_SECOND;
use sim_data::Content;

/// Budget per boarding tick: well inside a 60 fps frame.
pub const BUDGET_NS_PER_TICK: u64 = 200_000;

/// Runs `seconds` of boarding (several fresh boardings if one ends) and prints `PERF` lines.
pub fn bench_boarding(seconds: u64) -> Result<(), String> {
    let content = Content::embedded().map_err(|e| format!("{e:?}"))?;
    let total = seconds.max(1) * TICKS_PER_SECOND;
    let mut ticks = 0u64;
    let mut nanos = 0u64;
    let mut seed = 0u64;
    while ticks < total {
        let mut b = Bubble::from_scenario(&content, "skiff_boarding", seed, 0)
            .map_err(|e| e.to_string())?;
        seed += 1;
        let input = OfficerInput {
            move_x: -0.6,
            aim: std::f64::consts::PI,
            fire: true,
            ..OfficerInput::default()
        };
        b.set_boarding_input(input);
        let mut events = Vec::new();
        let start = Instant::now();
        while ticks < total && b.boarding.as_ref().is_some_and(|x| x.outcome.is_none()) {
            b.tick(&mut events);
            events.clear();
            ticks += 1;
        }
        nanos += u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    }
    let per_tick = nanos / ticks.max(1);
    let status = if per_tick <= BUDGET_NS_PER_TICK {
        "OK"
    } else {
        "OVER"
    };
    println!("PERF boarding.tick ticks={ticks} boardings={seed} mean_ns_per_tick={per_tick}");
    println!("PERF boarding.budget budget_ns_per_tick={BUDGET_NS_PER_TICK} status={status}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_boarding_one_second_runs() {
        assert_eq!(bench_boarding(1), Ok(()));
    }
}
