//! Hegemony in truth (DESIGN.md §8.1): each faction's true hegemony score,
//! measured daily from who holds what, and who the hegemon is. The score
//! is the public rule in `sim_beliefs::hegemony`; factions judge it from
//! their own beliefs, while this record feeds the chronicle and the sweep.

use serde::{Deserialize, Serialize};
use sim_beliefs::hegemony::{self, Measures};
use sim_data::factions::FactionTuning;

use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::INDEPENDENT;
use crate::galaxy::Galaxy;
use crate::hash::StateHasher;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HegemonyWatch {
    /// Each faction's true score today, %.
    pub scores: Vec<u32>,
    /// The day each faction's current run at the threshold or more began.
    pub above_since: Vec<Option<u32>>,
    /// The hegemon, and the day it became one.
    pub hegemon: Option<(u8, u32)>,
}

impl HegemonyWatch {
    #[must_use]
    pub fn new(factions: usize) -> Self {
        Self {
            scores: vec![0; factions],
            above_since: vec![None; factions],
            hegemon: None,
        }
    }

    /// A new run's watch, scored on who holds what at the start (no fleets
    /// yet), so the scores are right from day 0.
    #[must_use]
    pub fn at_start(
        world: (&Galaxy, &Economy),
        control: &[u8],
        factions: usize,
        content: &sim_data::Content,
    ) -> Self {
        let mut w = Self::new(factions);
        let t = &content.faction_tuning;
        w.measure(&measures(world, control, &vec![0; factions], t), t);
        w
    }

    /// Sets the factions' scores from their measures (and the
    /// independents' last), without judging who is the hegemon.
    pub fn measure(&mut self, all: &[Measures], t: &FactionTuning) {
        let mut scores = hegemony::scores(all, &t.hegemony);
        scores.truncate(self.scores.len());
        self.scores = scores;
    }

    /// Today's scores, and the hegemon beginning or ending as events.
    pub fn daily(&mut self, all: &[Measures], today: u32, t: &FactionTuning) -> Vec<EventKind> {
        let h = &t.hegemony;
        self.measure(all, t);
        hegemony::track_above(&mut self.above_since, &self.scores, today, h);
        let before = self.hegemon.map(|(f, _)| f);
        let now = hegemony::hegemon_after(before, &self.scores, &self.above_since, today, h);
        if now == before {
            return Vec::new();
        }
        let mut events = Vec::new();
        if let Some((f, since)) = self.hegemon {
            events.push(EventKind::HegemonyEnded {
                faction: f,
                days: today.saturating_sub(since),
            });
        }
        self.hegemon = now.map(|f| (f, today));
        if let Some(f) = now {
            let score = self.scores[usize::from(f)];
            events.push(EventKind::HegemonyBegan {
                faction: f,
                score: u8::try_from(score).unwrap_or(u8::MAX),
            });
        }
        events
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        for (&s, since) in self.scores.iter().zip(&self.above_since) {
            h.write_u64(u64::from(s));
            h.write_u64(since.map_or(u64::MAX, u64::from));
        }
        let (f, since) = self.hegemon.unwrap_or((INDEPENDENT, 0));
        h.write_u64(u64::from(f));
        h.write_u64(u64::from(since));
    }
}

/// Each faction's true measures: people and levy on the worlds it holds,
/// its fleet strength, and the chokepoint systems where it holds more
/// worlds than anyone else; then one more entry for the independent worlds
/// (their people, the levy they would pay and the chokepoints no faction
/// holds), so a share is of the whole galaxy, not just of the factions.
#[must_use]
pub fn measures(
    (galaxy, economy): (&Galaxy, &Economy),
    control: &[u8],
    strengths: &[u32],
    t: &FactionTuning,
) -> Vec<Measures> {
    let mut all: Vec<Measures> = strengths
        .iter()
        .map(|&s| Measures {
            strength: u64::from(s),
            ..Measures::default()
        })
        .collect();
    let free = all.len();
    all.push(Measures::default());
    for (world, &ruler) in economy.worlds.iter().zip(control) {
        if let Some(m) = all.get_mut(usize::from(ruler).min(free)) {
            m.people += world.people;
            m.levy += t.levy(world.people, world.met_pct);
        }
    }
    let held = chokepoint_holders(galaxy, economy.world_systems(), control, free);
    let total = galaxy.systems.iter().filter(|s| s.chokepoint).count() as u64;
    all[free].chokepoints = total - held.len() as u64;
    for f in held {
        all[usize::from(f)].chokepoints += 1;
    }
    all
}

/// The faction holding each chokepoint system: the one with the most worlds
/// there (no one on a tie or where no faction holds a world).
fn chokepoint_holders(
    galaxy: &Galaxy,
    world_systems: &[u16],
    control: &[u8],
    factions: usize,
) -> Vec<u8> {
    let mut held = vec![vec![0u32; factions]; galaxy.systems.len()];
    for (&sys, &ruler) in world_systems.iter().zip(control) {
        if let Some(n) = held[usize::from(sys)].get_mut(usize::from(ruler)) {
            *n += 1;
        }
    }
    galaxy
        .systems
        .iter()
        .zip(&held)
        .filter(|(s, _)| s.chokepoint)
        .filter_map(|(_, counts)| sole_leader(counts))
        .collect()
}

/// The index with the highest count, if it is above 0 and not tied.
fn sole_leader(counts: &[u32]) -> Option<u8> {
    let top = counts.iter().copied().max().filter(|&m| m > 0)?;
    let mut at_top = counts.iter().enumerate().filter(|&(_, &c)| c == top);
    let (f, _) = at_top.next()?;
    if at_top.next().is_some() {
        return None;
    }
    u8::try_from(f).ok()
}

#[cfg(test)]
mod tests;
