//! Factions (DESIGN.md §7, §7b, §8). The majors hold beliefs and have a
//! hub (8a): ships that dock at a hub hand over the sightings they carry,
//! and the news is then known faction-wide (§5c); a faction also watches
//! the markets of its own hub system each day. From 8b each also has a
//! treasury, a leader, pacts and influence over worlds, and decides weekly
//! from its beliefs (`day`, `politics`, decisions in `sim_ai::faction`).

use serde::{Deserialize, Serialize};
use sim_beliefs::belief::Beliefs;
use sim_beliefs::observe::{LocalMarket, Sighting, remember};
use sim_beliefs::rng::{RngStream, StreamKey};
use sim_data::Content;
use sim_data::factions::{LeaderDef, PiracyDef, Traits};

use crate::fates::Fate;
use crate::galaxy::Galaxy;
use crate::hash::StateHasher;

pub use day::{Ground, accounts, daily};
pub use leader::Leader;
pub(crate) use politics::World;
pub use react::{Scene, react};
pub(crate) use realm::add as realm_add;
pub use realm::{INDEPENDENT, claim_homes, controller, cores};
pub use strife::Loyalty;
pub use temper::Temper;

mod day;
mod leader;
pub mod navy;
mod politics;
mod react;
pub(crate) mod realm;
mod strife;
pub mod supply;
mod temper;

/// RNG subsystem tag for factions (never reuse or renumber).
const SUBSYSTEM_FACTION: u32 = 9;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction {
    pub id: String,
    pub name: String,
    /// Its home region.
    pub region: u16,
    /// The system its news hub is in (its home region's capital).
    pub hub: u16,
    pub beliefs: Beliefs,
    pub treasury: u64,
    /// Its drives (expand, consolidate, pact) before its leader's tilt.
    pub drives: [i32; 3],
    pub principle: i32,
    /// How much fleet it keeps per world held (0-100).
    pub navy: u32,
    /// Its appetite for starting wars (0-100).
    pub aggression: i32,
    /// How keen it is to buy loyalty in strife (0-100).
    pub favours: u32,
    /// How it feels about each faction, by index (its own entry 0).
    pub affinity: Vec<i32>,
    /// Grudges against each faction (taken off affinity), fading weekly.
    pub grudges: Vec<i32>,
    /// Pacts each faction has broken with it (each betrayal bites harder).
    pub betrayals: Vec<u32>,
    pub leader: Leader,
    /// The archetypes its leaders are drawn from.
    pub leader_defs: Vec<LeaderDef>,
    pub pacts: Vec<PactState>,
    /// The most worlds it has held at once.
    pub peak_worlds: u32,
    /// Whether it could not pay all of yesterday's upkeep (unrest).
    pub unpaid: bool,
    /// Credits kept back for upkeep: yards and fleets spend only above it
    /// (half the desperation line; set daily).
    pub reserve: u64,
    /// The power its coalition stands against, and the day it joined
    /// (§8.1); a coalition is every faction pledged against the same one.
    pub coalition: Option<(u8, u32)>,
    /// The power of the last coalition it left, and the day it left.
    pub coalition_left: Option<(u8, u32)>,
    /// The day its internal strife began (when it became the hegemon); it
    /// lasts until its score falls below `strife_until_pct` (§8.1).
    pub strife_since: Option<u32>,
    /// How near its end it is, or its end (§7b fates).
    pub fate: Fate,
    /// What becomes of it when beaten.
    pub piracy: PiracyDef,
    /// What it has spent on favours (§8.1).
    pub loyalty: Loyalty,
    /// Worlds that seceded from it in strife, with the day; it does not
    /// expand into them for `secession_days`.
    pub seceded: Vec<(u16, u32)>,
    /// Its traits (Stage 8d) and what they keep track of.
    pub traits: Traits,
    pub temper: Temper,
    pub rng: RngStream,
}

/// A pact as both partners record it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PactState {
    pub with: u8,
    pub until_day: u32,
}

/// Places each faction in `content` on the next unused region of its home
/// role (factions in id order, regions in index order). A faction with no
/// such region left is not placed.
#[must_use]
pub fn place(galaxy: &Galaxy, content: &Content, seed: u64) -> Vec<Faction> {
    let mut used = vec![false; galaxy.regions.len()];
    let mut out = Vec::new();
    for (id, def) in &content.factions {
        let free = (0..galaxy.regions.len())
            .find(|&r| !used[r] && galaxy.regions[r].role.name() == def.home);
        let Some(r) = free else {
            continue;
        };
        used[r] = true;
        let index = out.len() as u64;
        out.push(new_faction((id, def), (galaxy, r), content, (seed, index)));
    }
    set_affinities(&mut out, content);
    out
}

