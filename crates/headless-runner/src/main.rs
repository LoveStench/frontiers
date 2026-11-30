//! Headless runner: batch runs, galaxy generation sweeps and benchmarks of
//! the sim, including history sweeps (`sweep --seeds N --years N`).

mod args;
mod bench;
mod bench_boarding;
mod bench_combat;
mod bench_economy;
mod bench_ship;
mod chronicle;
mod galaxy_gen;
mod gate;
mod hunger;
mod lint;
mod sweep;
mod sweep_churn;
mod sweep_factions;
mod sweep_hegemony;

use std::process::ExitCode;

use args::{Cli, RunArgs};
use sim_core::time::HOURS_PER_YEAR;
use sim_core::{BuildId, Sim, seed};

const USAGE: &str = "usage:
  headless-runner run   [--seed <string> | --seed-number <n>] [--years <n>]
  headless-runner bench [--seed-number <n>] [--years <n>]
  headless-runner chronicle [--seed <string> | --seed-number <n>] [--years <n>]
  headless-runner gen [--seed <string> | --seed-number <n>] [--systems <n>] [--regions <n>]
  headless-runner gen-sweep [--seeds <n>] [--systems <n>] [--regions <n>]
  headless-runner sweep [--seeds <n>] [--years <n>]
  headless-runner gate [--force yes]
  headless-runner hunger [--seeds <n>] [--years <n>]
  headless-runner bench-ship [--seconds <n>]
  headless-runner bench-combat [--fights <n>]
  headless-runner bench-boarding [--seconds <n>]
  headless-runner bench-economy [--days <n>]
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
        Cli::Chronicle { run, lever } => chronicle::chronicle(&run, lever.as_deref(), &build()),
        Cli::Gen(gen_args) => galaxy_gen::gen_one(&gen_args, &build()),
        Cli::GenSweep(sweep_args) => galaxy_gen::sweep(&sweep_args),
        Cli::Sweep(history) => sweep::sweep(&history),
        Cli::Gate { force } => gate::gate(force),
        Cli::Hunger(history) => hunger::hunger(&history),
        Cli::BenchShip { seconds } => bench_ship::bench_ship(seconds),
        Cli::BenchCombat { fights } => bench_combat::bench_combat(fights),
        Cli::BenchBoarding { seconds } => bench_boarding::bench_boarding(seconds),
        Cli::BenchEconomy { days } => bench_economy::bench_economy(days),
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
    let content = sim_data::Content::embedded().map_err(|e| format!("{e:?}"))?;
    let mut sim = Sim::new(config, &content).map_err(|e| e.to_string())?;
    sim.step_hours(run_args.years * HOURS_PER_YEAR);
    println!("seed   {}", seed::encode(&config, &build));
    println!("years  {}", run_args.years);
    println!("events {}", sim.log().len());
    println!("hash   {:016X}", sim.state_hash());
    Ok(())
}
