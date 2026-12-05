use super::*;

const FED: usize = 0;
const MERCHANTS: usize = 1;
const CREW: u32 = 7;

/// Two factions, the independents, four worlds: world 0 held by the
/// Federation, world 1 by the Merchants, 2 and 3 independent. One tag
/// ("trade", index 0 here) of size 100 and ceiling 1000, weighed 50 by the
/// Federation, 20 by the Merchants and 10 by the independents; the
/// Federation's affinity for the Merchants is 40.
fn fixed() -> Reputation {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let ids = vec!["federation".to_owned(), "merchants".to_owned()];
    let mut r = Reputation::new(&content, &ids, 4, 1);
    r.tags = vec![TagDef {
        size: 100,
        ceiling: 1000,
        principled: 100,
        merciful: -50,
    }];
    r.values = vec![vec![50], vec![20], vec![10]];
    r.affinity = vec![vec![0, 40], vec![0, 0]];
    r.tuning.spill_pct = 50;
    r.tuning.drift_per_day = 1;
    r.set_owners(&[0, 1, INDEPENDENT, INDEPENDENT]);
    r
}

#[test]
fn deed_world_reacts_at_once_with_its_holders_values() {
    let mut r = fixed();
    r.deed(CREW, 0, 0, 5);
    assert_eq!(r.worlds[0].get(CREW), 50);
    r.deed(CREW, 0, 2, 5);
    assert_eq!(r.worlds[2].get(CREW), 10);
}

#[test]
fn deed_faction_does_not_hear_without_news() {
    let mut r = fixed();
    r.deed(CREW, 0, 0, 5);
    assert_eq!(r.factions[FED].get(CREW), 0);
}

#[test]
fn hear_brings_deeds_before_the_sighting_day() {
    let mut r = fixed();
    r.deed(CREW, 0, 0, 5);
    r.hear(FED, 0, 6);
    assert_eq!(r.factions[FED].get(CREW), 50);
}

#[test]
fn hear_leaves_deeds_of_the_sighting_day_for_later_news() {
    let mut r = fixed();
    r.deed(CREW, 0, 0, 5);
    r.hear(FED, 0, 5);
    assert_eq!(r.factions[FED].get(CREW), 0);
    r.hear(FED, 0, 6);
    assert_eq!(r.factions[FED].get(CREW), 50);
}

#[test]
fn hear_same_news_twice_counts_once() {
    let mut r = fixed();
    r.deed(CREW, 0, 0, 5);
    r.hear(FED, 0, 6);
    r.hear(FED, 0, 6);
    r.hear(FED, 0, 4);
    assert_eq!(r.factions[FED].get(CREW), 50);
}

#[test]
fn hear_deed_in_anothers_world_spills_by_affinity() {
    let mut r = fixed();
    r.deed(CREW, 0, 1, 5);
    r.hear(FED, 1, 6);
    // Own 50, plus the Merchants' 20 x 40 % affinity x 50 % spill = 4.
    assert_eq!(r.factions[FED].get(CREW), 54);
}

#[test]
fn hear_rival_spill_cools_the_hearer() {
    let mut r = fixed();
    r.affinity[FED][MERCHANTS] = -100;
    r.values[FED] = vec![0];
    r.deed(CREW, 0, 1, 5);
    r.hear(FED, 1, 6);
    assert_eq!(r.factions[FED].get(CREW), -10);
}

#[test]
fn tell_serves_no_faction_and_moves_no_world() {
    let mut r = fixed();
    r.tell(CREW, 0, 1, 5);
    assert_eq!(r.worlds[1].get(CREW), 0);
    r.hear(FED, 1, 6);
    assert_eq!(r.factions[FED].get(CREW), 50);
}

#[test]
fn log_merges_one_crews_deeds_of_a_day() {
    let mut r = fixed();
    r.deed(CREW, 0, 0, 5);
    r.deed(CREW + 1, 0, 0, 5);
    r.deed(CREW, 0, 0, 5);
    assert_eq!(r.logs[0].len(), 2);
    assert_eq!(r.logs[0][0].count, 2);
    r.hear(FED, 0, 6);
    // Two deeds heard as one entry of count 2: 100, untapered.
    assert_eq!(r.factions[FED].get(CREW), 100);
}

#[test]
fn daily_forgets_deeds_older_than_the_log() {
    let mut r = fixed();
    r.tuning.log_days = 10;
    r.deed(CREW, 0, 0, 5);
    r.daily(16);
    assert!(r.logs[0].is_empty());
    r.hear(FED, 0, 17);
    assert_eq!(r.factions[FED].get(CREW), 0);
}

