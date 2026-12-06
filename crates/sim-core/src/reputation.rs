//! Reputation (DESIGN.md §5c; Stage 9 part 2): what factions and worlds
//! think of every crew, the player's included (same rules for everyone,
//! §16 item 4). Deeds are tagged; each holder weighs the tags by its own
//! values. A world reacts at once to what is done on its docks; a faction
//! hears of it only when news of that world reaches its hub (`news`).
//! Standing drifts toward neutral but never back across a tier threshold
//! (`opinions`). A world's tier sets its prices for a crew; Anathema with
//! a world, or with the faction holding it (a blacklist), refuses docking.

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::reputation::{StandingTuning, TIER_COUNT, TIERS, TagDef};

use crate::factions::INDEPENDENT;
use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};

pub use news::Deed;
pub use opinions::{Opinions, drifted, shifted, tier};

mod news;
mod opinions;

/// RNG subsystem tag for reputation (never reuse or renumber).
const SUBSYSTEM_REPUTATION: u32 = 11;

/// The tags the sim earns so far (part 2), by index into the tag list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownTags {
    pub trade: u8,
    pub aid: u8,
    pub pay_tribute: u8,
    pub defy: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reputation {
    pub tuning: StandingTuning,
    tags: Vec<TagDef>,
    /// Weights by tag: one row per faction (by index), then the
    /// independent worlds' row last.
    values: Vec<Vec<i32>>,
    /// Each faction's affinity for each faction (by index).
    affinity: Vec<Vec<i32>>,
    /// Each world's holder (faction index or `INDEPENDENT`), set daily.
    owners: Vec<u8>,
    /// Each world's opinions of crews.
    pub worlds: Vec<Opinions>,
    /// Each faction's opinions of crews.
    pub factions: Vec<Opinions>,
    /// Deeds done at each world, oldest first, kept `log_days`.
    logs: Vec<Vec<Deed>>,
    /// For each faction and world: deeds there before this day are heard.
    heard: Vec<Vec<u32>>,
    pub known: KnownTags,
    rng: RngStream,
}

impl Reputation {
    /// Reputation for factions `ids` (in faction index order) and `worlds`
    /// worlds, all independent and neutral.
    #[must_use]
    pub fn new(content: &Content, ids: &[String], worlds: usize, seed: u64) -> Self {
        let r = &content.reputation;
        let def = |id: &String| content.factions.get(id);
        let mut values: Vec<Vec<i32>> = ids
            .iter()
            .map(|id| {
                def(id).map_or_else(|| r.weights(&Default::default()), |f| r.weights(&f.values))
            })
            .collect();
        values.push(r.weights(&r.independent));
        let affinity = affinities(content, ids);
        let tag = |name: &str| r.tag(name).unwrap_or(0);
        Self {
            tuning: r.standing,
            tags: r.tags.values().copied().collect(),
            values,
            affinity,
            owners: vec![INDEPENDENT; worlds],
            worlds: vec![Opinions::default(); worlds],
            factions: vec![Opinions::default(); ids.len()],
            logs: vec![Vec::new(); worlds],
            heard: vec![vec![0; worlds]; ids.len()],
            known: KnownTags {
                trade: tag("trade"),
                aid: tag("aid"),
                pay_tribute: tag("pay_tribute"),
                defy: tag("defy"),
            },
            rng: RngStream::derive(
                seed,
                StreamKey {
                    subsystem: SUBSYSTEM_REPUTATION,
                    index: 0,
                },
            ),
        }
    }

    /// Reputation for every faction in the content, in id order (the
    /// economy's own until the sim places its factions).
    #[must_use]
    pub fn of_content(content: &Content, worlds: usize, seed: u64) -> Self {
        let ids: Vec<String> = content.factions.keys().cloned().collect();
        Self::new(content, &ids, worlds, seed)
    }

    /// Each world's holder (faction index or `INDEPENDENT`).
    pub fn set_owners(&mut self, control: &[u8]) {
        self.owners.clear();
        self.owners.extend_from_slice(control);
        self.owners.resize(self.worlds.len(), INDEPENDENT);
    }

    /// The day's drift, and deeds older than the log keeps forgotten.
    pub fn daily(&mut self, today: u32) {
        let t = self.tuning;
        for o in self.worlds.iter_mut().chain(&mut self.factions) {
            o.drift(&t);
        }
        for log in &mut self.logs {
            let old = log.partition_point(|d| d.day.saturating_add(t.log_days) < today);
            log.drain(..old);
        }
    }

    /// Faction `f` has a new leader: each crew it blacklisted may be let
    /// back to Marked.
    pub fn lift(&mut self, f: u8) {
        let Some(o) = self.factions.get_mut(usize::from(f)) else {
            return;
        };
        let anathema = self.tuning.tiers[TIERS - 1];
        for e in &mut o.of {
            if e.1 <= -anathema && self.rng.below(100) < u64::from(self.tuning.lift_pct) {
                e.1 = -(anathema - 1);
            }
        }
    }

    /// World `w`'s holder as of today (faction index or `INDEPENDENT`).
    #[must_use]
    pub fn owner(&self, w: u16) -> u8 {
        self.owners
            .get(usize::from(w))
            .copied()
            .unwrap_or(INDEPENDENT)
    }

    /// How faction `f` weighs deed tag `tag` (-100..100).
    #[must_use]
    pub fn weight(&self, f: u8, tag: u8) -> i32 {
        let row = self.values.get(self.row(f));
        row.and_then(|r| r.get(usize::from(tag)))
            .copied()
            .unwrap_or(0)
    }

