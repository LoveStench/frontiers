use super::*;
use crate::event::EventId;
use crate::time::Tick;

fn event(id: u64, tick: u64, kind: EventKind) -> Event {
    Event {
        id: EventId(id),
        tick: Tick(tick),
        kind,
    }
}

fn famine(world: u16) -> EventKind {
    EventKind::ShortageBegan { world, good: 1 }
}

fn is_famine(k: &EventKind) -> bool {
    matches!(k, EventKind::ShortageBegan { good: 1, .. })
}

#[test]
fn absorb_keeps_headlines_in_the_chronicle() {
    let mut h = History::default();
    h.absorb(
        vec![event(0, 5, famine(3)), event(1, 6, EventKind::BubbleOpened)],
        is_famine,
    );
    assert_eq!(h.chronicle.len(), 1);
    assert_eq!(h.chronicle[0].kind, famine(3));
}

#[test]
fn absorb_counts_every_event_by_kind_in_its_decade() {
    let mut h = History::default();
    let late = TICKS_PER_DECADE + 1;
    h.absorb(
        vec![
            event(0, 1, famine(1)),
            event(1, 2, famine(2)),
            event(2, 3, EventKind::BubbleOpened),
            event(3, late, famine(1)),
        ],
        is_famine,
    );
    assert_eq!(h.decades.len(), 2);
    assert_eq!(h.decades[0].decade, 0);
    let famine_code = famine(0).code();
    let bubble_code = EventKind::BubbleOpened.code();
    let mut want = vec![(famine_code, 2), (bubble_code, 1)];
    want.sort_unstable();
    assert_eq!(h.decades[0].counts, want);
    assert_eq!(h.decades[1].counts, vec![(famine_code, 1)]);
}

#[test]
fn absorb_nothing_changes_nothing() {
    let mut h = History::default();
    h.absorb(Vec::new(), is_famine);
    assert_eq!(h, History::default());
}
