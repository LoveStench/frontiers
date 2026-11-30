//! What the dev god view's Factions tab shows: each faction's state
//! (worlds held, treasury, leader, pacts), its beliefs next to the truth,
//! its fleets and wars, the pirate cells, and the latest headlines. Built
//! at most once per game hour.

use sim_beliefs::belief::Heard;

use crate::event::{EventId, EventKind};
use crate::factions::{Faction, INDEPENDENT};
use crate::sim::{Sim, is_headline};
use crate::time::{HOURS_PER_DAY, TICKS_PER_HOUR};

pub use military::{CellLine, FleetLine};

mod military;

/// Headlines the view carries (newest kept).
pub const CHRONICLE_LINES: usize = 60;

/// One world as a faction believes it to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldBelief {
    /// The day it was seen.
    pub day: u32,
    pub people: u64,
    /// Goods believed short, as a bitset.
    pub short: u32,
    /// Who it was seen held by (faction index; `INDEPENDENT` for no one).
    pub ruler: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactionView {
    pub id: String,
    pub name: String,
    pub region: u16,
    pub hub: u16,
    /// By world index; `None` where it knows nothing.
    pub worlds: Vec<Option<WorldBelief>>,
    /// News heard, oldest first.
    pub heard: Vec<Heard>,
    pub treasury: u64,
    /// Worlds held now, and the most ever held.
    pub held: u32,
    pub peak: u32,
    /// Its true hegemony score, %, and whether it is the hegemon (§8.1).
    pub hegemony: u32,
    pub hegemon: bool,
    /// The power its coalition stands against (§8.1), if any.
    pub coalition_against: Option<u8>,
    /// "Ines Varga, Cautious diplomat".
    pub leader: String,
    /// `(partner, until day)`.
    pub pacts: Vec<(u8, u32)>,
    /// Its true influence on each world, by world index.
    pub influence: Vec<u16>,
    pub fleets: Vec<FleetLine>,
    /// Ships in its yards.
    pub building: u32,
    /// `(enemy, days at war)`.
    pub wars: Vec<(u8, u32)>,
}

