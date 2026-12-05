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

/// Overrides for the galaxy's shape (`--systems`, `--regions`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shape {
    pub systems: Option<u16>,
    pub regions: Option<u8>,
}

impl Shape {
    /// `config` with any overrides applied.
    #[must_use]
    pub fn apply(self, config: GenConfig) -> GenConfig {
        GenConfig {
            systems: self.systems.unwrap_or(config.systems),
            regions: self.regions.unwrap_or(config.regions),
            ..config
        }
    }
}

/// Options for `gen`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenArgs {
    pub run: RunArgs,
    pub shape: Shape,
}

/// Options for `gen-sweep`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepArgs {
    pub seeds: u64,
    pub shape: Shape,
}

/// Options for `sweep` (history runs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryArgs {
    pub seeds: u64,
    pub years: u64,
    /// `sweep` only: the faction id a dev-only test lever makes the
    /// hegemon at the start (`--lever hegemon=<faction>`).
    pub lever: Option<String>,
}

/// Years `sweep` simulates per seed when `--years` is not given.
pub const DEFAULT_SWEEP_YEARS: u64 = 50;

/// Seeds `gen-sweep` generates when `--seeds` is not given.
pub const DEFAULT_SWEEP_SEEDS: u64 = 100;

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    Run(RunArgs),
    Bench(RunArgs),
    Gen(GenArgs),
    GenSweep(SweepArgs),
    Sweep(HistoryArgs),
    /// Every sweep a stage must pass (`force`: even if nothing changed).
    Gate {
        force: bool,
    },
    /// Why worlds go hungry (Stage 6b diagnosis).
    Hunger(HistoryArgs),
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
    /// Time the economy's hourly and daily steps over this many days.
    BenchEconomy {
        days: u64,
    },
    /// Run one seed and print its chronicle.
    /// A chronicle; `lever` names a faction a dev-only test lever makes
    /// the hegemon at the start.
    Chronicle {
        run: RunArgs,
        lever: Option<String>,
    },
    /// Validate the content in this directory.
    Lint {
        dir: String,
    },
    Help,
}

