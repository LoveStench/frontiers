use super::*;

fn packs() -> PackTuning {
    PackTuning {
        pack_ships: 3,
        busy_hours: 12,
        catch_per_ship_pct: 15,
        catch_max_pct: 60,
        light_hold_pct: 50,
        patrol_pct: 30,
        pass_days: 3,
        explore_pct: 25,
        ledger_max: 12,
    }
}

fn escape() -> EscapeTuning {
    EscapeTuning {
        base_pct: 70,
        per_ship_pct: 5,
        full_hold_pct: 25,
        dump_bonus_pct: 40,
        min_pct: 5,
        max_pct: 95,
        dump_share_pct: 50,
        fail_take_pct: 75,
        destroy_pct: 10,
        ship_worth: 20_000,
        replace_days: 90,
    }
}

fn stop(asked: bool, value: u64) -> Stop {
    Stop {
        asked,
        value,
        ships: 2,
        fill_pct: 100,
        toll_pct: 10,
        surrender_pct: 50,
    }
}

#[test]
fn catch_pct_full_hold_grows_with_pack_size() {
    assert_eq!(catch_pct(&packs(), 1, 100, false), 15);
    assert_eq!(catch_pct(&packs(), 2, 100, false), 30);
}

#[test]
fn catch_pct_large_pack_is_capped() {
    assert_eq!(catch_pct(&packs(), 24, 100, false), 60);
}

#[test]
fn catch_pct_light_hold_halves_the_chance() {
    assert_eq!(catch_pct(&packs(), 2, 1, false), 15);
    assert_eq!(catch_pct(&packs(), 2, 50, false), 22);
}

#[test]
fn catch_pct_empty_hold_or_pack_is_zero() {
    assert_eq!(catch_pct(&packs(), 2, 0, false), 0);
    assert_eq!(catch_pct(&packs(), 0, 100, false), 0);
}

#[test]
fn catch_pct_patrol_cuts_the_chance() {
    assert_eq!(catch_pct(&packs(), 2, 100, true), 9);
}

#[test]
fn catch_pct_overfull_hold_counts_as_full() {
    assert_eq!(catch_pct(&packs(), 2, 250, false), 30);
}

#[test]
fn escape_pct_typical_case_is_forty() {
    assert_eq!(escape_pct(&escape(), 2, 100, 0), 40);
}

#[test]
fn escape_pct_dumping_raises_the_odds() {
    // Half dumped: 70 - 5 a second pirate - 12 a half-full hold + 20.
    assert_eq!(escape_pct(&escape(), 2, 100, 50), 73);
}

#[test]
fn escape_pct_held_to_min_and_max() {
    assert_eq!(escape_pct(&escape(), 30, 100, 0), 5);
    assert_eq!(escape_pct(&escape(), 1, 0, 100), 95);
}

#[test]
fn escape_pct_lone_pirate_empty_hold_is_base() {
    assert_eq!(escape_pct(&escape(), 1, 0, 0), 70);
}

#[test]
fn choose_pays_a_toll_when_asked() {
    assert_eq!(choose(&escape(), &stop(true, 20_000)), Choice::Pay);
}

#[test]
fn choose_typical_cargo_surrenders() {
    // Running: 60% x (75% of 20k + 10% x (5k + 20k)) = 10.5k > 10k.
    assert_eq!(choose(&escape(), &stop(false, 20_000)), Choice::Surrender);
}

#[test]
fn choose_rich_cargo_runs() {
    assert_eq!(choose(&escape(), &stop(false, 1_000_000)), Choice::Run);
}

#[test]
fn choose_lone_light_pirate_is_run_from() {
    let s = Stop {
        ships: 1,
        fill_pct: 10,
        ..stop(false, 20_000)
    };
    assert_eq!(choose(&escape(), &s), Choice::Run);
}

#[test]
fn choose_worthless_cargo_and_no_ship_value_ties_to_the_safe_choice() {
    let t = EscapeTuning {
        ship_worth: 0,
        ..escape()
    };
    assert_eq!(choose(&t, &stop(false, 0)), Choice::Surrender);
    assert_eq!(choose(&t, &stop(true, 0)), Choice::Pay);
}

#[test]
fn choose_huge_values_do_not_overflow() {
    let t = EscapeTuning {
        ship_worth: u64::MAX,
        ..escape()
    };
    assert_eq!(choose(&t, &stop(true, u64::MAX)), Choice::Pay);
}

#[test]
fn choose_dumps_when_dumping_is_cheap_and_escape_is_hard() {
    // Running: 80% x 75% = 60%; dumping a tenth: 10% + 67% x 75% x 90%
    // = 55%; surrendering 90%.
    let t = EscapeTuning {
        dump_bonus_pct: 100,
        dump_share_pct: 10,
        destroy_pct: 0,
        ship_worth: 0,
        ..escape()
    };
    let s = Stop {
        ships: 6,
        surrender_pct: 90,
        ..stop(false, 1_000_000)
    };
    assert_eq!(choose(&t, &s), Choice::DumpAndRun);
}
