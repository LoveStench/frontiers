//! The wall itself: this crate must never depend on the ground truth.

const MANIFEST: &str = include_str!("../Cargo.toml");

/// The crate names under `[dependencies]` in this crate's manifest.
fn dependencies() -> Vec<&'static str> {
    MANIFEST
        .split("[dependencies]")
        .nth(1)
        .unwrap_or("")
        .split("[lints]")
        .next()
        .unwrap_or("")
        .lines()
        .filter_map(|l| l.split(['.', '=']).next())
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .collect()
}

#[test]
fn sim_ai_does_not_depend_on_sim_core() {
    assert!(!dependencies().contains(&"sim-core"));
}

#[test]
fn sim_ai_depends_only_on_beliefs_and_data() {
    assert_eq!(dependencies(), ["sim-beliefs", "sim-data"]);
}