/// Days `bench-economy` simulates when `--days` is not given.
pub const DEFAULT_ECONOMY_DAYS: u64 = 365;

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
        "chronicle" => parse_chronicle(rest),
        "gen" => parse_gen(rest),
        "gen-sweep" => parse_gen_sweep(rest),
        "sweep" => parse_history(rest, true).map(Cli::Sweep),
        "gate" => parse_gate(rest),
        "hunger" => parse_history(rest, false).map(Cli::Hunger),
        "bench-ship" => parse_bench_ship(rest),
        "bench-combat" => parse_bench_combat(rest),
        "bench-boarding" => {
            let mut seconds = DEFAULT_SHIP_SECONDS;
            for (flag, value) in pairs(rest, &["--seconds"])? {
                seconds = number(flag, value)?;
            }
            Ok(Cli::BenchBoarding { seconds })
        }
        "bench-economy" => {
            let mut days = DEFAULT_ECONOMY_DAYS;
            for (flag, value) in pairs(rest, &["--days"])? {
                days = number(flag, value)?;
            }
            Ok(Cli::BenchEconomy { days })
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

/// `chronicle`: the run options, plus `--lever hegemon=<faction>`.
fn parse_chronicle(args: &[String]) -> Result<Cli, String> {
    let at = args.iter().position(|a| a == "--lever");
    let lever = match at {
        Some(i) => {
            let value = args.get(i + 1).ok_or("`--lever` needs a value")?;
            Some(hegemon_lever(value)?)
        }
        None => None,
    };
    let rest: Vec<String> = args
        .iter()
        .enumerate()
        .filter(|&(i, _)| at.is_none_or(|a| i != a && i != a + 1))
        .map(|(_, a)| a.clone())
        .collect();
    let run = parse_run_args(&rest)?;
    Ok(Cli::Chronicle { run, lever })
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

fn parse_gate(args: &[String]) -> Result<Cli, String> {
    let mut force = false;
    for (_, value) in pairs(args, &["--force"])? {
        force = match value {
            "yes" => true,
            "no" => false,
            other => return Err(format!("`--force` takes yes or no, got `{other}`")),
        };
    }
    Ok(Cli::Gate { force })
}

fn parse_history(args: &[String], lever: bool) -> Result<HistoryArgs, String> {
    let mut out = HistoryArgs {
        seeds: DEFAULT_SWEEP_SEEDS,
        years: DEFAULT_SWEEP_YEARS,
        lever: None,
    };
    let allowed: &[&str] = if lever {
        &["--seeds", "--years", "--lever"]
    } else {
        &["--seeds", "--years"]
    };
    for (flag, value) in pairs(args, allowed)? {
        match flag {
            "--seeds" => out.seeds = number(flag, value)?,
            "--years" => out.years = number(flag, value)?,
            _ => out.lever = Some(hegemon_lever(value)?),
        }
    }
    Ok(out)
}

/// The lever in `hegemon=<faction>` (the id alone) or `fall=<faction>` (as
/// `fall:<id>`).
fn hegemon_lever(value: &str) -> Result<String, String> {
    match value.split_once('=') {
        Some(("hegemon", id)) if !id.is_empty() => Ok(id.to_owned()),
        Some(("fall", id)) if !id.is_empty() => Ok(format!("fall:{id}")),
        _ => Err(format!(
            "`--lever` takes `hegemon=<faction id>` or `fall=<faction id>`, got `{value}`"
        )),
    }
}

fn parse_gen(args: &[String]) -> Result<Cli, String> {
    let mut out = GenArgs::default();
    for (flag, value) in pairs(args, &["--seed", "--seed-number", "--systems", "--regions"])? {
        match flag {
            "--seed" => out.run.seed = SeedSource::String(value.to_owned()),
            "--seed-number" => out.run.seed = SeedSource::Number(number(flag, value)?),
            _ => shape_flag(&mut out.shape, flag, value)?,
        }
    }
    Ok(Cli::Gen(out))
}

fn parse_gen_sweep(args: &[String]) -> Result<Cli, String> {
    let mut out = SweepArgs {
        seeds: DEFAULT_SWEEP_SEEDS,
        shape: Shape::default(),
    };
    for (flag, value) in pairs(args, &["--seeds", "--systems", "--regions"])? {
        match flag {
            "--seeds" => out.seeds = number(flag, value)?,
            _ => shape_flag(&mut out.shape, flag, value)?,
        }
    }
    Ok(Cli::GenSweep(out))
}

fn shape_flag(shape: &mut Shape, flag: &str, value: &str) -> Result<(), String> {
    let n = number(flag, value)?;
    let too_big = || format!("`{flag}` is too large: {n}");
    if flag == "--systems" {
        shape.systems = Some(u16::try_from(n).map_err(|_| too_big())?);
    } else {
        shape.regions = Some(u8::try_from(n).map_err(|_| too_big())?);
    }
    Ok(())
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
    fn parse_gate_runs_only_what_changed_unless_forced() {
        let parsed = |list: &[&str]| parse(&args(list));
        assert_eq!(parsed(&["gate"]), Ok(Cli::Gate { force: false }));
        let forced = parsed(&["gate", "--force", "yes"]);
        assert_eq!(forced, Ok(Cli::Gate { force: true }));
        assert!(parsed(&["gate", "--force", "maybe"]).is_err());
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
    fn parse_gen_with_shape() {
        let expected = GenArgs {
            run: RunArgs {
                seed: SeedSource::Number(4),
                ..RunArgs::default()
            },
            shape: Shape {
                systems: Some(40),
                regions: Some(5),
            },
        };
        let parsed = parse(&args(&[
            "gen",
            "--seed-number",
            "4",
            "--systems",
            "40",
            "--regions",
            "5",
        ]));
        assert_eq!(parsed, Ok(Cli::Gen(expected)));
    }

    #[test]
    fn parse_gen_sweep_defaults_to_100_seeds() {
        let expected = SweepArgs {
            seeds: 100,
            shape: Shape::default(),
        };
        assert_eq!(parse(&args(&["gen-sweep"])), Ok(Cli::GenSweep(expected)));
    }

    #[test]
    fn parse_gen_huge_regions_is_error() {
        assert!(parse(&args(&["gen", "--regions", "300"])).is_err());
    }

    #[test]
    fn shape_apply_keeps_seed_and_overrides_counts() {
        let shape = Shape {
            systems: Some(90),
            regions: None,
        };
        let c = shape.apply(GenConfig::with_seed(3));
        assert_eq!((c.seed, c.systems, c.regions), (3, 90, 6));
    }

    #[test]
    fn parse_chronicle_takes_run_options() {
        let parsed = parse(&args(&["chronicle", "--seed-number", "7", "--years", "30"]));
        assert_eq!(
            parsed,
            Ok(Cli::Chronicle {
                run: RunArgs {
                    seed: SeedSource::Number(7),
                    years: 30
                },
                lever: None
            })
        );
    }

    #[test]
    fn parse_chronicle_takes_a_lever() {
        let parsed = parse(&args(&[
            "chronicle",
            "--lever",
            "hegemon=cromdar",
            "--years",
            "3",
        ]));
        assert!(
            matches!(parsed, Ok(Cli::Chronicle { ref run, lever: Some(ref f) }) if f == "cromdar" && run.years == 3),
            "{parsed:?}"
        );
    }

    #[test]
    fn parse_chronicle_bad_lever_is_error() {
        assert!(parse(&args(&["chronicle", "--lever", "boom=x"])).is_err());
        assert!(parse(&args(&["chronicle", "--lever"])).is_err());
    }

    #[test]
    fn parse_unknown_command_is_error() {
        assert!(parse(&args(&["sweeep"])).is_err());
    }

    #[test]
    fn parse_sweep_defaults_and_flags() {
        let defaults = HistoryArgs {
            seeds: 100,
            years: 50,
            lever: None,
        };
        assert_eq!(parse(&args(&["sweep"])), Ok(Cli::Sweep(defaults)));
        let set = HistoryArgs {
            seeds: 4,
            years: 2,
            lever: None,
        };
        assert_eq!(
            parse(&args(&["sweep", "--seeds", "4", "--years", "2"])),
            Ok(Cli::Sweep(set))
        );
    }

    #[test]
    fn parse_hunger_takes_the_sweep_flags() {
        let set = HistoryArgs {
            seeds: 3,
            years: 5,
            lever: None,
        };
        assert_eq!(
            parse(&args(&["hunger", "--seeds", "3", "--years", "5"])),
            Ok(Cli::Hunger(set))
        );
    }

    #[test]
    fn parse_sweep_lever_hegemon() {
        let parsed = parse(&args(&["sweep", "--lever", "hegemon=cromdar"]));
        assert!(
            matches!(parsed, Ok(Cli::Sweep(HistoryArgs { lever: Some(ref f), .. })) if f == "cromdar"),
            "{parsed:?}"
        );
    }

    #[test]
    fn parse_sweep_lever_fall() {
        let parsed = parse(&args(&["sweep", "--lever", "fall=merchants"]));
        assert!(
            matches!(parsed, Ok(Cli::Sweep(HistoryArgs { lever: Some(ref f), .. })) if f == "fall:merchants")
        );
    }

    #[test]
    fn parse_sweep_bad_lever_is_error() {
        assert!(parse(&args(&["sweep", "--lever", "boom=cromdar"])).is_err());
        assert!(parse(&args(&["sweep", "--lever", "hegemon="])).is_err());
        assert!(parse(&args(&["sweep", "--lever", "hegemon"])).is_err());
    }

    #[test]
    fn parse_hunger_refuses_a_lever() {
        assert!(parse(&args(&["hunger", "--lever", "hegemon=cromdar"])).is_err());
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