/// One headline. `kind` is `galaxy_generated`, `famine_began`,
/// `famine_ended`, `world_changed_hands` (`a` from, `b` to), `pact_signed`,
/// `pact_lapsed` (`a`, `b` the partners), `pact_broken` (`a` by, `b` with)
/// `leader_succeeded` (`a` the faction, `b` 1 if in desperate times, 2 if
/// the leader was overthrown,
/// `note` the new leader), `war_declared` (`a` by, `b` on), `peace_made`
/// (`a`, `b`; `days` the war's length), `battle_fought` (`a`, `b` the
/// sides, `system`, `lost` each side's ships lost), `pirate_cell_formed`
/// (`a` the cell, `world` its haven), `pirate_cell_gone` (`a` the cell),
/// `hegemony_began` (`a` the faction, `b` its score, %), `hegemony_ended`
/// (`a` the faction; `days` its length), `coalition_joined` (`a` the
/// member, `b` the power) `coalition_left` (`a`, `b`; `days` served),
/// `faction_absorbed` (`a` joins `b`), `faction_collapsed` (`a`),
/// `faction_returned` (`a`, `world`), `clan_absorbed` (`a` the winner, `b` the loser), `clan_scattered` (`a`
/// the faction, `b` the clan, `world` its new haven), `favours_began` (`a`) or `favours_failed` (`a`; `b` credits spent).
/// Factions are indices, -1 for independence; `world` and `system` are -1
/// where they do not apply; `days` is a famine's length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleEntry {
    pub day: u64,
    pub kind: &'static str,
    pub world: i64,
    pub days: u32,
    pub a: i64,
    pub b: i64,
    pub note: String,
    pub system: i64,
    pub lost: [u32; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactionsView {
    pub factions: Vec<FactionView>,
    /// Who holds each world (faction index; `INDEPENDENT` for no one).
    pub control: Vec<u8>,
    /// The newest headlines, oldest first.
    pub chronicle: Vec<ChronicleEntry>,
    pub pirates: Vec<CellLine>,
}

impl FactionsView {
    #[must_use]
    pub fn of(sim: &Sim) -> Self {
        let control = sim.control().to_vec();
        let factions = sim
            .factions()
            .iter()
            .enumerate()
            .map(|(i, f)| faction_view(sim, i, f))
            .collect();
        Self {
            factions,
            control,
            chronicle: chronicle(sim),
            pirates: military::cells(sim),
        }
    }
}

fn faction_view(sim: &Sim, i: usize, f: &Faction) -> FactionView {
    let held = sim
        .control()
        .iter()
        .filter(|&&c| usize::from(c) == i)
        .count();
    let me = u8::try_from(i).unwrap_or(u8::MAX);
    FactionView {
        fleets: military::fleets(sim, me),
        building: military::building(sim, me),
        wars: military::wars(sim, me),
        treasury: f.treasury,
        held: u32::try_from(held).unwrap_or(u32::MAX),
        peak: f.peak_worlds,
        hegemony: sim.hegemony().scores.get(i).copied().unwrap_or(0),
        hegemon: sim
            .hegemony()
            .hegemon
            .is_some_and(|(h, _)| usize::from(h) == i),
        coalition_against: f.coalition.map(|(against, _)| against),
        leader: leader_text(f, f.leader.archetype, f.leader.name),
        pacts: f.pacts.iter().map(|p| (p.with, p.until_day)).collect(),
        influence: sim
            .economy()
            .worlds
            .iter()
            .map(|w| w.influence.get(i).copied().unwrap_or(0))
            .collect(),
        id: f.id.clone(),
        name: f.name.clone(),
        region: f.region,
        hub: f.hub,
        worlds: beliefs(sim, f),
        heard: f.beliefs.heard.clone(),
    }
}

/// What faction `f` believes of each world.
fn beliefs(sim: &Sim, f: &Faction) -> Vec<Option<WorldBelief>> {
    let t = sim.faction_tuning();
    f.beliefs
        .worlds
        .iter()
        .map(|s| {
            s.as_ref().map(|s| WorldBelief {
                day: s.day,
                people: s.people,
                short: s.short,
                ruler: crate::factions::controller(&s.influence, t),
            })
        })
        .collect()
}

/// The newest headlines: the compacted chronicle, then headlines still in
/// the detailed log.
fn chronicle(sim: &Sim) -> Vec<ChronicleEntry> {
    let recent = sim.log().since(EventId(0)).iter();
    let all: Vec<ChronicleEntry> = sim
        .history()
        .chronicle
        .iter()
        .chain(recent.filter(|e| is_headline(&e.kind)))
        .filter_map(|e| entry(sim, e.tick.0 / (TICKS_PER_HOUR * HOURS_PER_DAY), &e.kind))
        .collect();
    let skip = all.len().saturating_sub(CHRONICLE_LINES);
    all[skip..].to_vec()
}

fn entry(sim: &Sim, day: u64, kind: &EventKind) -> Option<ChronicleEntry> {
    let mut e = ChronicleEntry {
        day,
        kind: "",
        world: -1,
        days: 0,
        a: -1,
        b: -1,
        note: String::new(),
        system: -1,
        lost: [0, 0],
    };
    match *kind {
        EventKind::GalaxyGenerated { .. } => e.kind = "galaxy_generated",
        EventKind::FamineBegan { world, .. } => (e.kind, e.world) = ("famine_began", world.into()),
        EventKind::FamineEnded { world, days, .. } => {
            (e.kind, e.world, e.days) = ("famine_ended", world.into(), days);
        }
        _ => return faction_entry(sim, e, kind),
    }
    Some(e)
}

/// Headlines about factions (`a`, `b` as described on `ChronicleEntry`).
fn faction_entry(sim: &Sim, mut e: ChronicleEntry, kind: &EventKind) -> Option<ChronicleEntry> {
    let side = |f: u8| if f == INDEPENDENT { -1 } else { i64::from(f) };
    match *kind {
        EventKind::WorldChangedHands { world, from, to } => {
            (e.kind, e.world, e.a, e.b) =
                ("world_changed_hands", world.into(), side(from), side(to));
        }
        EventKind::PactSigned { a, b } => (e.kind, e.a, e.b) = ("pact_signed", side(a), side(b)),
        EventKind::PactLapsed { a, b } => (e.kind, e.a, e.b) = ("pact_lapsed", side(a), side(b)),
        EventKind::PactBroken { by, with } => {
            (e.kind, e.a, e.b) = ("pact_broken", side(by), side(with));
        }
        EventKind::LeaderSucceeded {
            faction,
            archetype,
            name,
            desperate,
            overthrown,
        } => {
            let f = sim.factions().get(usize::from(faction))?;
            let how = if overthrown { 2 } else { i64::from(desperate) };
            (e.kind, e.a, e.b) = ("leader_succeeded", side(faction), how);
            e.note = leader_text(f, archetype, name);
        }
        _ => return military::entry(e, kind, sim),
    }
    Some(e)
}

/// "Ines Varga, Cautious diplomat".
fn leader_text(f: &Faction, archetype: u16, name: u16) -> String {
    f.leader_defs
        .get(usize::from(archetype))
        .and_then(|d| {
            Some(format!(
                "{}, {}",
                d.names.get(usize::from(name))?,
                d.archetype
            ))
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
