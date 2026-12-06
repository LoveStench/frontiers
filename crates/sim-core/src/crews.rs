//! Crews' own records (DESIGN.md §5c "Crews' records and opinions of ships
//! met", Stage 9 part 4): every crew, the player's included, has a name,
//! its ship's name, where and when it was founded, counters of what it has
//! done, and its fate. Its opinions of the ships it has met are in
//! `opinions`. Dead crews' records are kept: the newest `dead_kept`, plus
//! notable ones (rescuers, and crews with many contracts done).

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::crews::{CrewNames, CrewValue, OpinionTuning, RecordTuning};
use sim_data::reputation::StandingTuning;

use crate::hash::StateHasher;
use crate::rng::{RngStream, StreamKey};

pub use opinions::{Live, Met};

mod opinions;

/// RNG subsystem tag for crews (never reuse or renumber).
const SUBSYSTEM_CREWS: u32 = 13;

/// What a crew's counters count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    ContractsDone = 0,
    ContractsFailed = 1,
    TollsPaid = 2,
    TollsRefused = 3,
    Escapes = 4,
    RescuesGiven = 5,
    RescuesReceived = 6,
}

/// How many counters a record has.
pub const COUNTS: usize = 7;

/// Where a crew stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fate {
    /// Crewing a ship.
    Active,
    /// Its ship was lost at `system` on `day`; it may yet be rescued.
    Lost { day: u32, system: u16 },
    /// Lost at `system` on `day` and never rescued.
    Dead { day: u32, system: u16 },
}

/// One crew's record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewRecord {
    pub crew: u32,
    /// The trader slot it crews (kept after it is lost).
    pub slot: u32,
    /// Indices into the name lists: (crew, kind).
    pub name: [u16; 2],
    /// Indices into the name lists: (first, second); new with each ship.
    pub ship: [u16; 2],
    pub founded: u32,
    /// The system it was founded at.
    pub home: u16,
    /// By `Count`.
    pub counts: [u32; COUNTS],
    pub fate: Fate,
}

impl CrewRecord {
    #[must_use]
    pub fn count(&self, c: Count) -> u32 {
        self.counts[c as usize]
    }

    /// Its crew's name and its ship's name, from the name lists.
    #[must_use]
    pub fn names(&self, n: &CrewNames) -> (String, String) {
        let word = |list: &[String], k: u16| list.get(usize::from(k)).cloned().unwrap_or_default();
        (
            format!(
                "{} {}",
                word(&n.crew, self.name[0]),
                word(&n.kind, self.name[1])
            ),
            format!(
                "{} {}",
                word(&n.ship_first, self.ship[0]),
                word(&n.ship_second, self.ship[1])
            ),
        )
    }
}

/// Running totals for the chronicle and the sweep.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewStats {
    /// Deeds seen by another crew (one per watcher).
    pub witnessed: u64,
    /// Pairs of crews that swapped news.
    pub gossip: u64,
    /// Crews that died.
    pub died: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crews {
    opinion: OpinionTuning,
    record: RecordTuning,
    /// The standing scale and tiers, with the crews' own drift.
    standing: StandingTuning,
    /// How a crew weighs each tag, by tag index (none: unnoticed).
    values: Vec<Option<CrewValue>>,
    /// (size, ceiling) of each tag, by tag index.
    tags: Vec<(i32, i32)>,
    rescue_tag: u8,
    /// Lengths of the name lists: crew, kind, ship first, ship second.
    name_lens: [u16; 4],
    /// Every record kept, sorted by crew id.
    pub records: Vec<CrewRecord>,
    /// The crew in each trader slot and its opinions, by slot.
    pub live: Vec<Live>,
    pub stats: CrewStats,
    rng: RngStream,
}

impl Crews {
    #[must_use]
    pub fn of_content(content: &Content, seed: u64) -> Self {
        let c = &content.crews;
        let r = &content.reputation;
        let mut standing = r.standing;
        standing.drift_per_day = 1;
        let len = |v: &Vec<String>| u16::try_from(v.len()).unwrap_or(u16::MAX).max(1);
        let n = &c.names;
        Self {
            opinion: c.opinions,
            record: c.records,
            standing,
            values: r.tags.keys().map(|k| c.values.get(k).copied()).collect(),
            tags: r
                .tags
                .values()
                .map(|t| (size(t.size, c.opinions.size_pct), t.ceiling))
                .collect(),
            rescue_tag: r.tag("rescue").unwrap_or(u8::MAX),
            name_lens: [
                len(&n.crew),
                len(&n.kind),
                len(&n.ship_first),
                len(&n.ship_second),
            ],
            records: Vec::new(),
            live: Vec::new(),
            stats: CrewStats::default(),
            rng: RngStream::derive(
                seed,
                StreamKey {
                    subsystem: SUBSYSTEM_CREWS,
                    index: 0,
                },
            ),
        }
    }

    /// A new crew `crew` (ids rise) for trader slot `slot`, founded at
    /// `home` on `day`, with a name and a ship name.
    pub fn found(&mut self, crew: u32, (slot, home): (u32, u16), day: u32) {
        let name = [self.pick(0), self.pick(1)];
        let ship = self.ship_name();
        let record = CrewRecord {
            crew,
            slot,
            name,
            ship,
            founded: day,
            home,
            counts: [0; COUNTS],
            fate: Fate::Active,
        };
        let at = self.records.partition_point(|r| r.crew < crew);
        self.records.insert(at, record);
        self.seat(slot, crew);
    }

