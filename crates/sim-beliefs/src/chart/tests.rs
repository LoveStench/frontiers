use super::*;

/// 0 -1- 1 -1- 2, and a slow way round 0 -5- 3 -5- 2; 4 hangs off 2.
fn lanes() -> Vec<Vec<(u16, u32)>> {
    vec![
        vec![(1, 1), (3, 5)],
        vec![(0, 1), (2, 1)],
        vec![(1, 1), (3, 5), (4, 2)],
        vec![(0, 5), (2, 5)],
        vec![(2, 2)],
    ]
}

fn chart_of(systems: &[u16]) -> Chart {
    let mut c = Chart::none(5);
    for &s in systems {
        c.add(s);
    }
    c
}

#[test]
fn chart_none_contains_nothing() {
    let c = Chart::none(70);
    assert!((0..70).all(|s| !c.contains(s)));
    assert_eq!(c.count(), 0);
}

#[test]
fn chart_all_is_full_across_words() {
    let c = Chart::all(70);
    assert!(c.is_full());
    assert!(c.contains(0) && c.contains(64) && c.contains(69));
    assert_eq!(c.count(), 70);
}

#[test]
fn chart_add_outside_the_galaxy_is_ignored() {
    let mut c = Chart::none(5);
    c.add(5);
    c.add(u16::MAX);
    assert_eq!(c.count(), 0);
    assert!(!c.contains(u16::MAX));
}

#[test]
fn charted_path_takes_the_quickest_charted_route() {
    let c = chart_of(&[0, 1, 2, 3]);
    assert_eq!(charted_path(&c, &lanes(), 0, 2), Some(vec![1, 2]));
}

#[test]
fn charted_path_goes_round_an_uncharted_system() {
    let c = chart_of(&[0, 2, 3]);
    assert_eq!(charted_path(&c, &lanes(), 0, 2), Some(vec![3, 2]));
}

#[test]
fn charted_path_last_hop_may_enter_the_unknown() {
    let c = chart_of(&[0, 1, 2]);
    assert_eq!(charted_path(&c, &lanes(), 0, 4), Some(vec![1, 2, 4]));
}

#[test]
fn charted_path_cannot_pass_through_the_unknown() {
    let c = chart_of(&[0]);
    assert_eq!(charted_path(&c, &lanes(), 0, 2), None);
}

#[test]
fn charted_path_to_itself_is_none() {
    let c = chart_of(&[0, 1, 2]);
    assert_eq!(charted_path(&c, &lanes(), 1, 1), None);
}

#[test]
fn charted_path_to_a_missing_system_is_none() {
    let c = chart_of(&[0, 1, 2]);
    assert_eq!(charted_path(&c, &lanes(), 0, 9), None);
}

#[test]
fn charted_hours_reaches_charted_systems_and_one_hop_beyond() {
    let c = chart_of(&[0, 1, 2]);
    let h = charted_hours(&c, &lanes(), 0);
    assert_eq!(h, vec![0, 1, 2, 5, 4]);
}

#[test]
fn charted_hours_stops_at_the_unknown() {
    let c = chart_of(&[0]);
    let h = charted_hours(&c, &lanes(), 0);
    assert_eq!(h, vec![0, 1, u64::MAX, 5, u64::MAX]);
}
