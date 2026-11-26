//! `bench-ship`: cost of one ship-sim tick for the Skiff under stress (a
//! fire, a breach and crew at work), against the Stage 2 budget
//! (docs/performance.md). Prints `PERF` lines.

use std::time::Instant;

use sim_core::ship::{Order, Ship, ShipCommand};
use sim_core::time::TICKS_PER_SECOND;
use sim_core::{GenConfig, Sim};
use sim_data::Content;

/// Budget per Skiff tick on the throttled profile, ns (docs/performance.md).
pub const BUDGET_NS_PER_TICK: u64 = 50_000;
/// Ticks timed per sample.
const SAMPLE_TICKS: u64 = TICKS_PER_SECOND * 10;

/// Runs the ship benchmark for `seconds` game seconds.
pub fn bench_ship(seconds: u64) -> Result<(), String> {
    let mut sim = stressed_skiff()?;
    let total = seconds.max(1) * TICKS_PER_SECOND;
    let mut samples = Vec::new();
    let mut done = 0;
    while done < total {
        let ticks = SAMPLE_TICKS.min(total - done);
        let start = Instant::now();
        sim.step_ticks(ticks);
        let nanos = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        samples.push(nanos / ticks);
        done += ticks;
    }
    samples.sort_unstable();
    let count = u64::try_from(samples.len()).unwrap_or(1).max(1);
    let mean = samples.iter().sum::<u64>() / count;
    let worst = samples.last().copied().unwrap_or(0);
    let status = if worst <= BUDGET_NS_PER_TICK {
        "OK"
    } else {
        "OVER"
    };
    println!("PERF ship.tick ship=skiff ticks={done} mean_ns={mean} worst_sample_ns={worst}");
    println!("PERF ship.budget budget_ns={BUDGET_NS_PER_TICK} status={status}");
    Ok(())
}

fn stressed_skiff() -> Result<Sim, String> {
    let content = Content::embedded().map_err(|e| format!("{e:?}"))?;
    let mut sim = Sim::new(GenConfig::with_seed(1), &content).map_err(|e| e.to_string())?;
    let ship = Ship::from_scenario(&content, "skiff_debug", 1, 0).map_err(|e| e.to_string())?;
    sim.open_bubble(ship);
    for command in [
        ShipCommand::StartFire { zone: 4 },
        ShipCommand::Breach {
            zone: 1,
            area_m2: 0.02,
        },
        ShipCommand::Order {
            crew: 1,
            order: Order::FightFire(4),
        },
    ] {
        sim.apply_ship(0, &command).map_err(|e| e.to_string())?;
    }
    Ok(sim)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stressed_skiff_builds() {
        assert!(stressed_skiff().is_ok());
    }

    #[test]
    fn bench_ship_one_second_runs() {
        assert_eq!(bench_ship(1), Ok(()));
    }
}
