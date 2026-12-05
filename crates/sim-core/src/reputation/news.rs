//! Deeds and how word of them gets about (DESIGN.md §5c news): a world
//! reacts at once to a deed on its docks and keeps it in its log; a faction
//! learns the deeds done at a world when news of that world reaches its hub
//! (a sighting of the world dated `seen` brings every deed logged there
//! before that day). A deed in space is told by the crew that lived through
//! it, at the next world it docks at.

use serde::{Deserialize, Serialize};

use super::Reputation;
use crate::factions::INDEPENDENT;
use crate::hash::StateHasher;

/// One deed in a world's log. Deeds by one crew with one tag on one day
/// are merged into a `count`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deed {
    pub day: u32,
    pub crew: u32,
    pub tag: u8,
    pub count: u16,
    /// Whose world it was done in (faction index, or `INDEPENDENT` for an
    /// independent world or a deed told of): the faction it served.
    pub owner: u8,
}

impl Deed {
    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.day) << 32 | u64::from(self.crew));
        h.write_u64(u64::from(self.tag) << 24 | u64::from(self.count) << 8 | u64::from(self.owner));
    }
}

impl Reputation {
    /// `crew` did a deed tagged `tag` at world `w` on `day`: the world
    /// reacts now, and the deed waits in its log for news to carry off.
    pub fn deed(&mut self, crew: u32, tag: u8, w: u16, day: u32) {
        let k = usize::from(w);
        let Some(&owner) = self.owners.get(k) else {
            return;
        };
        let delta = self.delta(self.row(owner), tag, 1);
        let limit = (self.ceiling(tag), &self.tuning);
        self.worlds[k].shift(crew, delta, limit);
        self.log(w, (day, crew, tag), owner);
    }

    /// `crew`, docked at world `w` on `day`, tells of a deed tagged `tag`
    /// it did in space: logged for news only, serving no faction.
    pub fn tell(&mut self, crew: u32, tag: u8, w: u16, day: u32) {
        self.log(w, (day, crew, tag), INDEPENDENT);
    }

    /// News of world `w` dated `seen` reaches faction `f`'s hub: it learns
    /// every deed logged there before that day that it had not heard.
    pub fn hear(&mut self, f: usize, w: u16, seen: u32) {
        let k = usize::from(w);
        let Some(from) = self.heard.get(f).and_then(|r| r.get(k)).copied() else {
            return;
        };
        if seen <= from {
            return;
        }
        self.heard[f][k] = seen;
        let log = &self.logs[k];
        let start = log.partition_point(|d| d.day < from);
        let end = log.partition_point(|d| d.day < seen);
        for n in start..end {
            let d = self.logs[k][n];
            self.hear_deed(f, d);
        }
    }

    /// Faction `f` learns of deed `d`: its own weighing of it, plus its
    /// affinity's share of how the faction it served took it.
    fn hear_deed(&mut self, f: usize, d: Deed) {
        let fu8 = u8::try_from(f).unwrap_or(INDEPENDENT);
        let own = self.delta(self.row(fu8), d.tag, d.count);
        let served = usize::from(d.owner);
        let spill = if d.owner == INDEPENDENT || served == f || served >= self.factions.len() {
            0
        } else {
            let theirs = i64::from(self.delta(served, d.tag, d.count));
            let affinity = i64::from(self.affinity[f][served]);
            let pct = i64::from(self.tuning.spill_pct);
            i32::try_from(theirs * affinity / 100 * pct / 100).unwrap_or(0)
        };
        let limit = (self.ceiling(d.tag), &self.tuning);
        self.factions[f].shift(d.crew, own + spill, limit);
    }

    /// Adds a deed to world `w`'s log, merged with one by the same crew
    /// and tag that day.
    fn log(&mut self, w: u16, (day, crew, tag): (u32, u32, u8), owner: u8) {
        let Some(log) = self.logs.get_mut(usize::from(w)) else {
            return;
        };
        let same = log
            .iter_mut()
            .rev()
            .take_while(|d| d.day == day)
            .find(|d| d.crew == crew && d.tag == tag && d.owner == owner && d.count < u16::MAX);
        match same {
            Some(d) => d.count += 1,
            None => log.push(Deed {
                day,
                crew,
                tag,
                count: 1,
                owner,
            }),
        }
    }
}
