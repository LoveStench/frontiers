//! Crews (`crews/crews.toml`, `crews/names.toml`; DESIGN.md §5c, Stage 9
//! part 4): how crews hold opinions of the ships they meet, which records
//! are kept, how a crew weighs the deeds it sees, and the name lists.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;
use crate::reputation::{MAX_WEIGHT, TIERS};

pub const CREWS_FILE: &str = "crews/crews.toml";
pub const CREW_NAMES_FILE: &str = "crews/names.toml";

/// Everything about crews, both files together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewsContent {
    pub opinions: OpinionTuning,
    pub records: RecordTuning,
    /// How a crew weighs each deed tag it notices, by tag id. Tags not
    /// listed go unnoticed.
    pub values: BTreeMap<String, CrewValue>,
    pub names: CrewNames,
}

/// `crews.toml` as written.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct CrewsFile {
    opinions: OpinionTuning,
    records: RecordTuning,
    #[serde(default)]
    values: BTreeMap<String, CrewValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OpinionTuning {
    /// Most other crews one crew holds an opinion of.
    pub cap: u32,
    /// Every this many days an opinion drifts one point toward neutral
    /// (never across the threshold of its tier).
    pub drift_days: u32,
    /// A deed moves an opinion by the tag's size x this / 100 x the
    /// crew's weight / 100 (crews meet rarely, so each meeting counts).
    pub size_pct: u32,
    /// Crews that hold each other at this tier or better gossip (1-3).
    pub gossip_tier: i8,
    /// Weight a rescued crew gives its rescuer's `rescue` deed.
    pub rescued_weight: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordTuning {
    /// Dead crews' records kept (the newest), besides notable ones.
    pub dead_kept: u32,
    /// Contracts done that make a dead crew notable.
    pub notable_contracts: u32,
}

/// How a crew weighs one tag: `base`, plus `principled` and `merciful`
/// times its alignment on each axis / the scale (held to -100..100).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrewValue {
    #[serde(default)]
    pub base: i32,
    #[serde(default)]
    pub principled: i32,
    #[serde(default)]
    pub merciful: i32,
}

impl CrewValue {
    /// The weight a crew with `alignment` (principled, merciful; each
    /// -scale..scale) gives the tag.
    #[must_use]
    pub fn weight(&self, alignment: [i32; 2], scale: i32) -> i32 {
        let scale = i64::from(scale.max(1));
        let axis = |w: i32, a: i32| i64::from(w) * i64::from(a) / scale;
        let w = i64::from(self.base)
            + axis(self.principled, alignment[0])
            + axis(self.merciful, alignment[1]);
        let max = i64::from(MAX_WEIGHT);
        i32::try_from(w.clamp(-max, max)).unwrap_or(0)
    }
}

/// Placeholder word lists: a crew is "<crew> <kind>", a ship "<first>
/// <second>".
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrewNames {
    pub crew: Vec<String>,
    pub kind: Vec<String>,
    pub ship_first: Vec<String>,
    pub ship_second: Vec<String>,
}

/// Parses and checks `crews.toml` (its tags are checked against the
/// reputation content later).
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> Option<CrewsParts> {
    let c: CrewsFile = match toml::from_str(text) {
        Ok(c) => c,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    check(file, &c, errors);
    Some(CrewsParts {
        opinions: c.opinions,
        records: c.records,
        values: c.values,
    })
}

/// Parses and checks `names.toml`.
pub fn parse_names(file: &str, text: &str, errors: &mut Errors) -> Option<CrewNames> {
    let n: CrewNames = match toml::from_str(text) {
        Ok(n) => n,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    let lists = [
        ("crew", &n.crew),
        ("kind", &n.kind),
        ("ship_first", &n.ship_first),
        ("ship_second", &n.ship_second),
    ];
    for (what, list) in lists {
        if list.is_empty() || list.len() > usize::from(u16::MAX) {
            errors.push(file, format!("`{what}` needs 1 to 65535 names"));
        }
        if list.iter().any(|s| s.trim().is_empty()) {
            errors.push(file, format!("`{what}` has an empty name"));
        }
    }
    Some(n)
}

/// `crews.toml` parsed, waiting for the names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrewsParts {
    pub opinions: OpinionTuning,
    pub records: RecordTuning,
    pub values: BTreeMap<String, CrewValue>,
}

impl CrewsParts {
    /// Both files together.
    #[must_use]
    pub fn with_names(self, names: CrewNames) -> CrewsContent {
        CrewsContent {
            opinions: self.opinions,
            records: self.records,
            values: self.values,
            names,
        }
    }
}

fn check(file: &str, c: &CrewsFile, errors: &mut Errors) {
    let o = &c.opinions;
    if o.cap == 0 || o.cap > 255 {
        errors.push(file, "[opinions] cap runs 1-255");
    }
    if o.drift_days == 0 || o.size_pct == 0 || o.size_pct > 1000 {
        errors.push(
            file,
            "[opinions] drift_days must be above 0 and size_pct run 1-1000",
        );
    }
    let most = i8::try_from(TIERS).unwrap_or(i8::MAX);
    if !(1..=most).contains(&o.gossip_tier) {
        errors.push(file, "[opinions] gossip_tier runs 1 (Welcome) to 3 (Kin)");
    }
    if o.rescued_weight.abs() > MAX_WEIGHT {
        errors.push(file, "[opinions] rescued_weight runs -100 to 100");
    }
    for (tag, v) in &c.values {
        if [v.base, v.principled, v.merciful]
            .iter()
            .any(|w| w.abs() > MAX_WEIGHT)
        {
            errors.push(file, format!("[values.{tag}] weights run -100 to 100"));
        }
    }
    if c.values.contains_key("trade") {
        errors.push(file, "[values.trade]: crews never notice trading");
    }
}

#[cfg(test)]
mod tests;
