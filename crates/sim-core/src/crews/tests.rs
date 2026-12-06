use super::*;

fn crews() -> Crews {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Crews::of_content(&content, 1)
}

fn founded(n: u32) -> Crews {
    let mut c = crews();
    for id in 0..n {
        c.found(id, (id, 3), 0);
    }
    c
}

fn fate(c: &Crews, crew: u32) -> Option<Fate> {
    c.get(crew).map(|r| r.fate)
}

#[test]
fn found_names_come_from_the_lists() {
    let c = founded(50);
    for r in &c.records {
        assert!(r.name[0] < c.name_lens[0] && r.name[1] < c.name_lens[1]);
        assert!(r.ship[0] < c.name_lens[2] && r.ship[1] < c.name_lens[3]);
    }
}

#[test]
fn found_same_seed_gives_same_names() {
    assert_eq!(founded(20).records, founded(20).records);
}

#[test]
fn found_seats_the_crew_in_its_slot() {
    let mut c = crews();
    c.found(4, (2, 9), 12);
    assert_eq!(c.live.get(2).map(|l| l.crew), Some(4));
    assert_eq!(c.get(4).map(|r| r.slot), Some(2));
}

#[test]
fn found_records_where_and_when() {
    let mut c = crews();
    c.found(4, (4, 9), 12);
    let r = c.get(4).unwrap_or_else(|| panic!("no record"));
    assert_eq!((r.home, r.founded, r.fate), (9, 12, Fate::Active));
}

#[test]
fn found_keeps_records_sorted_by_crew() {
    let mut c = crews();
    c.found(5, (5, 0), 0);
    c.found(2, (2, 0), 0);
    let ids: Vec<u32> = c.records.iter().map(|r| r.crew).collect();
    assert_eq!(ids, vec![2, 5]);
}

#[test]
fn count_adds_one() {
    let mut c = founded(1);
    c.count(0, Count::Escapes);
    c.count(0, Count::Escapes);
    assert_eq!(c.get(0).map(|r| r.count(Count::Escapes)), Some(2));
}

#[test]
fn count_unknown_crew_changes_nothing() {
    let mut c = founded(1);
    let before = c.clone();
    c.count(99, Count::Escapes);
    assert_eq!(c, before);
}

#[test]
fn lost_then_new_ship_is_active_again() {
    let mut c = founded(1);
    c.lost(0, 7, 30);
    assert_eq!(fate(&c, 0), Some(Fate::Lost { day: 30, system: 7 }));
    c.new_ship(0);
    assert_eq!(fate(&c, 0), Some(Fate::Active));
}

#[test]
fn died_keeps_where_it_was_lost_and_drops_opinions() {
    let mut c = founded(2);
    c.rescued((0, 0), (1, 1), 1);
    c.lost(0, 7, 30);
    c.died(0, 40);
    let r = c.get(0).unwrap_or_else(|| panic!("no record"));
    assert_eq!(r.fate, Fate::Dead { day: 40, system: 7 });
    assert!(c.met_of((0, 0)).is_empty());
    assert_eq!(c.stats.died, 1);
}

#[test]
fn died_beyond_dead_kept_drops_the_oldest_plain_records() {
    let mut c = founded(5);
    c.record.dead_kept = 2;
    for crew in 0..4 {
        c.died(crew, 10 + crew);
    }
    let kept: Vec<u32> = c.records.iter().map(|r| r.crew).collect();
    assert_eq!(kept, vec![2, 3, 4]);
}

#[test]
fn died_notable_records_are_always_kept() {
    let mut c = founded(4);
    c.record.dead_kept = 0;
    c.record.notable_contracts = 2;
    c.count(0, Count::RescuesGiven);
    c.count(1, Count::ContractsDone);
    c.count(1, Count::ContractsDone);
    for crew in 0..3 {
        c.died(crew, 5);
    }
    let kept: Vec<u32> = c.records.iter().map(|r| r.crew).collect();
    assert_eq!(kept, vec![0, 1, 3]);
}

#[test]
fn living_counts_records_not_dead() {
    let mut c = founded(3);
    c.lost(1, 0, 1);
    c.died(2, 1);
    assert_eq!(c.living(), 2);
}

#[test]
fn rescued_counts_both_and_likes_the_rescuer() {
    let mut c = founded(2);
    c.rescued((0, 0), (1, 1), 9);
    assert_eq!(c.get(0).map(|r| r.count(Count::RescuesReceived)), Some(1));
    assert_eq!(c.get(1).map(|r| r.count(Count::RescuesGiven)), Some(1));
    let liked = c.opinion((0, 0), 1);
    assert!(liked >= c.standing.tiers[0], "{liked}");
    assert_eq!(c.opinion((1, 1), 0), 0);
}

#[test]
fn notices_trade_never_rescue_always() {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let c = crews();
    let tag = |id: &str| content.reputation.tag(id).unwrap_or(u8::MAX);
    assert!(!c.notices(tag("trade")));
    assert!(c.notices(tag("rescue")));
}

#[test]
fn names_reads_the_lists() {
    let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut c = crews();
    c.found(0, (0, 0), 0);
    let r = c.get(0).unwrap_or_else(|| panic!("no record")).clone();
    let n = &content.crews.names;
    let (crew, ship) = r.names(n);
    assert!(crew.starts_with(&n.crew[usize::from(r.name[0])]));
    assert!(ship.ends_with(&n.ship_second[usize::from(r.ship[1])]));
}
