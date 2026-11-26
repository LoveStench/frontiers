//! Parity tests (DESIGN.md §1 pillar 8, §16 item 2; CLAUDE.md "Parity tests").
//!
//! The same engagement, run over many seeds in full fidelity, in abstract
//! mode, and switching modes mid-fight, must give statistically equivalent
//! outcomes: win rate (two-proportion z-test) and the distributions of fight
//! length and final hull (two-sample Kolmogorov–Smirnov), all at α = 0.001.
//! Slow in debug builds, so they run in release (CI: `cargo test --release`).

use sim_core::bubble::Bubble;
use sim_core::combat::Outcome;
use sim_core::time::TICKS_PER_SECOND;
use sim_data::Content;
use sim_data::scenario::Controller;

const SEEDS: u64 = 200;
/// Two-sided z for α = 0.001.
const Z_CRITICAL: f64 = 3.29;
/// Kolmogorov–Smirnov c(α) for α = 0.001.
const KS_C: f64 = 1.95;

#[derive(Clone, Copy, Debug)]
enum Mode {
    Full,
    Abstract,
    /// Abstract until this many seconds, then full (materialising mid-fight).
    Materialise(u64),
    /// Full until this many seconds, then abstract.
    Dematerialise(u64),
}

#[derive(Clone, Copy, Debug)]
struct Fight {
    winner: Option<u8>,
    duration_s: f64,
    hull: [f64; 2],
}

fn fight(content: &Content, seed: u64, mode: Mode) -> Fight {
    let mut b =
        Bubble::from_scenario(content, "skiff_duel", seed, 0).unwrap_or_else(|e| panic!("{e}"));
    b.set_controller(0, Controller::BotBalanced);
    let switch_tick = match mode {
        Mode::Full => None,
        Mode::Abstract => {
            b.set_abstract(true, &mut Vec::new());
            None
        }
        Mode::Materialise(s) => {
            b.set_abstract(true, &mut Vec::new());
            Some((s * TICKS_PER_SECOND, false))
        }
        Mode::Dematerialise(s) => Some((s * TICKS_PER_SECOND, true)),
    };
    let limit = 1000 * TICKS_PER_SECOND;
    let mut events = Vec::new();
    for tick in 0..limit {
        if let Some((at, to_abstract)) = switch_tick
            && tick == at
        {
            b.set_abstract(to_abstract, &mut events);
        }
        b.tick(&mut events);
        events.clear();
        if b.combat.as_ref().is_some_and(|c| c.outcome.is_some()) {
            break;
        }
    }
    let c = b.combat.as_ref().unwrap_or_else(|| panic!("no fight"));
    Fight {
        winner: match c.outcome {
            Some(Outcome::Won(s)) => Some(s),
            _ => None,
        },
        duration_s: c.elapsed_s,
        hull: [b.ships[0].hull_fraction(), b.ships[1].hull_fraction()],
    }
}

fn fights(mode: Mode) -> Vec<Fight> {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    (0..SEEDS)
        .map(|seed| fight(&content, 0x0C0B_A700 + seed, mode))
        .collect()
}

/// Two-proportion z statistic.
fn z_two_proportions(k1: usize, n1: usize, k2: usize, n2: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let (k1, n1, k2, n2) = (k1 as f64, n1 as f64, k2 as f64, n2 as f64);
    let pooled = (k1 + k2) / (n1 + n2);
    let se = (pooled * (1.0 - pooled) * (1.0 / n1 + 1.0 / n2)).sqrt();
    if se == 0.0 {
        0.0
    } else {
        (k1 / n1 - k2 / n2) / se
    }
}

