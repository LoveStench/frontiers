//! `gen` and `gen-sweep`: galaxy generation (DESIGN.md §14b). `gen` prints
//! one galaxy's summary and rule checks; `gen-sweep` generates many seeds,
//! writes `out/gen_sweep.csv` and fails if any seed breaks a rule.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use sim_core::galaxy::{Galaxy, RuleCheck};
use sim_core::{BuildId, GenConfig, seed};
use sim_data::Content;

use crate::args::{GenArgs, SweepArgs};

/// Where `gen-sweep` writes its table.
pub const SWEEP_CSV: &str = "out/gen_sweep.csv";

/// Prints one galaxy's summary and its rule checks.
pub fn gen_one(args: &GenArgs, build: &BuildId) -> Result<(), String> {
    let content = load()?;
    let config = args.run.config(build)?;
    let config = args.shape.apply(config);
    config.validate().map_err(|e| e.to_string())?;
    let galaxy = Galaxy::generate(&config, &content.galaxy);
    println!("seed     {}", seed::encode(&config, build));
    println!("attempts {}", galaxy.attempts);
    for r in &galaxy.regions {
        let count = galaxy
            .systems
            .iter()
            .filter(|s| {
                s.region
                    .is_some_and(|i| galaxy.regions[usize::from(i)].name == r.name)
            })
            .count();
        println!("region   {} ({}, {count} systems)", r.name, r.role.name());
    }
    print_details(&galaxy);
    print_checks(&galaxy.check(&config, &content.galaxy));
    Ok(())
}

/// Chokepoints and the longest lanes, to see where rules are tight.
fn print_details(galaxy: &Galaxy) {
    let place = |s: u16| {
        let system = &galaxy.systems[usize::from(s)];
        let region = system.region.map_or("unclaimed", |r| {
            galaxy.regions[usize::from(r)].name.as_str()
        });
        format!("{} ({region})", system.name)
    };
    let chokepoints: Vec<String> = (0..galaxy.systems.len())
        .filter(|&s| galaxy.systems[s].chokepoint)
        .filter_map(|s| u16::try_from(s).ok())
        .map(place)
        .collect();
    println!("choke    {}", chokepoints.join(", "));
    let mut lanes = galaxy.lanes.clone();
    lanes.sort_by_key(|l| std::cmp::Reverse(l.hours));
    for l in lanes.iter().take(3) {
        println!("long     {} h  {} - {}", l.hours, place(l.a), place(l.b));
    }
}

fn print_checks(checks: &[RuleCheck]) {
    for c in checks {
        let mark = if c.pass { "PASS" } else { "FAIL" };
        println!("{mark}     {}", c.detail);
    }
}

fn load() -> Result<Content, String> {
    Content::embedded().map_err(|e| format!("{e:?}"))
}

/// One seed's row in the sweep.
struct Row {
    seed: u64,
    attempts: u32,
    first_try_fails: Vec<String>,
    checks: Vec<RuleCheck>,
    micros: u128,
}

/// Generates seeds `1..=n` and reports pass rates.
pub fn sweep(args: &SweepArgs) -> Result<(), String> {
    let content = load()?;
    let mut rows = Vec::new();
    for s in 1..=args.seeds {
        let config = args.shape.apply(GenConfig::with_seed(s));
        config.validate().map_err(|e| e.to_string())?;
        let first = Galaxy::generate_once(&config, &content.galaxy, 0);
        let first_try_fails = failed_ids(&first.check(&config, &content.galaxy));
        let start = Instant::now();
        let galaxy = Galaxy::generate(&config, &content.galaxy);
        let micros = start.elapsed().as_micros();
        rows.push(Row {
            seed: s,
            attempts: galaxy.attempts,
            first_try_fails,
            checks: galaxy.check(&config, &content.galaxy),
            micros,
        });
    }
    write_csv(&rows)?;
    report(&rows)
}

fn failed_ids(checks: &[RuleCheck]) -> Vec<String> {
    checks
        .iter()
        .filter(|c| !c.pass)
        .map(|c| c.id.clone())
        .collect()
}

