use sim_data::Content;

use super::*;

fn tuning() -> FactionTuning {
    Content::embedded()
        .unwrap_or_else(|e| panic!("{e:?}"))
        .faction_tuning
}

fn m(people: u64) -> Measures {
    Measures {
        people,
        strength: people,
        levy: people,
        chokepoints: people,
    }
}

#[test]
fn sole_leader_picks_the_top_count() {
    assert_eq!(sole_leader(&[1, 3, 2]), Some(1));
}

#[test]
fn sole_leader_is_none_on_a_tie_or_when_empty() {
    assert_eq!(sole_leader(&[2, 2, 1]), None);
    assert_eq!(sole_leader(&[0, 0]), None);
    assert_eq!(sole_leader(&[]), None);
}

#[test]
fn daily_names_a_hegemon_after_the_hold() {
    let t = tuning();
    let hold = t.hegemony.hold_days;
    let mut w = HegemonyWatch::new(2);
    let strong = [m(9), m(1)];
    assert!(w.daily(&strong, 0, &t).is_empty());
    assert!(w.daily(&strong, hold - 1, &t).is_empty());
    let events = w.daily(&strong, hold, &t);
    assert_eq!(
        events,
        vec![EventKind::HegemonyBegan {
            faction: 0,
            score: 90
        }]
    );
    assert_eq!(w.hegemon, Some((0, hold)));
}

#[test]
fn daily_ends_a_hegemony_with_its_length() {
    let t = tuning();
    let mut w = HegemonyWatch::new(2);
    w.hegemon = Some((0, 100));
    let events = w.daily(&[m(1), m(3)], 600, &t);
    assert_eq!(
        events,
        vec![EventKind::HegemonyEnded {
            faction: 0,
            days: 500
        }]
    );
    assert_eq!(w.hegemon, None);
}

#[test]
fn measure_sets_scores_without_events_or_a_hegemon() {
    let t = tuning();
    let mut w = HegemonyWatch::new(2);
    w.measure(&[m(9), m(1)], &t);
    assert_eq!(w.scores, vec![90, 10]);
    assert_eq!(w.above_since, vec![None, None]);
    assert_eq!(w.hegemon, None);
}

#[test]
fn daily_keeps_a_hegemon_above_the_end_line() {
    let t = tuning();
    let mut w = HegemonyWatch::new(2);
    w.hegemon = Some((0, 0));
    // 62% is under the threshold but over the end line.
    let events = w.daily(&[m(62), m(38)], 10, &t);
    assert!(events.is_empty());
    assert_eq!(w.hegemon, Some((0, 0)));
}

#[test]
fn daily_scores_factions_against_the_whole_galaxy() {
    let t = tuning();
    let mut w = HegemonyWatch::new(2);
    // Two factions and the independents, equal in all but fleets.
    let free = Measures {
        strength: 0,
        ..m(1)
    };
    w.daily(&[m(1), m(1), free], 0, &t);
    assert_eq!(w.scores.len(), 2);
    assert!(w.scores[0] < 50, "{:?}", w.scores);
}

#[test]
fn measures_count_held_worlds_strength_and_chokepoints() {
    let t = tuning();
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
    let e = Economy::new(&g, &c, 1);
    let control = vec![0u8; e.worlds.len()];
    let all = measures((&g, &e), &control, &[7, 3], &t);
    let people: u64 = e.worlds.iter().map(|w| w.people).sum();
    let chokepoints = g.systems.iter().filter(|s| s.chokepoint).count() as u64;
    assert_eq!(all[0].people, people);
    assert_eq!(all[0].strength, 7);
    assert_eq!(all[0].chokepoints, chokepoints);
    let only_fleet = Measures {
        strength: 3,
        ..Measures::default()
    };
    assert_eq!(all[1], only_fleet);
    assert_eq!(all[2], Measures::default(), "nothing left independent");
}

#[test]
fn measures_put_independent_worlds_in_their_own_entry() {
    let t = tuning();
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
    let e = Economy::new(&g, &c, 1);
    let control = vec![INDEPENDENT; e.worlds.len()];
    let all = measures((&g, &e), &control, &[0, 0], &t);
    assert_eq!(all[..2], [Measures::default(); 2]);
    let people: u64 = e.worlds.iter().map(|w| w.people).sum();
    let chokepoints = g.systems.iter().filter(|s| s.chokepoint).count() as u64;
    assert_eq!(all[2].people, people);
    assert_eq!(all[2].chokepoints, chokepoints);
    assert_eq!(all[2].strength, 0);
}
