use sim_data::Content;

use super::super::Count;
use super::*;

const ALIGNED: [i32; 2] = [0, 0];
const PRINCIPLED: [i32; 2] = [1000, 0];
const MERCENARY: [i32; 2] = [-1000, 0];

fn tag(id: &str) -> u8 {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    content.reputation.tag(id).unwrap_or(u8::MAX)
}

/// Crews 0..n, crew k in slot k.
fn crews(n: u32) -> Crews {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut c = Crews::of_content(&content, 1);
    for id in 0..n {
        c.found(id, (id, 0), 0);
    }
    c
}

/// Crew `k` in slot `k`.
fn at(k: u32) -> (u32, u32) {
    (k, k)
}

fn met(c: &Crews, k: u32) -> Vec<Met> {
    c.met_of(at(k)).to_vec()
}

#[test]
fn witness_principled_crew_dislikes_a_smuggler() {
    let mut c = crews(2);
    c.witness(at(0), tag("smuggle"), &[(1, PRINCIPLED)], 3);
    assert!(c.opinion(at(1), 0) < 0, "{}", c.opinion(at(1), 0));
}

#[test]
fn witness_mercenary_crew_admires_a_smuggler() {
    let mut c = crews(2);
    c.witness(at(0), tag("smuggle"), &[(1, MERCENARY)], 3);
    assert!(c.opinion(at(1), 0) > 0, "{}", c.opinion(at(1), 0));
}

#[test]
fn witness_doer_does_not_judge_itself() {
    let mut c = crews(1);
    c.witness(at(0), tag("aid"), &[(0, ALIGNED)], 3);
    assert!(met(&c, 0).is_empty());
}

#[test]
fn witness_trade_goes_unnoticed() {
    let mut c = crews(2);
    let before = c.clone();
    c.witness(at(0), tag("trade"), &[(1, ALIGNED)], 3);
    assert_eq!(c, before);
}

#[test]
fn witness_records_the_day_and_slot_they_met() {
    let mut c = crews(2);
    c.witness(at(0), tag("aid"), &[(1, ALIGNED)], 3);
    c.witness(at(0), tag("aid"), &[(1, ALIGNED)], 8);
    let m = met(&c, 1);
    assert_eq!(m.len(), 1);
    assert_eq!((m[0].crew, m[0].slot, m[0].day), (0, 0, 8));
    assert_eq!(c.stats.witnessed, 2);
}

#[test]
fn witness_slot_with_a_new_crew_forgets_the_old_ones_opinions() {
    let mut c = crews(2);
    c.witness(at(0), tag("aid"), &[(1, ALIGNED)], 3);
    c.died(1, 4);
    c.found(9, (1, 0), 5);
    assert!(c.met_of((1, 9)).is_empty());
    assert!(c.met_of(at(1)).is_empty());
}

#[test]
fn judge_full_list_pushes_out_the_weakest() {
    let mut c = crews(20);
    c.opinion.cap = 2;
    let rescue = tag("rescue");
    c.judge(at(0), at(1), (rescue, 100), 1);
    c.judge(at(0), at(2), (rescue, 10), 2);
    c.judge(at(0), at(3), (rescue, 50), 3);
    let crews: Vec<u32> = met(&c, 0).iter().map(|m| m.crew).collect();
    assert_eq!(crews, vec![1, 3]);
}

#[test]
fn judge_zero_weight_adds_nobody() {
    let mut c = crews(2);
    c.judge(at(0), at(1), (tag("rescue"), 0), 1);
    assert!(met(&c, 0).is_empty());
}

#[test]
fn judge_wrong_crew_for_the_slot_changes_nothing() {
    let mut c = crews(2);
    let before = c.clone();
    c.judge((0, 7), at(1), (tag("rescue"), 100), 1);
    assert_eq!(c, before);
}

#[test]
fn judge_stops_at_the_tags_ceiling() {
    let mut c = crews(2);
    let aid = tag("aid");
    for day in 0..200 {
        c.judge(at(0), at(1), (aid, 100), day);
    }
    let ceiling = c.tags[usize::from(aid)].1;
    assert_eq!(c.opinion(at(0), 1), ceiling);
}

#[test]
fn daily_drifts_toward_neutral_and_forgets_at_zero() {
    let mut c = crews(2);
    c.judge(at(0), at(1), (tag("defy"), 40), 1);
    let v = c.opinion(at(0), 1);
    assert!(v > 0 && v < c.standing.tiers[0], "{v}");
    c.opinion.drift_days = 1;
    for day in 0..v {
        c.daily(day.cast_unsigned());
    }
    assert!(met(&c, 0).is_empty());
}

#[test]
fn daily_drifts_only_every_drift_days() {
    let mut c = crews(2);
    c.opinion.drift_days = 10;
    c.judge(at(0), at(1), (tag("defy"), 40), 1);
    let v = c.opinion(at(0), 1);
    for day in 1..10 {
        c.daily(day);
    }
    assert_eq!(c.opinion(at(0), 1), v);
    c.daily(10);
    assert_eq!(c.opinion(at(0), 1), v - 1);
}

#[test]
fn daily_never_drifts_back_across_a_tier() {
    let mut c = crews(2);
    c.judge(at(0), at(1), (tag("rescue"), 100), 1);
    let reached = tier(c.opinion(at(0), 1), &c.standing);
    assert!(reached >= 1);
    let floor = c.standing.tiers[usize::from(reached.unsigned_abs()) - 1];
    for day in 0..100_000 {
        c.daily(day);
    }
    assert_eq!(c.opinion(at(0), 1), floor);
}

#[test]
fn liked_lists_crews_at_the_gossip_tier_with_their_slots() {
    let mut c = crews(3);
    c.rescued(at(0), at(1), 1);
    c.judge(at(0), at(2), (tag("defy"), 10), 1);
    assert_eq!(c.liked(at(0)), vec![at(1)]);
}

#[test]
fn friends_needs_both_ways() {
    let mut c = crews(2);
    c.rescued(at(0), at(1), 1);
    assert!(!c.friends(at(0), at(1)));
    c.rescued(at(1), at(0), 2);
    assert!(c.friends(at(0), at(1)) && c.friends(at(1), at(0)));
    assert_eq!(c.get(0).map(|r| r.count(Count::RescuesGiven)), Some(1));
}

#[test]
fn friends_self_is_never_a_friend() {
    let c = crews(1);
    assert!(!c.friends(at(0), at(0)));
}

#[test]
fn tier_counts_counts_each_opinion_once() {
    let mut c = crews(3);
    c.rescued(at(0), at(1), 1);
    c.witness(at(2), tag("smuggle"), &[(0, PRINCIPLED)], 1);
    let counts = c.tier_counts();
    assert_eq!(counts.iter().sum::<u64>(), 2);
    let liked = tier(c.opinion(at(0), 1), &c.standing);
    assert!(liked > 0);
    let k = usize::from(liked.unsigned_abs()) + TIERS;
    assert_eq!(counts[k], 1);
}
