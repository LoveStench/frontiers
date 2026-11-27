//! Converts the factions view into Godot values for the dev god view's
//! Factions tab. Holds no game rules.

use godot::prelude::*;
use sim_core::factions_view::{ChronicleEntry, FactionView, FactionsView};

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// `{factions, chronicle}`.
/// - faction: `{id, name, region, hub, seen_day, people, short, heard}`;
///   `seen_day`, `people` and `short` are per-world arrays (galaxy order),
///   with `seen_day` -1 where the faction knows nothing; `short` is a
///   bitset of goods believed short. `heard`: `[{world, good, began,
///   seen_day, learned_day}]`, oldest first.
/// - chronicle: `[{day, kind, world, days}]`, oldest first; `kind`
///   is `galaxy_generated`, `famine_began` or `famine_ended` (`days`: the
///   famine's length).
#[must_use]
pub fn factions(v: &FactionsView) -> VarDictionary {
    let factions: VarArray = v.factions.iter().map(|f| faction(f).to_variant()).collect();
    let chronicle: VarArray = v.chronicle.iter().map(|e| entry(e).to_variant()).collect();
    vdict! {
        "factions" => &factions.to_variant(),
        "chronicle" => &chronicle.to_variant(),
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
    vdict! {
        "id" => f.id.as_str(),
        "name" => f.name.as_str(),
        "region" => i64::from(f.region),
        "hub" => i64::from(f.hub),
        "seen_day" => &seen.to_variant(),
        "people" => &people.to_variant(),
        "short" => &short.to_variant(),
        "heard" => &heard.to_variant(),
    }
}

fn entry(e: &ChronicleEntry) -> VarDictionary {
    vdict! {
        "day" => to_i64(e.day),
        "kind" => e.kind,
        "world" => e.world,
        "days" => i64::from(e.days),
    }
}
