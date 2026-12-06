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

mod remember_reuse {
    use crate::observe::{LocalMarket, Sighting, remember};

    fn market(world: u16) -> LocalMarket<'static> {
        LocalMarket {
            world,
            prices: &[1],
            target: &[1],
            stock: &[1],
            use_per_day: &[0],
            needed: 0,
            people: 1,
            short: 0,
            met_pct: 100,
            influence: &[5],
            forces: &[],
            board: [0; 4],
        }
    }

    #[test]
    fn remember_a_new_world_in_a_full_memory_pushes_out_the_oldest() {
        let mut memory: Vec<Sighting> = Vec::new();
        remember(&mut memory, 0, 1, &[market(1)], 2);
        remember(&mut memory, 0, 2, &[market(2)], 2);
        remember(&mut memory, 0, 3, &[market(3)], 2);
        let worlds: Vec<u16> = memory.iter().map(|s| s.world).collect();
        assert_eq!(worlds, vec![2, 3]);
        assert_eq!(memory[1].influence, vec![5]);
    }

    #[test]
    fn remember_writes_down_the_board_summary() {
        let mut memory: Vec<Sighting> = Vec::new();
        let m = LocalMarket {
            board: [2, 0, 1, 0],
            ..market(1)
        };
        remember(&mut memory, 0, 1, &[m], 2);
        assert_eq!(memory[0].board, [2, 0, 1, 0]);
    }

    #[test]
    fn copy_from_makes_an_equal_sighting() {
        let mut a: Vec<Sighting> = Vec::new();
        remember(&mut a, 0, 1, &[market(1)], 4);
        let mut b: Vec<Sighting> = Vec::new();
        remember(&mut b, 4, 9, &[market(7)], 4);
        b[0].copy_from(&a[0]);
        assert_eq!(b[0], a[0]);
    }
}
