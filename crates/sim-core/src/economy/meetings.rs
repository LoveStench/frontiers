//! Crews meeting at a planet (DESIGN.md §5c, Draft 75): crews docked where
//! another crew does a notable deed see it and judge it by their own
//! values, and a crew docking swaps pirate reports and board summaries with
//! each crew docked there that it likes and that likes it back.

use super::Economy;
use super::trader::{HeardBoard, Trader};

/// The traders docked at each world: rebuilt each hour and added to as
/// they dock, so it may list traders since gone (check before use). A
/// cache, not state: saves leave it out and it always compares equal.
#[derive(Debug, Clone, Default)]
pub struct DockIndex(Vec<Vec<u32>>);

impl PartialEq for DockIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for DockIndex {}

impl Economy {
    /// Trader `i`'s crew, present at world `w`, did a deed tagged `tag`:
    /// every other crew docked there sees it.
    pub(super) fn witnessed(&mut self, i: usize, w: u16, tag: u8) {
        if !self.crews.notices(tag) {
            return;
        }
        if self.docked.0.len() != self.worlds.len() {
            self.index_docked();
        }
        let doer = (slot(i), self.traders[i].crew);
        let listed = self
            .docked
            .0
            .get(usize::from(w))
            .map_or(&[][..], Vec::as_slice);
        if listed.len() < 2 && listed.first().is_none_or(|&j| j as usize == i) {
            return;
        }
        let watchers: Vec<(u32, [i32; 2])> = listed
            .iter()
            .filter(|&&j| j as usize != i)
            .filter_map(|&j| self.traders.get(j as usize).map(|t| (j, t)))
            .filter(|(_, t)| t.docked_world() == Some(w))
            .map(|(j, t)| (j, t.alignment))
            .collect();
        self.crews.witness(doer, tag, &watchers, self.day);
    }

    /// Lists every docked trader under its world (after a load, or in
    /// tests; docking keeps it up to date from then on).
    pub(crate) fn index_docked(&mut self) {
        let index = &mut self.docked.0;
        index.resize_with(self.worlds.len(), Vec::new);
        for list in index.iter_mut() {
            list.clear();
        }
        for (i, t) in self.traders.iter().enumerate() {
            let k = t.docked_world().map(usize::from);
            if let Some(list) = k.and_then(|k| index.get_mut(k)) {
                list.push(u32::try_from(i).unwrap_or(u32::MAX));
            }
        }
    }

    /// Trader `i` has docked at world `w`: it joins the world's list, and
    /// once the list is long, traders that have left are dropped from it.
    pub(super) fn note_docked(&mut self, i: usize, w: u16) {
        if self.docked.0.len() != self.worlds.len() {
            self.index_docked();
        }
        let k = usize::from(w);
        let Some(list) = self.docked.0.get_mut(k) else {
            return;
        };
        if list.len() >= PRUNE_AT {
            let traders = &self.traders;
            list.retain(|&j| traders.get(j as usize).and_then(Trader::docked_world) == Some(w));
        }
        if !list.contains(&slot(i)) {
            list.push(slot(i));
        }
    }

    /// Trader `i`, just docked at world `w`, swaps news with each crew
    /// docked there that it and that crew both like.
    pub(super) fn gossip(&mut self, i: usize, w: u16) {
        let me = (slot(i), self.traders[i].crew);
        let listed = self
            .docked
            .0
            .get(usize::from(w))
            .map_or(&[][..], Vec::as_slice);
        if listed.len() < 2 {
            return;
        }
        let traders = &self.traders;
        let friends: Vec<usize> = listed
            .iter()
            .filter(|&&j| j != me.0)
            .filter_map(|&j| traders.get(j as usize).map(|t| (j, t)))
            .filter(|(_, t)| t.docked_world() == Some(w))
            .map(|(j, t)| (j, t.crew))
            .filter(|&other| self.crews.friends(me, other))
            .map(|(j, _)| j as usize)
            .collect();
        for j in friends {
            self.swap_news(i, j);
            self.crews.gossiped();
        }
    }

    /// Traders `a` and `b` each learn the other's pirate reports and its
    /// newer board summaries.
    fn swap_news(&mut self, a: usize, b: usize) {
        let today = self.day;
        let (from_a, from_b) = (news_of(&self.traders[a]), news_of(&self.traders[b]));
        self.traders[a].hear_news(&from_b, today);
        self.traders[b].hear_news(&from_a, today);
    }
}

/// What one crew tells a friend: (system, avoid until) for each pirate
/// report, and its freshest board summary of each world it remembers.
pub(super) struct News {
    raids: Vec<(u16, u32)>,
    boards: Vec<HeardBoard>,
}

fn news_of(t: &Trader) -> News {
    News {
        raids: t.avoid.clone(),
        boards: t
            .memory
            .iter()
            .filter_map(|s| t.board_of(s.world).map(|(b, day)| (s.world, b, day)))
            .collect(),
    }
}

impl Trader {
    /// Hears a friend's news on `today`: steers clear of the systems it
    /// reports, and keeps each board summary newer than its own for a
    /// world it remembers (dropping heard ones its sightings have passed).
    fn hear_news(&mut self, news: &News, today: u32) {
        for &(s, until) in &news.raids {
            self.hear_of_raid(s, today, until);
        }
        for &(world, board, day) in &news.boards {
            let newer = self.board_of(world).is_some_and(|(_, mine)| mine < day);
            if newer {
                self.heard_boards.retain(|b| b.0 != world);
                self.heard_boards.push((world, board, day));
            }
        }
        let memory = &self.memory;
        self.heard_boards.retain(|b| {
            let seen = memory.iter().find(|s| s.world == b.0);
            seen.is_some_and(|s| s.day < b.2)
        });
    }
}

/// A world's list of docked traders is pruned of those gone once it is
/// this long.
const PRUNE_AT: usize = 8;

/// Trader index `i` as a slot number.
fn slot(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
