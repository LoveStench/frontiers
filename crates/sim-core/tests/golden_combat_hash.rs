//! Golden hash for a fight (CLAUDE.md "Determinism tests"): the Skiff duel
//! between two bots, two game minutes in full fidelity, then one in abstract
//! mode. Covers combat, the hit model and both steppers on both platforms.
//! The pinned value also changes when ship or combat content in `data/`
//! changes; any change must be deliberate and explained in the commit.

use sim_core::bubble::Bubble;
use sim_core::time::TICKS_PER_SECOND;
use sim_data::Content;
use sim_data::scenario::Controller;

const SEED: u64 = 0x00F0_57E1_2026_0003;
const GOLDEN_COMBAT_HASH: u64 = 0x2DAF_F7F2_48FE_C439;

#[test]
fn golden_combat_hash_matches_pinned_value() {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut b =
        Bubble::from_scenario(&content, "skiff_duel", SEED, 0).unwrap_or_else(|e| panic!("{e}"));
    b.set_controller(0, Controller::BotBalanced);
    let mut events = Vec::new();
    for _ in 0..120 * TICKS_PER_SECOND {
        b.tick(&mut events);
    }
    b.set_abstract(true, &mut events);
    for _ in 0..60 * TICKS_PER_SECOND {
        b.tick(&mut events);
    }
    let mut h = sim_core::hash::StateHasher::new();
    b.hash_into(&mut h);
    let hash = h.finish();
    assert_eq!(
        hash,
        GOLDEN_COMBAT_HASH,
        "golden combat hash changed: got {hash:#018X} ({} events)",
        events.len()
    );
}
