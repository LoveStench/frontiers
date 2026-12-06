//! What a crew thinks of the ships it has met (DESIGN.md §5c, Draft 75):
//! a short list per crew, formed only by meeting (a deed seen at a shared
//! planet, or a rescue), weighed by the crew's own alignment, drifting
//! toward neutral with the standing ratchet. Kept by trader slot, so a
//! meeting finds both crews at once; a crew is (slot, crew id).

use serde::{Deserialize, Serialize};
use sim_data::reputation::{TIER_COUNT, TIERS};

use super::Crews;
use crate::hash::StateHasher;
use crate::reputation::{drifted, shifted, tier};

/// The crew in one trader slot and its opinions of the crews it has met.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Live {
    pub crew: u32,
    pub met: Vec<Met>,
}

impl Live {
    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.crew) << 32 | self.met.len() as u64);
        for m in &self.met {
            h.write_u64(u64::from(m.crew) << 32 | u64::from(m.slot));
            h.write_u64(u64::from(m.value.cast_unsigned()) << 32 | u64::from(m.day));
        }
    }
}

/// One crew's opinion of another it has met.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Met {
    pub crew: u32,
    /// The trader slot it crewed when they last met.
    pub slot: u32,
    pub value: i32,
    /// The last day they met.
    pub day: u32,
}

impl Crews {
    /// Slot `slot` now holds crew `crew`, with no opinions yet.
    pub(super) fn seat(&mut self, slot: u32, crew: u32) {
        let k = slot as usize;
        if self.live.len() <= k {
            self.live.resize_with(k + 1, Live::default);
        }
        self.live[k] = Live {
            crew,
            met: Vec::new(),
        };
    }

    /// The crews in slots `watchers` (slot, alignment), docked where `doer`
    /// (slot, crew) did a deed tagged `tag` on `day`, each judge it by
    /// their own values. The doer does not judge itself; unnoticed tags
    /// change nothing.
    pub fn witness(&mut self, doer: (u32, u32), tag: u8, watchers: &[(u32, [i32; 2])], day: u32) {
        let Some(Some(v)) = self.values.get(usize::from(tag)).copied() else {
            return;
        };
        for &(slot, alignment) in watchers.iter().filter(|w| w.0 != doer.0) {
            let Some(crew) = self.live.get(slot as usize).map(|l| l.crew) else {
                continue;
            };
            let weight = v.weight(alignment, self.standing.scale);
            self.judge((slot, crew), doer, (tag, weight), day);
            self.stats.witnessed += 1;
        }
    }

    /// `crew` (slot, crew) judges one deed tagged `tag` by `doer` (slot,
    /// crew), weighing it `weight`.
    pub(super) fn judge(
        &mut self,
        crew: (u32, u32),
        doer: (u32, u32),
        (tag, weight): (u8, i32),
        day: u32,
    ) {
        let (size, ceiling) = self.tags.get(usize::from(tag)).copied().unwrap_or((0, 0));
        let delta = i32::try_from(i64::from(size) * i64::from(weight) / 100).unwrap_or(0);
        let cap = usize::try_from(self.opinion.cap).unwrap_or(usize::MAX);
        let scale = self.standing.scale;
        let Some(l) = self.live.get_mut(crew.0 as usize) else {
            return;
        };
        if delta == 0 || l.crew != crew.1 || crew.1 == doer.1 {
            return;
        }
        let k = match l.met.iter().position(|m| m.crew == doer.1) {
            Some(k) => k,
            None => {
                if l.met.len() >= cap
                    && let Some(w) = weakest(&l.met)
                {
                    l.met.remove(w);
                }
                l.met.push(Met {
                    crew: doer.1,
                    slot: doer.0,
                    value: 0,
                    day,
                });
                l.met.len() - 1
            }
        };
        let m = &mut l.met[k];
        m.value = shifted(m.value, delta, ceiling, scale);
        m.slot = doer.0;
        m.day = day;
    }

    /// Day `today`'s drift of every opinion toward neutral, one point every
    /// `drift_days` (the ratchet); opinions that reach neutral are
    /// forgotten.
    pub fn daily(&mut self, today: u32) {
        if !today.is_multiple_of(self.opinion.drift_days.max(1)) {
            return;
        }
        let t = self.standing;
        for l in &mut self.live {
            for m in &mut l.met {
                m.value = drifted(m.value, &t);
            }
            l.met.retain(|m| m.value != 0);
        }
    }

    /// What `crew` (slot, crew) thinks of crew `other` (0 if they have not
    /// met).
    #[must_use]
    pub fn opinion(&self, crew: (u32, u32), other: u32) -> i32 {
        self.met_of(crew)
            .iter()
            .find(|m| m.crew == other)
            .map_or(0, |m| m.value)
    }

    /// The opinions held by `crew` (slot, crew); none if another crew now
    /// holds the slot.
    #[must_use]
    pub fn met_of(&self, (slot, crew): (u32, u32)) -> &[Met] {
        let l = self.live.get(slot as usize).filter(|l| l.crew == crew);
        l.map_or(&[][..], |l| l.met.as_slice())
    }

    /// The crews `crew` (slot, crew) holds at the gossip tier or better, as
    /// (slot, crew) where it last met them.
    #[must_use]
    pub fn liked(&self, crew: (u32, u32)) -> Vec<(u32, u32)> {
        let at = self.opinion.gossip_tier;
        let met = self.met_of(crew);
        met.iter()
            .filter(|m| tier(m.value, &self.standing) >= at)
            .map(|m| (m.slot, m.crew))
            .collect()
    }

    /// Whether `a` and `b` (each slot, crew) hold each other at the gossip
    /// tier or better.
    #[must_use]
    pub fn friends(&self, a: (u32, u32), b: (u32, u32)) -> bool {
        let at = self.opinion.gossip_tier;
        let t = |x, y: (u32, u32)| tier(self.opinion(x, y.1), &self.standing);
        a.1 != b.1 && t(a, b) >= at && t(b, a) >= at
    }

    /// Two crews swapped news.
    pub fn gossiped(&mut self) {
        self.stats.gossip += 1;
    }

    /// How many crews' opinions of other crews stand at each tier,
    /// Anathema to Kin (neutral opinions are forgotten, so not counted).
    #[must_use]
    pub fn tier_counts(&self) -> [u64; TIER_COUNT] {
        let mut out = [0; TIER_COUNT];
        let mid = i32::try_from(TIERS).unwrap_or(0);
        for m in self.live.iter().flat_map(|l| &l.met) {
            let k = i32::from(tier(m.value, &self.standing)) + mid;
            if let Some(n) = usize::try_from(k).ok().and_then(|k| out.get_mut(k)) {
                *n += 1;
            }
        }
        out
    }
}

/// The weakest opinion in `met` (nearest neutral; the oldest meeting on a
/// tie, then the first).
fn weakest(met: &[Met]) -> Option<usize> {
    (0..met.len()).min_by_key(|&k| (met[k].value.unsigned_abs(), met[k].day))
}

#[cfg(test)]
mod tests;
