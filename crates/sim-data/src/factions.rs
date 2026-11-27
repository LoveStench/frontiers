//! Faction definitions (`factions/factions.toml`) and history tuning
//! (`history/history.toml`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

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
}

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
