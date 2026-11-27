use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::time::HOURS_PER_YEAR;

fn sim() -> Sim {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Sim::new(GenConfig::with_seed(1), &c).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn factions_view_at_start_lists_the_majors_knowing_only_their_home_region() {
    let s = sim();
    let v = FactionsView::of(&s);
    assert_eq!(v.factions.len(), 3);
    for (f, view) in v.factions.iter().enumerate() {
        let home = Some(s.factions()[f].region);
        let known: Vec<usize> = (0..view.worlds.len())
            .filter(|&w| view.worlds[w].is_some())
            .collect();
        assert!(!known.is_empty());
        for w in known {
            let system = s.galaxy().worlds[w].system;
            assert_eq!(s.galaxy().systems[usize::from(system)].region, home);
        }
    }
}

#[test]
fn factions_view_chronicle_starts_with_the_galaxy() {
    let v = FactionsView::of(&sim());
    assert_eq!(
        v.chronicle.first().map(|e| e.kind),
        Some("galaxy_generated")
    );
}

#[test]
fn factions_view_shows_each_factions_state_and_the_map() {
    let s = sim();
    let v = FactionsView::of(&s);
    assert_eq!(v.control, s.control());
    for (i, (view, f)) in v.factions.iter().zip(s.factions()).enumerate() {
        let held = s.control().iter().filter(|&&c| usize::from(c) == i).count();
        assert_eq!(view.held as usize, held);
        assert_eq!(view.treasury, f.treasury);
        assert!(view.leader.contains(", "));
        assert_eq!(view.influence.len(), s.galaxy().worlds.len());
    }
}

#[test]
fn factions_view_chronicle_names_faction_events() {
    let mut s = sim();
    s.step_hours(3 * HOURS_PER_YEAR);
    let v = FactionsView::of(&s);
    let kinds: Vec<&str> = v.chronicle.iter().map(|e| e.kind).collect();
    assert!(
        kinds
            .iter()
            .any(|k| *k == "world_changed_hands" || k.starts_with("pact_")),
        "{kinds:?}"
    );
}

#[test]
fn factions_view_chronicle_is_capped_and_in_order() {
    let mut s = sim();
    s.step_hours(5 * HOURS_PER_YEAR);
    let v = FactionsView::of(&s);
    assert!(v.chronicle.len() <= CHRONICLE_LINES);
    assert!(v.chronicle.windows(2).all(|w| w[0].day <= w[1].day));
}

#[test]
fn factions_view_beliefs_match_the_faction() {
    let mut s = sim();
    s.step_hours(24 * 40);
    let v = FactionsView::of(&s);
    for (view, f) in v.factions.iter().zip(s.factions()) {
        let known = view.worlds.iter().flatten().count();
        assert_eq!(known, f.beliefs.worlds.iter().flatten().count());
        assert_eq!(view.hub, f.hub);
    }
}
