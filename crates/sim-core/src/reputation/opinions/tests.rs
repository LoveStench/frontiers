use super::*;

fn tuning() -> StandingTuning {
    StandingTuning {
        scale: 1000,
        tiers: [100, 400, 800],
        drift_per_day: 5,
        spill_pct: 50,
        log_days: 60,
        refused_days: 120,
        lift_pct: 25,
        price_pct: [0, 10, 5, 0, -2, -4, -6],
    }
}

#[test]
fn tier_neutral_below_first_threshold() {
    assert_eq!(tier(99, &tuning()), 0);
    assert_eq!(tier(-99, &tuning()), 0);
    assert_eq!(tier(0, &tuning()), 0);
}

#[test]
fn tier_counts_thresholds_reached_with_sign() {
    let t = tuning();
    assert_eq!(tier(100, &t), 1);
    assert_eq!(tier(400, &t), 2);
    assert_eq!(tier(1000, &t), 3);
    assert_eq!(tier(-400, &t), -2);
    assert_eq!(tier(-800, &t), -3);
}

#[test]
fn shifted_from_neutral_takes_full_gain() {
    assert_eq!(shifted(0, 30, 450, 1000), 30);
    assert_eq!(shifted(0, -30, 450, 1000), -30);
}

#[test]
fn shifted_gain_shrinks_near_the_top() {
    // 100 x (1000 - 500) / 1000 = 50.
    assert_eq!(shifted(500, 100, 1000, 1000), 550);
}

#[test]
fn shifted_small_gain_rounds_up() {
    assert_eq!(shifted(900, 1, 1000, 1000), 901);
}

#[test]
fn shifted_stops_at_the_ceiling() {
    assert_eq!(shifted(140, 30, 150, 1000), 150);
    assert_eq!(shifted(-140, -30, 150, 1000), -150);
}

#[test]
fn shifted_past_the_ceiling_stays_put() {
    assert_eq!(shifted(600, 20, 150, 1000), 600);
}

#[test]
fn shifted_toward_neutral_is_not_tapered_or_capped() {
    assert_eq!(shifted(600, -200, 150, 1000), 400);
    assert_eq!(shifted(100, -300, 150, 1000), -200);
}

#[test]
fn shifted_zero_delta_changes_nothing() {
    assert_eq!(shifted(-300, 0, 150, 1000), -300);
}

#[test]
fn shifted_never_leaves_the_scale() {
    assert_eq!(shifted(-900, 5000, 1000, 1000), 1000);
    assert_eq!(shifted(999, 1000, 1000, 1000), 1000);
}

#[test]
fn drifted_moves_toward_neutral() {
    let t = tuning();
    assert_eq!(drifted(50, &t), 45);
    assert_eq!(drifted(-50, &t), -45);
    assert_eq!(drifted(3, &t), 0);
}

#[test]
fn drifted_never_crosses_the_tier_threshold() {
    let t = tuning();
    assert_eq!(drifted(402, &t), 400);
    assert_eq!(drifted(400, &t), 400);
    assert_eq!(drifted(-801, &t), -800);
    assert_eq!(drifted(-800, &t), -800);
}

#[test]
fn opinions_set_zero_drops_the_crew() {
    let mut o = Opinions::default();
    o.set(7, 20);
    o.set(7, 0);
    assert!(o.of.is_empty());
}

#[test]
fn opinions_stay_sorted_by_crew() {
    let mut o = Opinions::default();
    for c in [9, 2, 5] {
        o.set(c, 10);
    }
    assert_eq!(o.of.iter().map(|e| e.0).collect::<Vec<_>>(), vec![2, 5, 9]);
    assert_eq!(o.get(5), 10);
    assert_eq!(o.get(4), 0);
}

#[test]
fn opinions_drift_forgets_neutral_crews() {
    let t = tuning();
    let mut o = Opinions::default();
    o.set(1, 4);
    o.set(2, 500);
    o.drift(&t);
    assert_eq!(o.of, vec![(2, 495)]);
}

#[test]
fn opinions_shift_uses_the_ceiling() {
    let t = tuning();
    let mut o = Opinions::default();
    o.shift(3, 200, (150, &t));
    assert_eq!(o.get(3), 150);
}
