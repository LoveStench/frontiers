//! Converts the factions view into Godot values for the dev god view's
//! Factions tab. Holds no game rules.

use godot::prelude::*;
use sim_core::factions_view::{CellLine, ChronicleEntry, FactionView, FactionsView, FleetLine};

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// `{factions, control, chronicle, pirates}`.
/// - faction: `{id, name, region, hub, seen_day, people, short, ruler,
///   heard, treasury, held, peak, leader, pacts, influence}`; `seen_day`,
///   `people`, `short` and `ruler` are its beliefs per world (galaxy
///   order), with `seen_day` -1 where it knows nothing, `short` a bitset of
///   goods believed short and `ruler` who it saw holding the world (faction
///   index, -1 for no one). `heard`: `[{world, good, began, seen_day,
///   learned_day}]`, oldest first. `pacts`: `[{with, until_day}]`.
///   `influence`: its true influence per world. `fleets`: `[{id, ships,
///   strength, system, station, hungry_days}]` (`system` -1 under way);
///   `building`: ships in its yards; `wars`: `[{with, days}]`.
/// - control: who truly holds each world (faction index, -1 for no one).
/// - chronicle: `[{day, kind, world, days, a, b, note, system, lost_a,
///   lost_b}]`, oldest first (kinds and fields as
///   `sim_core::factions_view::ChronicleEntry`).
/// - pirates: `[{id, clan, haven, system, ships, credits}]` (`haven` a world).
#[must_use]
pub fn factions(v: &FactionsView) -> VarDictionary {
    let factions: VarArray = v.factions.iter().map(|f| faction(f).to_variant()).collect();
    let chronicle: VarArray = v.chronicle.iter().map(|e| entry(e).to_variant()).collect();
    let control: PackedInt64Array = v.control.iter().map(|&c| side(c)).collect();
    let pirates: VarArray = v.pirates.iter().map(|c| cell(c).to_variant()).collect();
    vdict! {
        "factions" => &factions.to_variant(),
        "control" => &control.to_variant(),
        "chronicle" => &chronicle.to_variant(),
        "pirates" => &pirates.to_variant(),
    }
}

fn cell(c: &CellLine) -> VarDictionary {
    vdict! {
        "id" => i64::from(c.id),
        "clan" => &GString::from(c.clan.as_str()).to_variant(),
        "haven" => i64::from(c.haven),
        "system" => i64::from(c.system),
        "ships" => i64::from(c.ships),
        "credits" => to_i64(c.credits),
    }
}

fn fleet(f: &FleetLine) -> VarDictionary {
    vdict! {
        "id" => i64::from(f.id),
        "ships" => i64::from(f.ships),
        "strength" => i64::from(f.strength),
        "system" => f.system.map_or(-1, i64::from),
        "station" => i64::from(f.station),
        "hungry_days" => i64::from(f.hungry_days),
    }
}

/// Fleets, ships building and wars.
fn add_military(out: &mut VarDictionary, f: &FactionView) {
    let fleets: VarArray = f.fleets.iter().map(|x| fleet(x).to_variant()).collect();
    let wars: VarArray = f
        .wars
        .iter()
        .map(|&(with, days)| {
            vdict! { "with" => i64::from(with), "days" => i64::from(days) }.to_variant()
        })
        .collect();
    out.set("fleets", &fleets.to_variant());
    out.set("building", i64::from(f.building));
    out.set("wars", &wars.to_variant());
}

/// A faction index, or -1 for no one.
fn side(c: u8) -> i64 {
    if c == sim_core::factions::INDEPENDENT {
        -1
    } else {
        i64::from(c)
    }
}

fn faction(f: &FactionView) -> VarDictionary {
    let seen: PackedInt64Array = f
        .worlds
        .iter()
        .map(|w| w.map_or(-1, |w| i64::from(w.day)))
        .collect();
    let people: PackedInt64Array = f
        .worlds
        .iter()
        .map(|w| w.map_or(0, |w| to_i64(w.people)))
        .collect();
    let short: PackedInt64Array = f
        .worlds
        .iter()
        .map(|w| w.map_or(0, |w| i64::from(w.short)))
        .collect();
    let heard: VarArray = f
        .heard
        .iter()
        .map(|h| {
            vdict! {
                "world" => i64::from(h.world), "good" => i64::from(h.good), "began" => h.began,
                "seen_day" => i64::from(h.seen_day), "learned_day" => i64::from(h.learned_day),
            }
            .to_variant()
        })
        .collect();
    let mut out = vdict! {
        "id" => f.id.as_str(),
        "name" => f.name.as_str(),
        "region" => i64::from(f.region),
        "hub" => i64::from(f.hub),
        "seen_day" => &seen.to_variant(),
        "people" => &people.to_variant(),
        "short" => &short.to_variant(),
        "heard" => &heard.to_variant(),
    };
    add_state(&mut out, f);
    add_military(&mut out, f);
    out
}

/// Ruler beliefs, treasury, holdings, leader, pacts and true influence.
fn add_state(out: &mut VarDictionary, f: &FactionView) {
    let ruler: PackedInt64Array = f
        .worlds
        .iter()
        .map(|w| w.map_or(-1, |w| side(w.ruler)))
        .collect();
    let influence: PackedInt64Array = f.influence.iter().map(|&i| i64::from(i)).collect();
    let pacts: VarArray = f
        .pacts
        .iter()
        .map(|&(with, until)| {
            vdict! { "with" => i64::from(with), "until_day" => i64::from(until) }.to_variant()
        })
        .collect();
    out.set("ruler", &ruler.to_variant());
    out.set("treasury", to_i64(f.treasury));
    out.set("held", i64::from(f.held));
    out.set("peak", i64::from(f.peak));
    out.set("hegemony", i64::from(f.hegemony));
    out.set("hegemon", f.hegemon);
    out.set(
        "coalition_against",
        f.coalition_against.map_or(-1, i64::from),
    );
    out.set("leader", f.leader.as_str());
    out.set("pacts", &pacts.to_variant());
    out.set("influence", &influence.to_variant());
}

fn entry(e: &ChronicleEntry) -> VarDictionary {
    vdict! {
        "day" => to_i64(e.day),
        "kind" => e.kind,
        "world" => e.world,
        "days" => i64::from(e.days),
        "a" => e.a,
        "b" => e.b,
        "note" => e.note.as_str(),
        "system" => e.system,
        "lost_a" => i64::from(e.lost[0]),
        "lost_b" => i64::from(e.lost[1]),
    }
}