fn write_csv(rows: &[Row]) -> Result<(), String> {
    let mut text = String::from("seed,attempts,micros,pass,failed");
    for c in rows.first().map_or(&[][..], |r| &r.checks[..]) {
        let _ = write!(text, ",{}", c.id);
    }
    text.push('\n');
    for r in rows {
        let failed = failed_ids(&r.checks);
        let pass = failed.is_empty();
        let _ = write!(
            text,
            "{},{},{},{pass},{}",
            r.seed,
            r.attempts,
            r.micros,
            failed.join(" ")
        );
        for c in &r.checks {
            let _ = write!(text, ",\"{}\"", c.detail.replace('"', "'"));
        }
        text.push('\n');
    }
    std::fs::create_dir_all("out").map_err(|e| e.to_string())?;
    std::fs::write(Path::new(SWEEP_CSV), text).map_err(|e| e.to_string())
}

fn report(rows: &[Row]) -> Result<(), String> {
    let n = rows.len().max(1);
    let failing: Vec<&Row> = rows
        .iter()
        .filter(|r| !failed_ids(&r.checks).is_empty())
        .collect();
    let mean_us = rows.iter().map(|r| r.micros).sum::<u128>() / u128::try_from(n).unwrap_or(1);
    let worst_us = rows.iter().map(|r| r.micros).max().unwrap_or(0);
    println!(
        "sweep    {} seeds, {} pass every rule",
        rows.len(),
        rows.len() - failing.len()
    );
    report_first_tries(rows);
    println!(
        "PERF gen.galaxy seeds={} mean_us={mean_us} worst_us={worst_us}",
        rows.len()
    );
    println!("table    {SWEEP_CSV}");
    match failing.first() {
        None => Ok(()),
        Some(r) => Err(format!(
            "{} seeds break a rule (first: seed {}: {})",
            failing.len(),
            r.seed,
            failed_ids(&r.checks).join(", ")
        )),
    }
}

/// How often the first try passes, and which rules first tries break (the
/// numbers to watch when tuning `data/galaxy/generation.toml`).
fn report_first_tries(rows: &[Row]) {
    let n = u64::try_from(rows.len().max(1)).unwrap_or(1);
    let first_pass = rows.iter().filter(|r| r.first_try_fails.is_empty()).count();
    let max_attempts = rows.iter().map(|r| r.attempts).max().unwrap_or(0);
    let total: u64 = rows.iter().map(|r| u64::from(r.attempts)).sum();
    let mean_x100 = total * 100 / n;
    println!(
        "first    {first_pass} pass on the first try; attempts mean {}.{:02}, max {max_attempts}",
        mean_x100 / 100,
        mean_x100 % 100
    );
    for id in rule_ids(rows) {
        let count = rows
            .iter()
            .filter(|r| r.first_try_fails.contains(&id))
            .count();
        println!("         first-try {id:<12} fails {count}");
    }
}

fn rule_ids(rows: &[Row]) -> Vec<String> {
    rows.first()
        .map(|r| r.checks.iter().map(|c| c.id.clone()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(id: &str, pass: bool) -> RuleCheck {
        RuleCheck {
            id: id.to_owned(),
            pass,
            detail: String::new(),
        }
    }

    #[test]
    fn failed_ids_lists_only_failures() {
        let checks = [
            check("size", true),
            check("lanes", false),
            check("trips", false),
        ];
        assert_eq!(failed_ids(&checks), vec!["lanes", "trips"]);
    }

    #[test]
    fn rule_ids_empty_sweep_has_none() {
        assert!(rule_ids(&[]).is_empty());
    }

    #[test]
    fn report_fails_when_a_seed_breaks_a_rule() {
        let row = |seed, pass| Row {
            seed,
            attempts: 1,
            first_try_fails: Vec::new(),
            checks: vec![check("lanes", pass)],
            micros: 5,
        };
        assert!(report(&[row(1, true)]).is_ok());
        let err = report(&[row(1, true), row(2, false)]).unwrap_err();
        assert!(err.contains("seed 2: lanes"), "{err}");
    }
}
