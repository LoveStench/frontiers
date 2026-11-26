//! Command-line parsing for the headless runner (no extra crates).

use sim_core::{BuildId, GenConfig, seed};

/// Seed used when none is given, so plain runs are repeatable.
pub const DEFAULT_SEED_NUMBER: u64 = 1;
/// Years simulated when `--years` is not given.
pub const DEFAULT_YEARS: u64 = 10;

/// Where the run's config comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeedSource {
    Number(u64),
    String(String),
}

/// Options shared by `run` and `bench`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunArgs {
    pub seed: SeedSource,
    pub years: u64,
}

impl Default for RunArgs {
    fn default() -> Self {
        Self {
            seed: SeedSource::Number(DEFAULT_SEED_NUMBER),
            years: DEFAULT_YEARS,
        }
    }
}

impl RunArgs {
    /// The generation config, decoding and checking a seed string if given.
    pub fn config(&self, build: &BuildId) -> Result<GenConfig, String> {
        match &self.seed {
            SeedSource::Number(n) => Ok(GenConfig::with_seed(*n)),
            SeedSource::String(s) => seed::decode(s, build).map_err(|e| e.to_string()),
        }
    }
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    Run(RunArgs),
    Bench(RunArgs),
    /// Benchmark the ship sim for this many game seconds.
    BenchShip {
        seconds: u64,
    },
    /// Benchmark this many duels in each fidelity mode.
    BenchCombat {
        fights: u64,
    },
    /// Benchmark this many seconds of boarding.
    BenchBoarding {
        seconds: u64,
    },
    /// Validate the content in this directory.
    Lint {
        dir: String,
    },
    Help,
}

/// Game seconds `bench-ship` simulates when `--seconds` is not given.
pub const DEFAULT_SHIP_SECONDS: u64 = 600;

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Cli, String> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(Cli::Help);
    };
    match command.as_str() {
        "run" => parse_run_args(rest).map(Cli::Run),
        "bench" => parse_run_args(rest).map(Cli::Bench),
        "bench-ship" => parse_bench_ship(rest),
        "bench-combat" => parse_bench_combat(rest),
        "bench-boarding" => {
            let mut seconds = DEFAULT_SHIP_SECONDS;
            for (flag, value) in pairs(rest, &["--seconds"])? {
                seconds = number(flag, value)?;
            }
            Ok(Cli::BenchBoarding { seconds })
        }
        "lint" => parse_lint(rest),
        "help" | "--help" | "-h" => Ok(Cli::Help),
        other => Err(format!("unknown command `{other}`")),
    }
}

fn parse_run_args(args: &[String]) -> Result<RunArgs, String> {
    let mut out = RunArgs::default();
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let value = iter
            .next()
            .ok_or_else(|| format!("`{flag}` needs a value"))?;
        match flag.as_str() {
            "--seed" => out.seed = SeedSource::String(value.clone()),
            "--seed-number" => out.seed = SeedSource::Number(number(flag, value)?),
            "--years" => out.years = number(flag, value)?,
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    Ok(out)
}

/// Flag/value pairs, refusing flags not in `allowed`.
fn pairs<'a>(args: &'a [String], allowed: &[&str]) -> Result<Vec<(&'a str, &'a str)>, String> {
    let mut out = Vec::new();
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if !allowed.contains(&flag.as_str()) {
            return Err(format!("unknown option `{flag}`"));
        }
        let value = iter
            .next()
            .ok_or_else(|| format!("`{flag}` needs a value"))?;
        out.push((flag.as_str(), value.as_str()));
    }
    Ok(out)
}

fn parse_bench_ship(args: &[String]) -> Result<Cli, String> {
    let mut seconds = DEFAULT_SHIP_SECONDS;
    for (flag, value) in pairs(args, &["--seconds"])? {
        seconds = number(flag, value)?;
    }
    Ok(Cli::BenchShip { seconds })
}

/// Duels `bench-combat` runs per mode when `--fights` is not given.
pub const DEFAULT_FIGHTS: u64 = 50;

fn parse_bench_combat(args: &[String]) -> Result<Cli, String> {
    let mut fights = DEFAULT_FIGHTS;
    for (flag, value) in pairs(args, &["--fights"])? {
        fights = number(flag, value)?;
    }
    Ok(Cli::BenchCombat { fights })
}

fn parse_lint(args: &[String]) -> Result<Cli, String> {
    let mut dir = sim_data::DATA_DIR.to_owned();
    for (_, value) in pairs(args, &["--data"])? {
        value.clone_into(&mut dir);
    }
    Ok(Cli::Lint { dir })
}

fn number(flag: &str, value: &str) -> Result<u64, String> {
    value
        .parse()
        .map_err(|_| format!("`{flag}` needs a whole number, got `{value}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parse_no_args_is_help() {
        assert_eq!(parse(&[]), Ok(Cli::Help));
    }

    #[test]
    fn parse_run_defaults() {
        assert_eq!(parse(&args(&["run"])), Ok(Cli::Run(RunArgs::default())));
    }

    #[test]
    fn parse_bench_with_years_and_seed_number() {
        let expected = RunArgs {
            seed: SeedSource::Number(7),
            years: 100,
        };
        let parsed = parse(&args(&["bench", "--years", "100", "--seed-number", "7"]));
        assert_eq!(parsed, Ok(Cli::Bench(expected)));
    }

    #[test]
    fn parse_seed_string_is_kept() {
        let parsed = parse(&args(&["run", "--seed", "F1-x"]));
        assert!(
            matches!(parsed, Ok(Cli::Run(RunArgs { seed: SeedSource::String(s), .. })) if s == "F1-x")
        );
    }

    #[test]
    fn parse_missing_value_is_error() {
        assert!(parse(&args(&["run", "--years"])).is_err());
    }

    #[test]
    fn parse_negative_years_is_error() {
        assert!(parse(&args(&["run", "--years", "-1"])).is_err());
    }

    #[test]
    fn parse_unknown_option_is_error() {
        assert!(parse(&args(&["run", "--fast", "1"])).is_err());
    }

    #[test]
    fn parse_lint_defaults_to_data_dir() {
        let expected = Cli::Lint {
            dir: "data".to_owned(),
        };
        assert_eq!(parse(&args(&["lint"])), Ok(expected));
    }

    #[test]
    fn parse_lint_with_dir() {
        let expected = Cli::Lint {
            dir: "x/y".to_owned(),
        };
        assert_eq!(parse(&args(&["lint", "--data", "x/y"])), Ok(expected));
    }

    #[test]
    fn parse_bench_ship_seconds() {
        let expected = Cli::BenchShip { seconds: 30 };
        assert_eq!(
            parse(&args(&["bench-ship", "--seconds", "30"])),
            Ok(expected)
        );
    }

    #[test]
    fn parse_bench_combat_fights() {
        let expected = Cli::BenchCombat { fights: 7 };
        assert_eq!(
            parse(&args(&["bench-combat", "--fights", "7"])),
            Ok(expected)
        );
    }

    #[test]
    fn parse_bench_ship_unknown_flag_is_error() {
        assert!(parse(&args(&["bench-ship", "--years", "1"])).is_err());
    }

    #[test]
    fn parse_unknown_command_is_error() {
        assert!(parse(&args(&["sweep"])).is_err());
    }

    #[test]
    fn run_args_bad_seed_string_is_error() {
        let a = RunArgs {
            seed: SeedSource::String("nope".to_owned()),
            years: 1,
        };
        assert!(a.config(&BuildId::current(0)).is_err());
    }
}
