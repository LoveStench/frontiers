use super::*;

fn seen(world: u16, day: u32, short: u32) -> Sighting {
    Sighting {
        world,
        system: 0,
        day,
        stock: vec![1, 2],
        target: vec![3, 4],
        needed: 0,
        people: 1000,
        short,
        met_pct: 100,
        influence: Vec::new(),
        forces: Vec::new(),
        board: [0; 4],
    }
}

#[test]
fn learn_a_new_world_is_believed_without_news() {
    let mut b = Beliefs::new(3);
    assert!(b.learn(&seen(1, 5, 0b1), 9));
    assert_eq!(b.worlds[1].as_ref().map(|s| s.day), Some(5));
    assert!(b.heard.is_empty());
}

#[test]
fn learn_an_older_or_same_day_sighting_is_ignored() {
    let mut b = Beliefs::new(3);
    b.learn(&seen(1, 5, 0), 9);
    assert!(!b.learn(&seen(1, 4, 0b1), 9));
    assert!(!b.learn(&seen(1, 5, 0b1), 9));
    assert_eq!(b.worlds[1].as_ref().map(|s| s.short), Some(0));
}

#[test]
fn learn_a_world_outside_the_galaxy_is_ignored() {
    let mut b = Beliefs::new(3);
    assert!(!b.learn(&seen(7, 5, 0), 9));
}

#[test]
fn learn_a_newer_sighting_hears_shortages_begin_and_end() {
    let mut b = Beliefs::new(3);
    b.learn(&seen(2, 5, 0b01), 6);
    assert!(b.learn(&seen(2, 8, 0b10), 12));
    assert_eq!(
        b.heard,
        vec![
            Heard {
                world: 2,
                good: 0,
                began: false,
                seen_day: 8,
                learned_day: 12
            },
            Heard {
                world: 2,
                good: 1,
                began: true,
                seen_day: 8,
                learned_day: 12
            },
        ]
    );
}

#[test]
fn learn_all_counts_only_new_sightings() {
    let mut b = Beliefs::new(3);
    b.learn(&seen(0, 5, 0), 5);
    assert_eq!(
        b.learn_all(&[seen(0, 4, 0), seen(1, 4, 0), seen(2, 6, 0)], 7),
        2
    );
}

#[test]
fn heard_keeps_only_the_newest() {
    let mut b = Beliefs::new(1);
    b.learn(&seen(0, 0, 0), 0);
    for day in 1..=(HEARD_CAP as u32 + 5) {
        b.learn(&seen(0, day, day % 2), day);
    }
    assert_eq!(b.heard.len(), HEARD_CAP);
    assert_eq!(
        b.heard.last().map(|h| h.seen_day),
        Some(HEARD_CAP as u32 + 5)
    );
}

#[test]
fn age_counts_days_since_seen() {
    let mut b = Beliefs::new(2);
    b.learn(&seen(0, 5, 0), 5);
    assert_eq!(b.age(0, 12), Some(7));
    assert_eq!(b.age(1, 12), None);
}
