//! Golden-hash test (DESIGN.md Â§16, CLAUDE.md "Determinism tests").
//!
//! Generates the galaxy for a fixed seed, runs 10 game years and compares the
//! state hash with a pinned value (the galaxy covers the integer geometry and
//! the `libm` angles used to place regions; the economy covers markets, worlds
//! and 400 traders stepping hourly and daily). CI runs this on Windows and Linux, so both platforms must
//! produce the same hash. A change to the pinned value must be deliberate
//! and explained in the commit message.

use sim_core::time::HOURS_PER_YEAR;
use sim_core::{GenConfig, Sim};
use sim_data::Content;

const GOLDEN_SEED: u64 = 0x00F0_57E1_2026_0001;
const GOLDEN_YEARS: u64 = 10;
const GOLDEN_HASH: u64 = 0x4257_0FD5_1151_6C14;

#[test]
fn golden_hash_ten_years_matches_pinned_value() {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim =
        Sim::new(GenConfig::with_seed(GOLDEN_SEED), &content).unwrap_or_else(|e| panic!("{e}"));
    sim.step_hours(GOLDEN_YEARS * HOURS_PER_YEAR);
    let hash = sim.state_hash();
    assert_eq!(
        hash,
        GOLDEN_HASH,
        "golden hash changed: got {hash:#018X} after {GOLDEN_YEARS} years ({} events)",
        sim.log().len()
    );
}
