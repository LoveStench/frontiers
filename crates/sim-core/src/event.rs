//! Append-only truth log of typed events with stable IDs (DESIGN.md §16).
//! Compaction by age arrives with history (Stage 12).

use serde::{Deserialize, Serialize};

use crate::hash::StateHasher;
use crate::time::Tick;

/// Stable, sequential event identifier. Never reused.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct EventId(pub u64);

/// What happened. Toy-sim events for Stage 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    /// Two drifters ended an hour on the same cell.
    DriftersMet { a: u32, b: u32 },
    /// A drifter crossed the border line in the middle of the grid.
    BorderCrossed { drifter: u32, eastward: bool },
}

impl EventKind {
    fn hash_into(&self, h: &mut StateHasher) {
        match self {
            EventKind::DriftersMet { a, b } => {
                h.write_u64(1);
                h.write_u64(u64::from(*a));
                h.write_u64(u64::from(*b));
            }
            EventKind::BorderCrossed { drifter, eastward } => {
                h.write_u64(2);
                h.write_u64(u64::from(*drifter));
                h.write_u64(u64::from(*eastward));
            }
        }
    }
}

/// One logged event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub tick: Tick,
    pub kind: EventKind,
}

/// The append-only log. Keeps a running digest so hashing it is O(1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventLog {
    events: Vec<Event>,
    next_id: u64,
    digest: u64,
}

impl Default for EventLog {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            next_id: 0,
            digest: StateHasher::new().state(),
        }
    }
}

impl EventLog {
    /// Appends an event and returns its ID.
    pub fn push(&mut self, tick: Tick, kind: EventKind) -> EventId {
        let id = EventId(self.next_id);
        self.next_id += 1;
        let mut h = StateHasher::from_state(self.digest);
        h.write_u64(id.0);
        h.write_u64(tick.0);
        kind.hash_into(&mut h);
        self.digest = h.state();
        self.events.push(Event { id, tick, kind });
        id
    }

    /// Number of events ever logged.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.next_id
    }

    /// Whether nothing has been logged.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.next_id == 0
    }

    /// Events with an ID at or after `from`, oldest first.
    #[must_use]
    pub fn since(&self, from: EventId) -> &[Event] {
        let start = self.events.partition_point(|e| e.id < from);
        &self.events[start..]
    }

    /// Feeds the log's running digest into a state hash.
    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(self.next_id);
        h.write_u64(self.digest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn met() -> EventKind {
        EventKind::DriftersMet { a: 1, b: 2 }
    }

    #[test]
    fn event_log_ids_are_sequential() {
        let mut log = EventLog::default();
        assert_eq!(log.push(Tick::ZERO, met()), EventId(0));
        assert_eq!(log.push(Tick::ZERO, met()), EventId(1));
    }

    #[test]
    fn event_log_empty_has_len_zero() {
        let log = EventLog::default();
        assert!(log.is_empty());
        assert_eq!(log.len(), 0);
    }

    #[test]
    fn event_log_since_returns_tail() {
        let mut log = EventLog::default();
        for _ in 0..5 {
            log.push(Tick::ZERO, met());
        }
        let tail = log.since(EventId(3));
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[0].id, EventId(3));
    }

    #[test]
    fn event_log_digest_changes_with_content() {
        let mut a = EventLog::default();
        let mut b = EventLog::default();
        a.push(Tick::ZERO, met());
        b.push(Tick::ZERO, EventKind::DriftersMet { a: 1, b: 3 });
        assert_ne!(a.digest, b.digest);
    }

    #[test]
    fn event_log_since_past_end_is_empty() {
        let mut log = EventLog::default();
        log.push(Tick::ZERO, met());
        assert!(log.since(EventId(10)).is_empty());
    }
}