    /// World `w`'s tier for `crew`.
    #[must_use]
    pub fn world_tier(&self, crew: u32, w: u16) -> i8 {
        let v = self.worlds.get(usize::from(w)).map_or(0, |o| o.get(crew));
        tier(v, &self.tuning)
    }

    /// Faction `f`'s tier for `crew`.
    #[must_use]
    pub fn faction_tier(&self, crew: u32, f: u8) -> i8 {
        let v = self.factions.get(usize::from(f)).map_or(0, |o| o.get(crew));
        tier(v, &self.tuning)
    }

    /// Whether world `w` turns `crew` away: it, or the faction holding it
    /// (a blacklist), holds the crew at Anathema.
    #[must_use]
    pub fn refuses(&self, crew: u32, w: u16) -> bool {
        let worst = -i8::try_from(TIERS).unwrap_or(i8::MAX);
        let owner = self
            .owners
            .get(usize::from(w))
            .copied()
            .unwrap_or(INDEPENDENT);
        self.world_tier(crew, w) <= worst
            || (owner != INDEPENDENT && self.faction_tier(crew, owner) <= worst)
    }

    /// The price change (%) world `w` gives `crew`: positive buys dearer and
    /// sells cheaper.
    #[must_use]
    pub fn price_pct(&self, crew: u32, w: u16) -> i32 {
        let k = i32::from(self.world_tier(crew, w)) + i32::try_from(TIERS).unwrap_or(0);
        usize::try_from(k)
            .ok()
            .and_then(|k| self.tuning.price_pct.get(k))
            .copied()
            .unwrap_or(0)
    }

    /// Moves a crew's alignment (principled, merciful) for one deed tagged
    /// `tag`: each axis by the tag's share of the scale, less as it nears
    /// the end it is moving toward.
    pub fn align(&self, alignment: &mut [i32; 2], tag: u8) {
        let Some(t) = self.tags.get(usize::from(tag)) else {
            return;
        };
        let scale = self.tuning.scale;
        for (a, per_mille) in alignment.iter_mut().zip([t.principled, t.merciful]) {
            let delta = per_mille * scale / 1000;
            *a = shifted(*a, delta, scale, scale);
        }
    }

    /// How many faction opinions of crews in `crews` (sorted) stand at
    /// each tier, Anathema to Kin. Crews a faction has no opinion of are
    /// not counted, even as neutral.
    #[must_use]
    pub fn faction_tier_counts(&self, crews: &[u32]) -> [u64; TIER_COUNT] {
        let mut out = [0; TIER_COUNT];
        let mid = i32::try_from(TIERS).unwrap_or(0);
        for o in &self.factions {
            for e in o.of.iter().filter(|e| crews.binary_search(&e.0).is_ok()) {
                let k = i32::from(tier(e.1, &self.tuning)) + mid;
                if let Some(n) = usize::try_from(k).ok().and_then(|k| out.get_mut(k)) {
                    *n += 1;
                }
            }
        }
        out
    }

    /// Worlds that turn at least one crew away.
    #[must_use]
    pub fn worlds_refusing(&self) -> u64 {
        let anathema = self.tuning.tiers[TIERS - 1];
        let n = self
            .worlds
            .iter()
            .filter(|o| o.of.iter().any(|e| e.1 <= -anathema))
            .count();
        n as u64
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        for o in self.worlds.iter().chain(&self.factions) {
            h.write_u64(o.of.len() as u64);
            for &(c, v) in &o.of {
                h.write_u64(u64::from(c) << 32 | u64::from(v.cast_unsigned()));
            }
        }
        for log in &self.logs {
            h.write_u64(log.len() as u64);
            for d in log {
                d.hash_into(h);
            }
        }
        for row in &self.heard {
            for &d in row {
                h.write_u64(u64::from(d));
            }
        }
        for &o in &self.owners {
            h.write_u64(u64::from(o));
        }
        self.rng.hash_into(h);
    }

    /// The weight row for holder `owner` (a faction, or the independents).
    fn row(&self, owner: u8) -> usize {
        let independent = self.values.len() - 1;
        if owner == INDEPENDENT {
            independent
        } else {
            usize::from(owner).min(independent)
        }
    }

    /// Standing `count` deeds tagged `tag` move for weight row `row`.
    fn delta(&self, row: usize, tag: u8, count: u16) -> i32 {
        let size = self.tags.get(usize::from(tag)).map_or(0, |t| t.size);
        let weight = self
            .values
            .get(row)
            .and_then(|r| r.get(usize::from(tag)))
            .copied()
            .unwrap_or(0);
        let total = i64::from(size) * i64::from(weight) / 100 * i64::from(count);
        let cap = i64::from(self.tuning.scale) * 2;
        i32::try_from(total.clamp(-cap, cap)).unwrap_or(0)
    }

    /// The ceiling of tag `tag`.
    fn ceiling(&self, tag: u8) -> i32 {
        self.tags.get(usize::from(tag)).map_or(0, |t| t.ceiling)
    }
}

/// Each faction's affinity for each faction, in `ids` order.
fn affinities(content: &Content, ids: &[String]) -> Vec<Vec<i32>> {
    ids.iter()
        .map(|id| {
            let mine = content.factions.get(id).map(|f| &f.affinity);
            ids.iter()
                .map(|o| mine.and_then(|a| a.get(o)).copied().unwrap_or(0))
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests;
