//! `bench`: per-hour sim cost against the generation-time budget
//! (docs/performance.md). Prints `PERF` lines. Run it under the throttled
//! profile (`tools/throttle.ps1`) to judge against the reference CPU.

use std::time::Instant;

use sim_core::time::HOURS_PER_YEAR;
use sim_core::{BuildId, Sim};
use sim_data::Content;

use crate::args::RunArgs;

/// Generation budget: 100 years of pre-history in 60 s on the reference CPU
/// (DESIGN.md §16), i.e. the strategic hours per real second the sim must reach.
pub const BUDGET_HOURS_PER_SECOND: u64 = 100 * HOURS_PER_YEAR / 60;

/// Hours timed per sample, so each sample is long enough to measure.
const SAMPLE_HOURS: u64 = HOURS_PER_YEAR / 12;

/// Runs the benchmark and prints `PERF` lines.
pub fn bench(run_args: &RunArgs, build: &BuildId) -> Result<(), String> {
    let content = Content::embedded().map_err(|e| format!("{e:?}"))?;
    let mut sim = Sim::new(run_args.config(build)?, &content).map_err(|e| e.to_string())?;
    // As in the game; the sweep plans serially (it runs a sim per core).
    sim.set_parallel_planning(true);
    let total_hours = run_args.years * HOURS_PER_YEAR;
    let mut samples = Vec::new();
    let mut done = 0;
    while done < total_hours {
        let hours = SAMPLE_HOURS.min(total_hours - done);
        let start = Instant::now();
        sim.step_hours(hours);
        samples.push(per_hour_nanos(start.elapsed().as_nanos(), hours));
        done += hours;
    }
    print_results(&mut samples, done);
    Ok(())
}

fn per_hour_nanos(elapsed_nanos: u128, hours: u64) -> u64 {
    u64::try_from(elapsed_nanos / u128::from(hours.max(1))).unwrap_or(u64::MAX)
}

fn print_results(samples: &mut [u64], hours: u64) {
    samples.sort_unstable();
    let mean = mean(samples);
    let worst = samples.last().copied().unwrap_or(0);
    let rate = hours_per_second(mean);
    let status = if rate >= BUDGET_HOURS_PER_SECOND {
        "OK"
    } else {
        "OVER"
    };
    println!("PERF sim.hour hours={hours} mean_ns={mean} worst_sample_ns={worst}");
    println!(
        "PERF sim.rate hours_per_s={rate} budget_hours_per_s={BUDGET_HOURS_PER_SECOND} status={status}"
    );
}

fn mean(samples: &[u64]) -> u64 {
    let count = u64::try_from(samples.len()).unwrap_or(u64::MAX).max(1);
    samples.iter().sum::<u64>() / count
}

/// Strategic hours per real second at `nanos_per_hour`.
fn hours_per_second(nanos_per_hour: u64) -> u64 {
    1_000_000_000 / nanos_per_hour.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_is_14600_hours_per_second() {
        assert_eq!(BUDGET_HOURS_PER_SECOND, 14_600);
    }

    #[test]
    fn hours_per_second_zero_cost_does_not_divide_by_zero() {
        assert_eq!(hours_per_second(0), 1_000_000_000);
    }

    #[test]
    fn mean_empty_is_zero() {
        assert_eq!(mean(&[]), 0);
    }

    #[test]
    fn mean_averages_samples() {
        assert_eq!(mean(&[10, 20, 30]), 20);
    }

    #[test]
    fn per_hour_nanos_zero_hours_is_safe() {
        assert_eq!(per_hour_nanos(500, 0), 500);
    }
}
