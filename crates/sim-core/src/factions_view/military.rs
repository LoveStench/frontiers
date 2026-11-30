//! The Factions tab's military side: each faction's fleets and wars, the
//! pirate cells, and war and pirate headlines.

use super::ChronicleEntry;
use crate::event::EventKind;
use crate::sim::Sim;

/// One fleet as the dev view shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FleetLine {
    pub id: u32,
    pub ships: u32,
    pub strength: u32,
    /// The system it is in; `None` under way.
    pub system: Option<u16>,
    /// Where it has been told to be.
    pub station: u16,
    /// Days in a row without supply.
    pub hungry_days: u32,
}

/// One pirate cell as the dev view shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellLine {
    pub id: u16,
    /// The clan's name.
    pub clan: String,
    /// Its haven world, and the system where it lies in wait.
    pub haven: u16,
    pub system: u16,
    pub ships: u32,
    pub credits: u64,
}

/// Faction `owner`'s fleets.
pub(super) fn fleets(sim: &Sim, owner: u8) -> Vec<FleetLine> {
    let m = sim.military();
    m.fleets_of(owner)
        .map(|f| FleetLine {
            id: f.id,
            ships: u32::try_from(f.ships.len()).unwrap_or(u32::MAX),
            strength: f.strength(&m.classes),
            system: f.system(),
            station: f.station,
            hungry_days: f.hungry_days,
        })
        .collect()
}

/// Ships faction `owner` has in its yards.
pub(super) fn building(sim: &Sim, owner: u8) -> u32 {
    let n = sim
        .military()
        .yards
        .iter()
        .filter(|y| y.owner == owner)
        .count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Faction `me`'s wars: (enemy, days at war).
pub(super) fn wars(sim: &Sim, me: u8) -> Vec<(u8, u32)> {
    let today = sim.economy().day;
    sim.wars()
        .wars
        .iter()
        .filter_map(|w| {
            let enemy = if w.a == me {
                w.b
            } else if w.b == me {
                w.a
            } else {
                return None;
            };
            Some((enemy, today.saturating_sub(w.since)))
        })
        .collect()
}

/// Every pirate cell.
pub(super) fn cells(sim: &Sim) -> Vec<CellLine> {
    sim.pirates()
        .cells
        .iter()
        .map(|c| CellLine {
            id: c.id,
            clan: sim.pirates().clan_name(c.id).to_owned(),
            haven: c.haven,
            system: c.system,
            ships: c.size(),
            credits: c.credits,
        })
        .collect()
}

/// War and pirate headlines, then hegemony's (fields as described on `ChronicleEntry`).
pub(super) fn entry(mut e: ChronicleEntry, kind: &EventKind, sim: &Sim) -> Option<ChronicleEntry> {
    e.note = clan_note(kind, sim);
    match *kind {
        EventKind::WarDeclared { by, on } => {
            (e.kind, e.a, e.b) = ("war_declared", by.into(), on.into());
        }
        EventKind::PeaceMade { a, b, days } => {
            (e.kind, e.a, e.b, e.days) = ("peace_made", a.into(), b.into(), days);
        }
        EventKind::BattleFought {
            system,
            a,
            b,
            lost_a,
            lost_b,
        } => {
            (e.kind, e.a, e.b, e.system) = ("battle_fought", a.into(), b.into(), system.into());
            e.lost = [lost_a.into(), lost_b.into()];
        }
        EventKind::PirateCellFormed { cell, haven } => {
            (e.kind, e.a, e.world) = ("pirate_cell_formed", cell.into(), haven.into());
        }
        EventKind::PirateCellGone { cell } => (e.kind, e.a) = ("pirate_cell_gone", cell.into()),
        EventKind::ClanAbsorbed { winner, loser } => {
            (e.kind, e.a, e.b) = ("clan_absorbed", winner.into(), loser.into());
        }
        EventKind::ClanScattered {
            cell,
            faction,
            haven,
        } => {
            (e.kind, e.a, e.b) = ("clan_scattered", faction.into(), cell.into());
            e.world = haven.into();
        }
        _ => return fate_entry(e, kind),
    }
    Some(e)
}

/// Fates' headlines, then hegemony's.
fn fate_entry(mut e: ChronicleEntry, kind: &EventKind) -> Option<ChronicleEntry> {
    match *kind {
        EventKind::FactionAbsorbed { faction, by, .. } => {
            (e.kind, e.a, e.b) = ("faction_absorbed", faction.into(), by.into());
        }
        EventKind::FactionCollapsed { faction, .. } => {
            (e.kind, e.a) = ("faction_collapsed", faction.into());
        }
        EventKind::FactionReturned { faction, world } => {
            (e.kind, e.a, e.world) = ("faction_returned", faction.into(), world.into());
        }
        _ => return hegemony_entry(e, kind),
    }
    Some(e)
}

/// The clan a pirate headline names (both, when one absorbs another).
fn clan_note(kind: &EventKind, sim: &Sim) -> String {
    let clan = |id: u16| sim.pirates().clan_name(id).to_owned();
    match *kind {
        EventKind::PirateCellFormed { cell, .. }
        | EventKind::PirateCellGone { cell }
        | EventKind::ClanScattered { cell, .. } => clan(cell),
        EventKind::ClanAbsorbed { winner, loser } => {
            format!("The {} clan beats the {} clan", clan(winner), clan(loser))
        }
        _ => String::new(),
    }
}

/// Hegemony, favours and coalition headlines.
fn hegemony_entry(mut e: ChronicleEntry, kind: &EventKind) -> Option<ChronicleEntry> {
    match *kind {
        EventKind::HegemonyBegan { faction, score } => {
            (e.kind, e.a, e.b) = ("hegemony_began", faction.into(), score.into());
        }
        EventKind::HegemonyEnded { faction, days } => {
            (e.kind, e.a, e.days) = ("hegemony_ended", faction.into(), days);
        }
        EventKind::FavoursBegan { faction } => (e.kind, e.a) = ("favours_began", faction.into()),
        EventKind::FavoursFailed { faction, spent } => {
            (e.kind, e.a) = ("favours_failed", faction.into());
            e.b = i64::try_from(spent).unwrap_or(i64::MAX);
        }
        EventKind::CoalitionJoined { member, against } => {
            (e.kind, e.a, e.b) = ("coalition_joined", member.into(), against.into());
        }
        EventKind::CoalitionLeft {
            member,
            against,
            days,
        } => {
            (e.kind, e.a, e.b, e.days) = ("coalition_left", member.into(), against.into(), days);
        }
        _ => return None,
    }
    Some(e)
}