/// Faction `id` on home region `r`, with its own random stream `index`.
fn new_faction(
    (id, def): (&String, &sim_data::factions::FactionDef),
    (galaxy, r): (&Galaxy, usize),
    content: &Content,
    (seed, index): (u64, u64),
) -> Faction {
    let mut rng = RngStream::derive(
        seed,
        StreamKey {
            subsystem: SUBSYSTEM_FACTION,
            index,
        },
    );
    let leader = Leader::draw(&mut rng, &def.leaders, 0, &content.faction_tuning);
    Faction {
        id: id.clone(),
        name: def.name.clone(),
        region: u16::try_from(r).unwrap_or(u16::MAX),
        hub: galaxy.regions[r].capital,
        beliefs: Beliefs::new(galaxy.worlds.len()),
        treasury: content.faction_tuning.treasury.start,
        drives: def.drives.all(),
        principle: i32::try_from(def.principle).unwrap_or(0),
        navy: def.navy,
        aggression: i32::try_from(def.aggression).unwrap_or(0),
        favours: def.favours,
        affinity: Vec::new(),
        grudges: Vec::new(),
        betrayals: Vec::new(),
        leader,
        leader_defs: def.leaders.clone(),
        pacts: Vec::new(),
        peak_worlds: 0,
        unpaid: false,
        reserve: 0,
        coalition: None,
        coalition_left: None,
        strife_since: None,
        fate: Fate::default(),
        piracy: def.piracy.clone(),
        loyalty: Loyalty::default(),
        seceded: Vec::new(),
        traits: def.traits,
        temper: Temper::new(content.factions.len()),
        rng,
    }
}

/// Fills each faction's affinity for the others (by index) from content.
fn set_affinities(factions: &mut [Faction], content: &Content) {
    let ids: Vec<String> = factions.iter().map(|f| f.id.clone()).collect();
    for f in factions.iter_mut() {
        let def = &content.factions[&f.id];
        f.affinity = ids
            .iter()
            .map(|other| def.affinity.get(other).copied().unwrap_or(0))
            .collect();
        f.grudges = vec![0; ids.len()];
        f.betrayals = vec![0; ids.len()];
    }
}

/// A ship docked at `system` carrying `memory`, raided where and when
/// `raids` says: every faction whose hub is there learns it all.
pub fn deliver(
    factions: &mut [Faction],
    system: u16,
    (memory, raids): (&[Sighting], &[(u16, u32)]),
    today: u32,
) {
    for f in factions.iter_mut().filter(|f| f.hub == system) {
        f.beliefs.learn_all(memory, today);
        f.beliefs.learn_raids(raids);
    }
}

/// A faction sees the markets of `system` for itself (its hub every day;
/// its home region's systems at the start).
pub fn watch(faction: &mut Faction, system: u16, local: &[LocalMarket], today: u32) {
    let mut seen = Vec::with_capacity(local.len());
    remember(&mut seen, system, today, local, u32::MAX);
    faction.beliefs.learn_all(&seen, today);
}

impl Faction {
    /// What yards and fleets may spend: the treasury above its reserve.
    #[must_use]
    pub fn spendable(&self) -> u64 {
        self.treasury.saturating_sub(self.reserve)
    }

    /// Its drives with its leader's tilt, each held to 0-100.
    #[must_use]
    pub fn effective_drives(&self, today: u32) -> [i32; 3] {
        let mut d = self.drives;
        if let Some(g) = self.temper.stalled(&self.traits, today) {
            d[0] += g.expand;
        }
        for (v, t) in d.iter_mut().zip(self.leader.tilt) {
            *v = (*v + t).clamp(0, 100);
        }
        d
    }

    /// Its feeling for each faction, grudges taken off.
    #[must_use]
    pub fn feelings(&self) -> Vec<i32> {
        self.affinity
            .iter()
            .zip(&self.grudges)
            .map(|(a, g)| (a - g).clamp(-100, 100))
            .collect()
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_bytes(self.id.as_bytes());
        h.write_u64(u64::from(self.region) << 16 | u64::from(self.hub));
        for s in self.beliefs.worlds.iter().flatten() {
            h.write_u64(u64::from(s.world) << 32 | u64::from(s.day));
            h.write_u64(u64::from(s.short));
        }
        h.write_u64(self.beliefs.heard.len() as u64);
        for &(s, d) in &self.beliefs.raids {
            h.write_u64(u64::from(s) << 32 | u64::from(d));
        }
        for &s in &self.beliefs.havens {
            h.write_u64(u64::from(s));
        }
        h.write_u64(self.treasury);
        h.write_u64(u64::from(self.peak_worlds) << 1 | u64::from(self.unpaid));
        h.write_u64(self.reserve);
        self.leader.hash_into(h);
        for (g, b) in self.grudges.iter().zip(&self.betrayals) {
            h.write_u64(u64::from(g.unsigned_abs()) << 32 | u64::from(*b));
        }
        for p in &self.pacts {
            h.write_u64(u64::from(p.with) << 32 | u64::from(p.until_day));
        }
        let (against, since) = self
            .coalition
            .map_or((u64::MAX, 0), |(a, d)| (u64::from(a), d));
        h.write_u64(against << 32 | u64::from(since));
        let (left, day) = self
            .coalition_left
            .map_or((u64::MAX, 0), |(a, d)| (u64::from(a), d));
        h.write_u64(left << 32 | u64::from(day));
        h.write_u64(self.strife_since.map_or(u64::MAX, u64::from));
        self.loyalty.hash_into(h);
        self.fate.hash_into(h);
        for &(w, day) in &self.seceded {
            h.write_u64(u64::from(w) << 32 | u64::from(day));
        }
        self.temper.hash_into(h);
        self.rng.hash_into(h);
    }

    /// Other factions pledged against the same power as faction `f`.
    #[must_use]
    pub fn allies(factions: &[Faction], f: usize) -> Vec<u8> {
        let Some((against, _)) = factions[f].coalition else {
            return Vec::new();
        };
        factions
            .iter()
            .enumerate()
            .filter(|&(g, x)| g != f && x.coalition.map(|c| c.0) == Some(against))
            .filter_map(|(g, _)| u8::try_from(g).ok())
            .collect()
    }
}

#[cfg(test)]
mod tests;
