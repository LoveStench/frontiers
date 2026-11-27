use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::time::HOURS_PER_YEAR;

fn sim() -> Sim {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Sim::new(GenConfig::with_seed(1), &c).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn factions_view_at_start_lists_the_majors_knowing_nothing() {
    let v = FactionsView::of(&sim());
    assert_eq!(v.factions.len(), 3);
    assert!(
        v.factions
            .iter()
            .all(|f| f.worlds.iter().all(Option::is_none))
    );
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
