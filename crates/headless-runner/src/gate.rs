//! `gate`: every sweep a stage must pass, in one command (CLAUDE.md
//! Validation). It first runs a few seeds and compares their results with
//! the fingerprint of the last full pass: if nothing the sim does has
//! changed, the full sweeps would give the same answers and are skipped.
//! The natural sweep runs a first batch and stops there if a seed already
//! fails, since one failing seed fails the sweep. A full pass writes the new
//! fingerprint, to be committed with the change it covers.

use std::fmt::Write as _;
use std::sync::Arc;

use sim_data::Content;

use crate::args::HistoryArgs;
use crate::sweep::{self, SeedRun};

/// Committed, so a pass on one PC counts on the other.
pub const FINGERPRINT: &str = "tools/sweep-fingerprint.txt";

/// The natural sweep.
const SEEDS: u64 = 100;
const YEARS: u64 = 100;
/// The levered sweeps, and who each makes the hegemon.
const LEVER_YEARS: u64 = 60;
const LEVERS: [&str; 2] = ["cromdar", "merchants"];
/// The fingerprint's runs: the first seeds of each sweep, in full.
const PRINT_SEEDS: u64 = 8;
const PRINT_LEVER_SEEDS: u64 = 4;

/// The code that judges a run: changing a criterion changes the print.
const JUDGES: [&str; 5] = [
    include_str!("gate.rs"),
    include_str!("sweep.rs"),
    include_str!("sweep_churn.rs"),
    include_str!("sweep_factions.rs"),
    include_str!("sweep_hegemony.rs"),
];

/// Runs the gate; `force` runs the full sweeps whatever the fingerprint.
pub fn gate(force: bool) -> Result<(), String> {
    let content = Arc::new(Content::embedded().map_err(|e| format!("{e:?}"))?);
    let print = fingerprint(&content);
    let last = std::fs::read_to_string(FINGERPRINT).unwrap_or_default();
    println!("gate     fingerprint {print}");
    if !force && unchanged(&last, &print) {
        println!("gate     same as the last full pass: sweeps skipped");
        return Ok(());
    }
    sweep::sweep_stopping(&natural())?;
    for lever in LEVERS {
        sweep::sweep(&levered(lever, SEEDS))?;
    }
    std::fs::write(FINGERPRINT, format!("{print}\n")).map_err(|e| e.to_string())?;
    println!("gate     passed; commit {FINGERPRINT}");
    Ok(())
}

fn natural() -> HistoryArgs {
    HistoryArgs {
        seeds: SEEDS,
        years: YEARS,
        lever: None,
    }
}

fn levered(lever: &str, seeds: u64) -> HistoryArgs {
    HistoryArgs {
        seeds,
        years: LEVER_YEARS,
        lever: Some(lever.to_owned()),
    }
}

/// Whether the recorded print is `print` (an empty record never is).
fn unchanged(recorded: &str, print: &str) -> bool {
    recorded.trim() == print
}

/// What the first seeds of every sweep come to, with the judging code.
fn fingerprint(content: &Arc<Content>) -> String {
    let mut text: String = JUDGES.iter().map(|s| s.replace('\r', "")).collect();
    let mut sweeps = vec![HistoryArgs {
        seeds: PRINT_SEEDS,
        ..natural()
    }];
    sweeps.extend(LEVERS.iter().map(|l| levered(l, PRINT_LEVER_SEEDS)));
    for args in &sweeps {
        for run in sweep::run_all(args, 1..=args.seeds, content) {
            describe(&mut text, run);
        }
    }
    format!("{:016X}", fnv1a(text.as_bytes()))
}

/// Everything recorded about a run but how long it took.
fn describe(text: &mut String, mut run: SeedRun) {
    run.millis = 0;
    let _ = write!(text, "{run:?}");
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn described(run: SeedRun) -> String {
        let mut text = String::new();
        describe(&mut text, run);
        text
    }

    #[test]
    fn unchanged_matches_the_record_with_its_line_ending() {
        assert!(unchanged("00AB\r\n", "00AB"));
    }

    #[test]
    fn unchanged_no_record_or_another_print_is_a_change() {
        assert!(!unchanged("", "00AB"));
        assert!(!unchanged("00AC\n", "00AB"));
    }

    #[test]
    fn describe_ignores_how_long_the_run_took() {
        let mut slow = SeedRun::empty(1);
        slow.millis = 900;
        assert_eq!(described(slow), described(SeedRun::empty(1)));
    }

    #[test]
    fn describe_sees_another_end_state() {
        let mut other = SeedRun::empty(1);
        other.end_hash = 1;
        assert_ne!(described(other), described(SeedRun::empty(1)));
    }

    #[test]
    fn fnv1a_empty_is_the_offset_basis() {
        assert_eq!(fnv1a(&[]), 0xCBF2_9CE4_8422_2325);
    }

    #[test]
    fn levers_name_real_factions() {
        let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        for lever in LEVERS {
            assert!(sweep::lever_faction(&content, lever).is_ok());
        }
    }
}
