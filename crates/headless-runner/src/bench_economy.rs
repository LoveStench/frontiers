//! `bench-economy`: where the strategic hour goes. Times the hourly trader
//! step and the daily world step separately on the default galaxy, so a
//! slow `bench` result can be pinned on one or the other. Prints `PERF` lines.

use std::time::Instant;

use sim_core::GenConfig;
use sim_core::economy::Economy;
use sim_core::galaxy::Galaxy;
use sim_core::time::HOURS_PER_DAY;
use sim_data::Content;

/// Simulates `days` days and prints the mean cost of each step.
pub fn bench_economy(days: u64) -> Result<(), String> {
    let content = Content::embedded().map_err(|e| format!("{e:?}"))?;
    let config = GenConfig::with_seed(1);
    let galaxy = Galaxy::generate(&config, &content);
    let mut economy = Economy::new(&galaxy, &content, config.seed);
    economy.parallel = true;
    let (mut hour_ns, mut day_ns) = (0u128, 0u128);
    for d in 0..days {
        let start = Instant::now();
        for h in 0..HOURS_PER_DAY {
            economy.step_hour(d * HOURS_PER_DAY + h);
        }
        hour_ns += start.elapsed().as_nanos();
        let start = Instant::now();
        economy.step_day();
        day_ns += start.elapsed().as_nanos();
    }
    let days = u128::from(days.max(1));
    let hours = days * u128::from(HOURS_PER_DAY);
    println!("PERF economy.traders_hour mean_ns={}", hour_ns / hours);
    println!("PERF economy.worlds_day mean_ns={}", day_ns / days);
    println!(
        "PERF economy.hour_total mean_ns={} traded_yesterday={} peak={}",
        (hour_ns + day_ns) / hours,
        economy.stats.traded_yesterday,
        economy.stats.peak_daily
    );
    Ok(())
}
