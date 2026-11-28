//! The fleet warship classes (Stage 8c placeholders) are sound ships: each
//! keeps its crew alive and its systems running on its own, and any pair
//! fights a duel to a result in abstract mode.

use sim_core::bubble::Bubble;
use sim_core::combat::{Combat, Outcome};
use sim_core::ship::Ship;
use sim_core::time::TICKS_PER_SECOND;
use sim_data::Content;
use sim_data::scenario::Controller;

const CLASSES: [&str; 3] = ["corvette_crew", "frigate_crew", "cruiser_crew"];

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn ship(c: &Content, scenario: &str, stream: u64) -> Ship {
    Ship::from_scenario(c, scenario, 7, stream).unwrap_or_else(|e| panic!("{scenario}: {e}"))
}

#[test]
fn warships_run_ten_minutes_alone_with_nothing_broken() {
    let c = content();
    for scenario in CLASSES {
        let mut b = Bubble::new(vec![ship(&c, scenario, 0)], None);
        let mut events = Vec::new();
        for _ in 0..600 * TICKS_PER_SECOND {
            b.tick(&mut events);
        }
        let s = &b.ships[0];
        assert_eq!(s.crew_alive(), s.crew().len(), "{scenario}: crew died");
        assert!(
            s.systems().iter().all(|x| !x.broken()),
            "{scenario}: a system broke"
        );
        assert!(s.hull_fraction() > 0.99, "{scenario}: hull damaged");
    }
}

#[test]
fn warships_fight_each_other_to_a_result() {
    let c = content();
    for (i, a) in CLASSES.iter().enumerate() {
        for b in &CLASSES[i..] {
            let ships = vec![ship(&c, a, 0), ship(&c, b, 1)];
            let bots = [Controller::BotBalanced, Controller::BotAggressive];
            let combat = Combat::new(&ships, bots, 3000.0, 7, 0);
            let mut bubble = Bubble::new(ships, Some(combat));
            let mut events = Vec::new();
            bubble.set_abstract(true, &mut events);
            let mut seconds = 0;
            while bubble.combat.as_ref().is_some_and(|c| c.outcome.is_none()) && seconds < 3600 {
                bubble.step(1.0, &mut events);
                seconds += 1;
            }
            let outcome = bubble.combat.as_ref().and_then(|c| c.outcome);
            assert!(outcome.is_some(), "{a} v {b}: no result in an hour");
            assert!(seconds > 30, "{a} v {b}: over in {seconds} s");
            if *a != *b {
                println!("{a} v {b}: {outcome:?} after {seconds} s");
            }
            let _ = Outcome::Draw;
        }
    }
}
