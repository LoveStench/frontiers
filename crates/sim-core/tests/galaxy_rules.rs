//! Stage 5 exit criterion: 100 seeds generate galaxies that pass every §14b
//! rule (DESIGN.md §14b, `docs/build-order.md`). `headless-runner gen-sweep`
//! runs the same check with a table of results in `out/`.

use sim_core::GenConfig;
use sim_core::galaxy::Galaxy;
use sim_data::Content;

fn broken_seeds(seeds: std::ops::RangeInclusive<u64>, systems: u16, regions: u8) -> Vec<String> {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut broken = Vec::new();
    for seed in seeds {
        let config = GenConfig {
            seed,
            systems,
            regions,
        };
        let galaxy = Galaxy::generate(&config, &content.galaxy);
        for check in galaxy.check(&config, &content.galaxy) {
            if !check.pass {
                broken.push(format!("seed {seed}: {}", check.detail));
            }
        }
    }
    broken
}

#[test]
fn galaxy_rules_hundred_default_seeds_all_pass() {
    let broken = broken_seeds(1..=100, 60, 6);
    assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn galaxy_rules_other_shapes_pass() {
    let mut broken = broken_seeds(1..=20, 60, 5);
    broken.extend(broken_seeds(1..=20, 120, 6));
    assert!(broken.is_empty(), "{broken:#?}");
}
