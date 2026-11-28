use super::*;

fn tuning() -> HegemonyTuning {
    HegemonyTuning {
        people: 30,
        strength: 30,
        levy: 25,
        chokepoints: 15,
        threshold_pct: 50,
        end_pct: 45,
        hold_days: 365,
        strife_per_point: 1,
        strife_per_year: 1,
        strife_until_pct: 50,
        secession_days: 3650,
    }
}

fn m(people: u64, strength: u64, levy: u64, chokepoints: u64) -> Measures {
    Measures {
        people,
        strength,
        levy,
        chokepoints,
    }
}

#[test]
fn scores_equal_factions_share_evenly() {
    let s = scores(&[m(10, 10, 10, 1), m(10, 10, 10, 1)], &tuning());
    assert_eq!(s, vec![50, 50]);
}

#[test]
fn scores_one_faction_with_everything_scores_100() {
    let s = scores(&[m(10, 10, 10, 1), m(0, 0, 0, 0)], &tuning());
    assert_eq!(s, vec![100, 0]);
}

#[test]
fn scores_weight_each_measure() {
    // Faction 0 has all the people (weight 30) and nothing else.
    let s = scores(&[m(10, 0, 0, 0), m(0, 10, 10, 1)], &tuning());
    assert_eq!(s, vec![30, 70]);
}

#[test]
fn scores_leave_out_a_measure_nobody_has() {
    // No fleets and no chokepoints: people (30) and levy (25) share 100.
    let s = scores(&[m(10, 0, 0, 0), m(0, 0, 10, 0)], &tuning());
    assert_eq!(s, vec![54, 45]);
}

#[test]
fn scores_with_nothing_anywhere_are_zero() {
    assert_eq!(scores(&[m(0, 0, 0, 0); 3], &tuning()), vec![0, 0, 0]);
}

#[test]
fn scores_of_no_factions_are_empty() {
    assert!(scores(&[], &tuning()).is_empty());
}

#[test]
fn scores_do_not_overflow_on_huge_measures() {
    let s = scores(
        &[m(u64::MAX, u64::MAX, u64::MAX, u64::MAX), m(0, 0, 0, 0)],
        &tuning(),
    );
    assert_eq!(s[1], 0);
    assert!(s[0] <= 100);
}

#[test]
fn track_above_starts_keeps_and_ends_runs() {
    let t = tuning();
    let mut above = vec![None, Some(3), Some(5)];
    track_above(&mut above, &[50, 60, 49], 10, &t);
    assert_eq!(above, vec![Some(10), Some(3), None]);
}

#[test]
fn hegemon_after_needs_a_full_hold() {
    let t = tuning();
    let above = [Some(0), None];
    assert_eq!(hegemon_after(None, &[60, 40], &above, 364, &t), None);
    assert_eq!(hegemon_after(None, &[60, 40], &above, 365, &t), Some(0));
}

#[test]
fn hegemon_after_holds_until_below_end() {
    let t = tuning();
    let none = [None, None];
    assert_eq!(hegemon_after(Some(1), &[55, 45], &none, 900, &t), Some(1));
    assert_eq!(hegemon_after(Some(1), &[56, 44], &none, 900, &t), None);
}

#[test]
fn hegemon_after_passes_to_a_new_long_holder() {
    let t = tuning();
    let above = [None, Some(100)];
    assert_eq!(hegemon_after(Some(0), &[30, 60], &above, 465, &t), Some(1));
}