    /// `crew`'s record, if kept.
    #[must_use]
    pub fn get(&self, crew: u32) -> Option<&CrewRecord> {
        let k = self.records.binary_search_by_key(&crew, |r| r.crew).ok()?;
        self.records.get(k)
    }

    fn get_mut(&mut self, crew: u32) -> Option<&mut CrewRecord> {
        let k = self.records.binary_search_by_key(&crew, |r| r.crew).ok()?;
        self.records.get_mut(k)
    }

    /// Adds one to `crew`'s counter `c`.
    pub fn count(&mut self, crew: u32, c: Count) {
        if let Some(r) = self.get_mut(crew) {
            r.counts[c as usize] = r.counts[c as usize].saturating_add(1);
        }
    }

    /// `crew` starts over in a new ship: it gets a new ship name and is
    /// active again.
    pub fn new_ship(&mut self, crew: u32) {
        let ship = self.ship_name();
        if let Some(r) = self.get_mut(crew) {
            r.ship = ship;
            r.fate = Fate::Active;
        }
    }

    /// `crew`'s ship was lost at `system` on `day`.
    pub fn lost(&mut self, crew: u32, system: u16, day: u32) {
        if let Some(r) = self.get_mut(crew) {
            r.fate = Fate::Lost { day, system };
        }
    }

    /// Crew `crew` (slot, crew) was carried home by `by` (slot, crew) on
    /// `day`: both counted, and the rescued crew thinks well of its
    /// rescuer.
    pub fn rescued(&mut self, crew: (u32, u32), by: (u32, u32), day: u32) {
        self.count(crew.1, Count::RescuesReceived);
        self.count(by.1, Count::RescuesGiven);
        let judged = (self.rescue_tag, self.opinion.rescued_weight);
        self.judge(crew, by, judged, day);
    }

    /// `crew`, lost, was never rescued: it is dead, holds no opinions, and
    /// its record is kept only while it is among the newest dead or is
    /// notable.
    pub fn died(&mut self, crew: u32, day: u32) {
        let Some(r) = self.get_mut(crew) else {
            return;
        };
        let system = match r.fate {
            Fate::Lost { system, .. } | Fate::Dead { system, .. } => system,
            Fate::Active => r.home,
        };
        r.fate = Fate::Dead { day, system };
        let slot = r.slot as usize;
        if let Some(l) = self.live.get_mut(slot).filter(|l| l.crew == crew) {
            l.met = Vec::new();
        }
        self.stats.died += 1;
        self.prune();
    }

    /// Drops the oldest plain dead records beyond `dead_kept`.
    fn prune(&mut self) {
        let keep = usize::try_from(self.record.dead_kept).unwrap_or(usize::MAX);
        let notable = self.record.notable_contracts;
        let plain = |r: &CrewRecord| {
            matches!(r.fate, Fate::Dead { .. })
                && r.count(Count::RescuesGiven) == 0
                && r.count(Count::ContractsDone) < notable
        };
        let mut over = self.records.iter().filter(|r| plain(r)).count();
        while over > keep {
            let oldest = (0..self.records.len())
                .filter(|&k| plain(&self.records[k]))
                .min_by_key(|&k| match self.records[k].fate {
                    Fate::Dead { day, .. } => day,
                    _ => u32::MAX,
                });
            let Some(k) = oldest else { break };
            self.records.remove(k);
            over -= 1;
        }
    }

    /// Records of crews not dead.
    #[must_use]
    pub fn living(&self) -> usize {
        let dead = |r: &&CrewRecord| matches!(r.fate, Fate::Dead { .. });
        self.records.len() - self.records.iter().filter(dead).count()
    }

    /// Whether `crew` notices deeds tagged `tag` at all.
    #[must_use]
    pub fn notices(&self, tag: u8) -> bool {
        matches!(self.values.get(usize::from(tag)), Some(Some(_)))
    }

    fn pick(&mut self, list: usize) -> u16 {
        let n = u64::from(self.name_lens[list]);
        u16::try_from(self.rng.below(n)).unwrap_or(0)
    }

    fn ship_name(&mut self) -> [u16; 2] {
        [self.pick(2), self.pick(3)]
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(self.records.len() as u64);
        for r in &self.records {
            h.write_u64(u64::from(r.crew) << 32 | u64::from(r.founded));
            h.write_u64(u64::from(r.slot));
            h.write_u64(
                u64::from(r.name[0]) << 48
                    | u64::from(r.name[1]) << 32
                    | u64::from(r.ship[0]) << 16
                    | u64::from(r.ship[1]),
            );
            for &c in &r.counts {
                h.write_u64(u64::from(c));
            }
            let (kind, day, system) = match r.fate {
                Fate::Active => (0, 0, r.home),
                Fate::Lost { day, system } => (1, day, system),
                Fate::Dead { day, system } => (2, day, system),
            };
            h.write_u64(kind << 48 | u64::from(system) << 32 | u64::from(day));
        }
        for l in &self.live {
            l.hash_into(h);
        }
        let s = &self.stats;
        for v in [s.witnessed, s.gossip, s.died] {
            h.write_u64(v);
        }
        self.rng.hash_into(h);
    }
}

/// A tag's size for crews: `size` x `pct` / 100.
fn size(size: i32, pct: u32) -> i32 {
    let s = i64::from(size) * i64::from(pct) / 100;
    i32::try_from(s).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests;