/// Two-sample Kolmogorov–Smirnov statistic D.
fn ks_statistic(a: &[f64], b: &[f64]) -> f64 {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort_by(f64::total_cmp);
    b.sort_by(f64::total_cmp);
    let (mut i, mut j, mut d) = (0, 0, 0.0_f64);
    #[allow(clippy::cast_precision_loss)]
    while i < a.len() && j < b.len() {
        let x = a[i].min(b[j]);
        while i < a.len() && a[i] <= x {
            i += 1;
        }
        while j < b.len() && b[j] <= x {
            j += 1;
        }
        d = d.max((i as f64 / a.len() as f64 - j as f64 / b.len() as f64).abs());
    }
    d
}

fn ks_critical(n: usize, m: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let (n, m) = (n as f64, m as f64);
    KS_C * ((n + m) / (n * m)).sqrt()
}

/// Asserts `other` is statistically equivalent to `full`, with a readable report.
fn assert_parity(name: &str, full: &[Fight], other: &[Fight]) {
    let wins = |f: &[Fight]| f.iter().filter(|x| x.winner == Some(0)).count();
    let z = z_two_proportions(wins(full), full.len(), wins(other), other.len());
    let pick = |f: &[Fight], g: fn(&Fight) -> f64| f.iter().map(g).collect::<Vec<_>>();
    let d_time = ks_statistic(
        &pick(full, |x| x.duration_s),
        &pick(other, |x| x.duration_s),
    );
    let d_hull0 = ks_statistic(&pick(full, |x| x.hull[0]), &pick(other, |x| x.hull[0]));
    let d_hull1 = ks_statistic(&pick(full, |x| x.hull[1]), &pick(other, |x| x.hull[1]));
    let crit = ks_critical(full.len(), other.len());
    let mean = |f: &[Fight]| f.iter().map(|x| x.duration_s).sum::<f64>() / f.len().max(1) as f64;
    eprintln!(
        "PARITY {name}: wins {}/{} vs {}/{} (z {z:.2}), mean length {:.0}s vs {:.0}s, KS length {d_time:.3} hull0 {d_hull0:.3} hull1 {d_hull1:.3} (critical {crit:.3})",
        wins(full),
        full.len(),
        wins(other),
        other.len(),
        mean(full),
        mean(other)
    );
    assert!(
        z.abs() < Z_CRITICAL,
        "{name}: win rates differ (z = {z:.2})"
    );
    assert!(
        d_time < crit,
        "{name}: fight lengths differ (D = {d_time:.3})"
    );
    assert!(
        d_hull0 < crit,
        "{name}: ship 0 hull differs (D = {d_hull0:.3})"
    );
    assert!(
        d_hull1 < crit,
        "{name}: ship 1 hull differs (D = {d_hull1:.3})"
    );
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "slow in debug builds; CI runs it in release"
)]
fn parity_abstract_matches_full_fidelity() {
    assert_parity("abstract", &fights(Mode::Full), &fights(Mode::Abstract));
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "slow in debug builds; CI runs it in release"
)]
fn parity_materialising_mid_fight_matches_full_fidelity() {
    assert_parity(
        "materialise at 30s",
        &fights(Mode::Full),
        &fights(Mode::Materialise(30)),
    );
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "slow in debug builds; CI runs it in release"
)]
fn parity_dematerialising_mid_fight_matches_full_fidelity() {
    assert_parity(
        "dematerialise at 30s",
        &fights(Mode::Full),
        &fights(Mode::Dematerialise(30)),
    );
}

#[test]
fn ks_identical_samples_is_zero() {
    assert_eq!(ks_statistic(&[1.0, 2.0, 3.0], &[1.0, 2.0, 3.0]), 0.0);
}

#[test]
fn ks_disjoint_samples_is_one() {
    assert_eq!(ks_statistic(&[1.0, 2.0], &[5.0, 6.0]), 1.0);
}

#[test]
fn z_equal_proportions_is_zero() {
    assert_eq!(z_two_proportions(50, 100, 50, 100), 0.0);
}

#[test]
fn z_all_or_nothing_is_large() {
    assert!(z_two_proportions(100, 100, 0, 100) > 10.0);
}
