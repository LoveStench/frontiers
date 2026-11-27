//! History compaction (DESIGN.md §16 item 6): the truth log keeps full
//! detail for a while (`history.full_detail_days`); older events fold into
//! per-decade counts, except headlines, which form the chronicle and are
//! kept forever.

use serde::{Deserialize, Serialize};

use crate::event::{Event, EventKind};
use crate::time::{DAYS_PER_YEAR, HOURS_PER_DAY, TICKS_PER_HOUR};

/// Ticks in a decade of game time.
pub const TICKS_PER_DECADE: u64 = 10 * DAYS_PER_YEAR * HOURS_PER_DAY * TICKS_PER_HOUR;

/// How many events of each kind happened in one decade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecadeCounts {
    /// Decade index from the start of the run (0 = years 0-9).
    pub decade: u32,
    /// `(event code, count)`, by code.
    pub counts: Vec<(u64, u64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    /// Headline events, oldest first, kept forever.
    pub chronicle: Vec<Event>,
    /// Per-decade counts of everything compacted, oldest first.
    pub decades: Vec<DecadeCounts>,
}

impl History {
    /// Takes in events leaving the detailed log: headlines join the
    /// chronicle; every event is counted in its decade.
    pub fn absorb(&mut self, events: Vec<Event>, headline: impl Fn(&EventKind) -> bool) {
        for event in events {
            self.count(&event);
            if headline(&event.kind) {
                self.chronicle.push(event);
            }
        }
    }

    fn count(&mut self, event: &Event) {
        let decade = u32::try_from(event.tick.0 / TICKS_PER_DECADE).unwrap_or(u32::MAX);
        if self.decades.last().is_none_or(|d| d.decade != decade) {
            self.decades.push(DecadeCounts {
                decade,
                counts: Vec::new(),
            });
        }
        let Some(d) = self.decades.last_mut() else {
            return;
        };
        let code = event.kind.code();
        match d.counts.binary_search_by_key(&code, |(c, _)| *c) {
            Ok(i) => d.counts[i].1 += 1,
            Err(i) => d.counts.insert(i, (code, 1)),
        }
    }
}

#[cfg(test)]
mod tests;
