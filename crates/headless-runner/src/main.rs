//! Headless runner: batch runs and benchmarks of the sim. Seed sweeps
//! (`sweep --seeds N --years N`) arrive with the galaxy sim.

mod args;
mod bench;
mod bench_boarding;
mod bench_combat;
mod bench_ship;
mod lint;

use std::process::ExitCode;

use args::{Cli, RunArgs};
use sim_core::time::HOURS_PER_YEAR;
use sim_core::{BuildId, Sim, seed};

const USAGE: &str = "usage:
  headless-runner run   [--seed <string> | --seed-number <n>] [--years <n>]
  headless-runner bench [--seed-number <n>] [--years <n>]
  headless-runner bench-ship [--seconds <n>]
  headless-runner bench-combat [--fights <n>]
  headless-runner bench-boarding [--seconds <n>]
  headless-runner lint [--data <dir>]
  headless-runner help";

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let cli = match args::parse(&raw) {
        Ok(cli) => cli,
        Err(message) => {
            eprintln!("error: {message}\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let result = match cli {
        Cli::Run(run_args) => run(&run_args),
        Cli::Bench(run_args) => bench::bench(&run_args, &build()),
        Cli::BenchShip { seconds } => bench_ship::bench_ship(seconds),
        Cli::BenchCombat { fights } => bench_combat::bench_combat(fights),
        Cli::BenchBoarding { seconds } => bench_boarding::bench_boarding(seconds),
        Cli::Lint { dir } => lint::lint(&dir),
        Cli::Help => {
            println!("{USAGE}");
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn build() -> BuildId {
    BuildId::current(sim_data::CONTENT_HASH)
}

/// Runs one seed for the given years and prints its seed string and hash.
fn run(run_args: &RunArgs) -> Result<(), String> {
    let build = build();
    let config = run_args.config(&build)?;
    let mut sim = Sim::new(config).map_err(|e| e.to_string())?;
    sim.step_hours(run_args.years * HOURS_PER_YEAR);
    println!("seed   {}", seed::encode(&config, &build));
    println!("years  {}", run_args.years);
    println!("events {}", sim.log().len());
    println!("hash   {:016X}", sim.state_hash());
    Ok(())
}
