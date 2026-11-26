//! Golden hash for a boarding (CLAUDE.md "Determinism tests"): the Skiff
//! boarding with a scripted officer (walk in, open fire, throw a grenade)
//! for 30 seconds of ship time at 60 Hz. Covers movement, shooting, enemy
//! rules, grenades and the ship sim underneath, on both platforms. Changes
//! to boarding or ship content in `data/` change it too; any change must be
//! deliberate and explained in the commit.

use sim_core::boarding::OfficerInput;
use sim_core::bubble::Bubble;
use sim_core::time::TICKS_PER_SECOND;
use sim_data::Content;

const SEED: u64 = 0x00F0_57E1_2026_0004;
const GOLDEN_BOARDING_HASH: u64 = 0xD36C_5798_A8AB_5B5A;
const WEST: f64 = std::f64::consts::PI;

/// (seconds, move_x, fire, grenade), all aiming west.
const SCRIPT: [(u64, f64, bool, bool); 4] = [
    (3, -1.0, false, false),
    (10, 0.0, true, false),
    (2, 0.0, false, true),
    (15, -0.5, true, false),
];

#[test]
fn golden_boarding_hash_matches_pinned_value() {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut b = Bubble::from_scenario(&content, "skiff_boarding", SEED, 0)
        .unwrap_or_else(|e| panic!("{e}"));
    let mut events = Vec::new();
    for (seconds, move_x, fire, grenade) in SCRIPT {
        b.set_boarding_input(OfficerInput {
            move_x,
            aim: WEST,
            fire,
            grenade,
            ..OfficerInput::default()
        });
        for _ in 0..seconds * TICKS_PER_SECOND {
            b.tick(&mut events);
        }
    }
    let mut h = sim_core::hash::StateHasher::new();
    b.hash_into(&mut h);
    let hash = h.finish();
    assert_eq!(
        hash,
        GOLDEN_BOARDING_HASH,
        "golden boarding hash changed: got {hash:#018X} ({} events)",
        events.len()
    );
}
