//! What the dev god view's Factions tab shows: each faction's beliefs next
//! to the truth, and the latest headlines. Built at most once per game hour.

use sim_beliefs::belief::Heard;

use crate::event::{EventId, EventKind};
use crate::sim::{Sim, is_headline};
use crate::time::{HOURS_PER_DAY, TICKS_PER_HOUR};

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
}

/// One headline: `kind` is `galaxy_generated`, `famine_began` or
/// `famine_ended`; `world` is -1 where it does not apply; `days` is a
/// famine's length when it ends (else 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChronicleEntry {
    pub day: u64,
    pub kind: &'static str,
    pub world: i64,
    pub days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactionsView {
    pub factions: Vec<FactionView>,
    /// The newest headlines, oldest first.
    pub chronicle: Vec<ChronicleEntry>,
}

impl FactionsView {
    #[must_use]
    pub fn of(sim: &Sim) -> Self {
        let factions = sim.factions().iter().map(faction_view).collect();
        Self {
            factions,
            chronicle: chronicle(sim),
        }
    }
}

fn faction_view(f: &crate::factions::Faction) -> FactionView {
    FactionView {
        id: f.id.clone(),
        name: f.name.clone(),
        region: f.region,
        hub: f.hub,
        worlds: f
            .beliefs
            .worlds
            .iter()
            .map(|s| {
                s.as_ref().map(|s| WorldBelief {
                    day: s.day,
                    people: s.people,
                    short: s.short,
                })
            })
            .collect(),
        heard: f.beliefs.heard.clone(),
    }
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
        .filter_map(|e| entry(e.tick.0 / (TICKS_PER_HOUR * HOURS_PER_DAY), &e.kind))
        .collect();
    let skip = all.len().saturating_sub(CHRONICLE_LINES);
    all[skip..].to_vec()
}

fn entry(day: u64, kind: &EventKind) -> Option<ChronicleEntry> {
    let (kind, world, days) = match *kind {
        EventKind::GalaxyGenerated { .. } => ("galaxy_generated", -1, 0),
        EventKind::FamineBegan { world, .. } => ("famine_began", world.into(), 0),
        EventKind::FamineEnded { world, days, .. } => ("famine_ended", world.into(), days),
        _ => return None,
    };
    Some(ChronicleEntry {
        day,
        kind,
        world,
        days,
    })
}

#[cfg(test)]
mod tests;