#[test]
fn daily_keeps_deeds_inside_the_log() {
    let mut r = fixed();
    r.tuning.log_days = 10;
    r.deed(CREW, 0, 0, 5);
    r.daily(15);
    assert_eq!(r.logs[0].len(), 1);
}

#[test]
fn daily_drifts_every_holder() {
    let mut r = fixed();
    r.deed(CREW, 0, 0, 5);
    r.daily(6);
    assert_eq!(r.worlds[0].get(CREW), 49);
}

#[test]
fn refuses_at_world_anathema() {
    let mut r = fixed();
    r.worlds[2].set(CREW, -800);
    assert!(r.refuses(CREW, 2));
    assert!(!r.refuses(CREW, 3));
    assert!(!r.refuses(CREW + 1, 2));
}

#[test]
fn refuses_at_every_world_of_a_blacklisting_faction() {
    let mut r = fixed();
    r.factions[FED].set(CREW, -900);
    assert!(r.refuses(CREW, 0));
    assert!(!r.refuses(CREW, 1));
    assert!(!r.refuses(CREW, 2));
}

#[test]
fn refuses_not_at_marked() {
    let mut r = fixed();
    r.worlds[0].set(CREW, -799);
    r.factions[FED].set(CREW, -799);
    assert!(!r.refuses(CREW, 0));
}

#[test]
fn price_pct_follows_the_worlds_tier() {
    let mut r = fixed();
    r.tuning.price_pct = [0, 10, 5, 0, -2, -4, -6];
    assert_eq!(r.price_pct(CREW, 0), 0);
    r.worlds[0].set(CREW, 150);
    assert_eq!(r.price_pct(CREW, 0), -2);
    r.worlds[0].set(CREW, 850);
    assert_eq!(r.price_pct(CREW, 0), -6);
    r.worlds[0].set(CREW, -450);
    assert_eq!(r.price_pct(CREW, 0), 10);
}

#[test]
fn lift_sure_brings_a_blacklisted_crew_back_to_marked() {
    let mut r = fixed();
    r.tuning.lift_pct = 100;
    r.factions[FED].set(CREW, -950);
    r.factions[FED].set(CREW + 1, -500);
    r.lift(0);
    assert_eq!(r.faction_tier(CREW, 0), -2);
    assert_eq!(r.factions[FED].get(CREW + 1), -500);
}

#[test]
fn lift_never_leaves_the_blacklist() {
    let mut r = fixed();
    r.tuning.lift_pct = 0;
    r.factions[FED].set(CREW, -950);
    r.lift(0);
    assert_eq!(r.factions[FED].get(CREW), -950);
}

#[test]
fn lift_unknown_faction_is_ignored() {
    let mut r = fixed();
    r.lift(200);
    assert!(r.factions.iter().all(|o| o.of.is_empty()));
}

#[test]
fn align_moves_each_axis_by_the_tags_share() {
    let r = fixed();
    let mut a = [0, 0];
    r.align(&mut a, 0);
    assert_eq!(a, [100, -50]);
}

#[test]
fn align_unknown_tag_changes_nothing() {
    let r = fixed();
    let mut a = [30, -30];
    r.align(&mut a, 9);
    assert_eq!(a, [30, -30]);
}

#[test]
fn faction_tier_counts_by_tier() {
    let mut r = fixed();
    r.factions[FED].set(1, 150);
    r.factions[FED].set(2, -850);
    r.factions[MERCHANTS].set(1, 50);
    let counts = r.faction_tier_counts(&[1, 2]);
    assert_eq!(counts, [1, 0, 0, 1, 1, 0, 0]);
}

#[test]
fn faction_tier_counts_leave_out_crews_not_listed() {
    let mut r = fixed();
    r.factions[FED].set(1, 150);
    r.factions[FED].set(2, -850);
    assert_eq!(r.faction_tier_counts(&[2]), [1, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn worlds_refusing_counts_worlds_with_an_anathema() {
    let mut r = fixed();
    r.worlds[1].set(CREW, -800);
    r.worlds[2].set(CREW, -500);
    assert_eq!(r.worlds_refusing(), 1);
}

#[test]
fn new_reads_real_content_values() {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let ids = vec!["merchants".to_owned()];
    let r = Reputation::new(&content, &ids, 2, 1);
    let trade = usize::from(r.known.trade);
    assert_eq!(
        r.values[0][trade],
        content.factions["merchants"].values["trade"]
    );
    assert_eq!(r.values[1][trade], content.reputation.independent["trade"]);
}
