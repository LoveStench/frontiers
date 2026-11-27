//! Famines for the chronicle (DESIGN.md §16 item 6): a world whose people
//! have been dying of hunger or thirst (food and water met below the
//! population's decline line, §5b-3) for `famine_after_days` days in a row
//! is in famine; it ends once they have stopped dying for as long. The same
//! threshold on both sides keeps a famine from flickering on and off.
//! Ordinary shortages stay detail events.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::event::EventKind;

/// A world's current run of hunger (and, once declared, its recovery).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Spell {
    hungry_since: u32,
    declared: bool,
    /// Whether the famine (once declared) recurs within the repeat window.
    recurring: bool,
    /// The day it stopped losing people, while recovering from a famine.
    fed_since: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FamineWatch {
    after_days: u32,
    /// A famine within this many days of the world's last one is recurring.
    repeat_days: u32,
    /// The day each world's latest famine began.
    last_began: BTreeMap<u16, u32>,
    /// Worlds in a spell of hunger or recovering from a famine.
    spells: BTreeMap<u16, Spell>,
}

impl FamineWatch {
    #[must_use]
    pub fn new(after_days: u32, repeat_days: u32) -> Self {
        Self {
            after_days,
            repeat_days,
            last_began: BTreeMap::new(),
            spells: BTreeMap::new(),
        }
    }

    /// Takes in which worlds are losing people to hunger today (by world
    /// index); returns any famines that began or ended.
    pub fn daily(&mut self, hungry: &[bool], today: u32) -> Vec<EventKind> {
        let mut out = Vec::new();
        for (w, &is_hungry) in hungry.iter().enumerate() {
            let world = u16::try_from(w).unwrap_or(u16::MAX);
            if is_hungry {
                self.hungry(world, today, &mut out);
            } else if self.spells.contains_key(&world) {
                self.fed(world, today, &mut out);
            }
        }
        out
    }

    fn hungry(&mut self, world: u16, today: u32, out: &mut Vec<EventKind>) {
        let spell = self.spells.entry(world).or_insert(Spell {
            hungry_since: today,
            declared: false,
            recurring: false,
            fed_since: None,
        });
        spell.fed_since = None;
        if !spell.declared && today.saturating_sub(spell.hungry_since) >= self.after_days {
            spell.declared = true;
            let last = self.last_began.insert(world, today);
            spell.recurring = last.is_some_and(|d| today.saturating_sub(d) < self.repeat_days);
            out.push(EventKind::FamineBegan {
                world,
                recurring: spell.recurring,
            });
        }
    }

    fn fed(&mut self, world: u16, today: u32, out: &mut Vec<EventKind>) {
        let Some(spell) = self.spells.get_mut(&world) else {
            return;
        };
        if !spell.declared {
            self.spells.remove(&world);
            return;
        }
        let since = *spell.fed_since.get_or_insert(today);
        if today.saturating_sub(since) >= self.after_days {
            let days = since.saturating_sub(spell.hungry_since);
            let recurring = spell.recurring;
            self.spells.remove(&world);
            out.push(EventKind::FamineEnded {
                world,
                days,
                recurring,
            });
        }
    }
}

#[cfg(test)]
mod tests;
