//! This crate holds no ground truth: it may not depend on the simulation.

const MANIFEST: &str = include_str!("../Cargo.toml");

#[test]
fn sim_beliefs_depends_only_on_serde_and_data() {
    let deps: Vec<&str> = MANIFEST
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
        .collect();
    assert_eq!(deps, ["serde", "sim-data"]);
}
