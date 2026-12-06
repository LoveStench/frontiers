//! Faction definitions (`factions/factions.toml`), faction tuning
//! (`factions/tuning.toml`, in `tuning`) and history tuning
//! (`history/history.toml`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

pub use traits::{
    ChallengeTuning, ConquestTuning, Growth, Manpower, ProvocationTuning, Restraint, Supplier,
    Traits, WarNeed,
};
pub use tuning::{
    CoalitionTuning, FACTION_TUNING_FILE, FactionTuning, FateTuning, FavourTuning, HegemonyTuning,
    WarTuning, parse_tuning,
};

mod traits;
mod tuning;

pub const FACTIONS_FILE: &str = "factions/factions.toml";
pub const HISTORY_FILE: &str = "history/history.toml";

/// Region roles a faction can start in.
pub const HOME_ROLES: [&str; 2] = ["home_central", "home_edge"];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FactionDef {
    pub name: String,
    /// The region role it starts in (`home_central` or `home_edge`).
    pub home: String,
    /// What it wants: weights (0-100) on the shared actions.
    pub drives: Drives,
    /// How rarely it breaks a deal (0-100).
    pub principle: u32,
    /// How much fleet it keeps per world held (0-100).
    pub navy: u32,
    /// Its appetite for starting wars (0-100).
    pub aggression: u32,
    /// How keen it is to buy loyalty in strife (0-100; §8.1 favours).
    #[serde(default)]
    pub favours: u32,
    /// How it feels about each other faction (-100 to 100), by id.
    #[serde(default)]
    pub affinity: BTreeMap<String, i32>,
    /// What becomes of it when beaten (§7b fates).
    #[serde(default)]
    pub piracy: PiracyDef,
    /// The archetypes its leaders are drawn from (at least one).
    pub leaders: Vec<LeaderDef>,
    /// Restraint, war need, manpower, succession by challenge (Stage 8d);
    /// none unless given.
    #[serde(default)]
    pub traits: Traits,
    /// How each deed tag moves its opinion of whoever did it (-100 to
    /// 100, by tag id; §5c, `reputation.toml`).
    #[serde(default)]
    pub values: BTreeMap<String, i32>,
    /// Goods it bans in its worlds, by id: rivals pay smugglers to carry
    /// them in (§6b). Its markets still trade them for now.
    #[serde(default)]
    pub banned: Vec<String>,
}

/// What becomes of a beaten faction (DESIGN.md §7b fates).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PiracyDef {
    /// How likely (0-100) it turns pirate rather than joining a friend.
    pub chance: u32,
    /// Clans it forms when it does, and their temperament (an id in
    /// `fleets.toml`).
    pub cells: u32,
    pub temper: String,
    /// Clans of deserters left behind when it joins a friend.
    pub deserters: u32,
}

/// Weights on the shared actions (DESIGN.md §7b decision-making).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Drives {
    #[serde(default)]
    pub expand: i32,
    #[serde(default)]
    pub consolidate: i32,
    #[serde(default)]
    pub pact: i32,
}

impl Drives {
    /// The three weights, in a fixed order (expand, consolidate, pact).
    #[must_use]
    pub fn all(&self) -> [i32; 3] {
        [self.expand, self.consolidate, self.pact]
    }
}

/// A leader archetype: names to draw from and how it tilts the drives.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LeaderDef {
    pub archetype: String,
    pub names: Vec<String>,
    /// Added to the drives while a leader of this kind rules; each leader
    /// draws every value between 0 and this (keeping its sign).
    #[serde(default)]
    pub tilt: Drives,
}

/// Largest tilt a leader archetype may give one drive (either sign).
pub const MAX_TILT: i32 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryTuning {
    pub full_detail_days: u32,
    /// Days in a row a world's people must be dying of hunger to call it
    /// a famine (and fed again to call it over).
    pub famine_after_days: u32,
    /// A famine starting within this many years of the same world's last
    /// one is recurring: counted per decade, not a headline.
    pub famine_repeat_years: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FactionsFile {
    factions: BTreeMap<String, FactionDef>,
}

/// Parses and checks `factions.toml`: every faction has a name and a home
/// role; at most one central and two edge homes (what generation makes).
pub fn parse_factions(file: &str, text: &str, errors: &mut Errors) -> BTreeMap<String, FactionDef> {
    let factions = match toml::from_str::<FactionsFile>(text) {
        Ok(f) => f.factions,
        Err(e) => {
            errors.push(file, e.to_string());
            return BTreeMap::new();
        }
    };
    for (id, f) in &factions {
        if f.name.trim().is_empty() {
            errors.push(file, format!("[factions.{id}] name is empty"));
        }
        check_character(file, id, f, &factions, errors);
        if !HOME_ROLES.contains(&f.home.as_str()) {
            errors.push(
                file,
                format!(
                    "[factions.{id}] unknown home `{}` (use {})",
                    f.home,
                    HOME_ROLES.join(", ")
                ),
            );
        }
    }
    for (role, most) in [("home_central", 1), ("home_edge", 2)] {
        let n = factions.values().filter(|f| f.home == role).count();
        if n > most {
            errors.push(
                file,
                format!("{n} factions start in `{role}` (at most {most})"),
            );
        }
    }
    factions
}

/// Drives, principle, affinity and leaders of faction `id`.
fn check_character(
    file: &str,
    id: &str,
    f: &FactionDef,
    all: &BTreeMap<String, FactionDef>,
    errors: &mut Errors,
) {
    if f.drives.all().iter().any(|d| !(0..=100).contains(d))
        || f.principle > 100
        || f.navy > 100
        || f.aggression > 100
        || f.favours > 100
        || f.piracy.chance > 100
    {
        errors.push(
            file,
            format!("[factions.{id}] drives and principle run 0-100"),
        );
    }
    for (other, a) in &f.affinity {
        if other == id || !all.contains_key(other) {
            errors.push(
                file,
                format!("[factions.{id}] affinity for unknown faction `{other}`"),
            );
        }
        if !(-100..=100).contains(a) {
            errors.push(
                file,
                format!("[factions.{id}] affinity for `{other}` runs -100 to 100"),
            );
        }
    }
    check_leaders(file, id, f, errors);
    traits::check_traits(file, id, &f.traits, errors);
}

/// Faction `id` has leader archetypes, each with names and a modest tilt.
fn check_leaders(file: &str, id: &str, f: &FactionDef, errors: &mut Errors) {
    if f.leaders.is_empty() {
        errors.push(
            file,
            format!("[factions.{id}] needs at least one leader archetype"),
        );
    }
    for l in &f.leaders {
        if l.names.is_empty() || l.names.iter().any(|n| n.trim().is_empty()) {
            errors.push(
                file,
                format!("[factions.{id}] leader `{}` needs names", l.archetype),
            );
        }
        if l.tilt.all().iter().any(|t| t.abs() > MAX_TILT) {
            errors.push(
                file,
                format!(
                    "[factions.{id}] leader `{}` tilt is beyond ±{MAX_TILT}",
                    l.archetype
                ),
            );
        }
    }
}

/// Parses and checks `history.toml`.
pub fn parse_history(file: &str, text: &str, errors: &mut Errors) -> Option<HistoryTuning> {
    let t: HistoryTuning = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    if t.full_detail_days == 0 {
        errors.push(file, "full_detail_days must be above 0");
    }
    if t.famine_after_days == 0 {
        errors.push(file, "famine_after_days must be above 0");
    }
    Some(t)
}

#[cfg(test)]
mod tests;
