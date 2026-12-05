//! Reputation (`factions/reputation.toml`; DESIGN.md §5c, Stage 9 part 2):
//! the deed tags, the standing scale and its tiers, drift, and what
//! standing does. What each faction values is in `factions.toml`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

pub const REPUTATION_FILE: &str = "factions/reputation.toml";

/// Tiers either side of neutral: Welcome, Honoured, Kin (and Unwelcome,
/// Marked, Anathema).
pub const TIERS: usize = 3;

/// Every tier from Anathema to Kin, neutral in the middle.
pub const TIER_COUNT: usize = 2 * TIERS + 1;

/// The deed tags (the list is decided, DESIGN.md Draft 72). Content must
/// define each; it may add more.
pub const DEED_TAGS: [&str; 12] = [
    "aid",
    "trade",
    "smuggle",
    "betray",
    "kill",
    "spare",
    "rescue",
    "raid",
    "pay_tribute",
    "defy",
    "break_contract",
    "explore",
];

/// Largest weight an entity may give a tag, either sign.
pub const MAX_WEIGHT: i32 = 100;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReputationContent {
    pub standing: StandingTuning,
    /// Deed tags by id; a tag's index is its place in id order.
    pub tags: BTreeMap<String, TagDef>,
    /// What independent worlds value, by tag id (-100..100).
    #[serde(default)]
    pub independent: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StandingTuning {
    /// Standing runs -scale..scale.
    pub scale: i32,
    /// Tier thresholds either side of neutral, rising.
    pub tiers: [i32; TIERS],
    /// Points a day standing drifts toward neutral (never across the
    /// threshold of the tier it is in).
    pub drift_per_day: i32,
    /// Share (%) of another faction's change that spills onto a faction,
    /// times its affinity for that faction / 100.
    pub spill_pct: i32,
    /// Days a world keeps its log of deeds for news to carry off.
    pub log_days: u32,
    /// Days a crew remembers being turned away from a world.
    pub refused_days: u32,
    /// Chance (%) a new leader lifts each of its faction's blacklists.
    pub lift_pct: u32,
    /// Price change (%) a world gives at each tier, Anathema to Kin.
    pub price_pct: [i32; TIER_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TagDef {
    /// Standing one deed moves for an entity weighing the tag 100.
    pub size: i32,
    /// The furthest from neutral this tag alone can push standing.
    pub ceiling: i32,
    /// How one deed moves the doer's alignment, per mille of the scale:
    /// principled (+) or mercenary (-), merciful (+) or ruthless (-).
    #[serde(default)]
    pub principled: i32,
    #[serde(default)]
    pub merciful: i32,
}

impl ReputationContent {
    /// The index of tag `id`, if it exists.
    #[must_use]
    pub fn tag(&self, id: &str) -> Option<u8> {
        let i = self.tags.keys().position(|k| k == id)?;
        u8::try_from(i).ok()
    }

    /// `values` (by tag id) as one weight per tag, in tag order (0 where
    /// none is given).
    #[must_use]
    pub fn weights(&self, values: &BTreeMap<String, i32>) -> Vec<i32> {
        self.tags
            .keys()
            .map(|k| values.get(k).copied().unwrap_or(0))
            .collect()
    }
}

/// Parses and checks `reputation.toml`.
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> Option<ReputationContent> {
    let r: ReputationContent = match toml::from_str(text) {
        Ok(r) => r,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    check_standing(file, &r.standing, errors);
    check_tags(file, &r, errors);
    check_values(file, "[independent]", &r.independent, &r, errors);
    Some(r)
}

fn check_standing(file: &str, s: &StandingTuning, errors: &mut Errors) {
    if s.scale <= 0 {
        errors.push(file, "[standing] scale must be above 0");
    }
    let rising = s.tiers.windows(2).all(|w| w[0] < w[1]);
    if !rising || s.tiers[0] <= 0 || s.tiers[TIERS - 1] > s.scale {
        errors.push(
            file,
            "[standing] tiers must rise, above 0 and no higher than the scale",
        );
    }
    if s.drift_per_day < 0 || !(0..=100).contains(&s.spill_pct) || s.lift_pct > 100 {
        errors.push(
            file,
            "[standing] drift_per_day must be 0 or more; spill_pct and lift_pct run 0-100",
        );
    }
    if s.price_pct.iter().any(|p| !(-50..=50).contains(p)) {
        errors.push(file, "[standing] price_pct runs -50 to 50");
    }
}

fn check_tags(file: &str, r: &ReputationContent, errors: &mut Errors) {
    for id in DEED_TAGS {
        if !r.tags.contains_key(id) {
            errors.push(file, format!("missing deed tag [tags.{id}]"));
        }
    }
    let scale = r.standing.scale;
    for (id, t) in &r.tags {
        if !(0..=scale).contains(&t.size) || !(0..=scale).contains(&t.ceiling) {
            errors.push(
                file,
                format!("[tags.{id}] size and ceiling run 0 to the scale"),
            );
        }
        if t.principled.abs() > scale || t.merciful.abs() > scale {
            errors.push(
                file,
                format!("[tags.{id}] principled and merciful run -scale to scale"),
            );
        }
    }
    if r.tags.len() > usize::from(u8::MAX) {
        errors.push(file, "at most 255 deed tags");
    }
}

/// Checks one set of values (`what` names it): known tags, -100..100.
pub fn check_values(
    file: &str,
    what: &str,
    values: &BTreeMap<String, i32>,
    r: &ReputationContent,
    errors: &mut Errors,
) {
    for (tag, w) in values {
        if !r.tags.contains_key(tag) {
            errors.push(file, format!("{what} values unknown deed tag `{tag}`"));
        }
        if w.abs() > MAX_WEIGHT {
            errors.push(file, format!("{what} value for `{tag}` runs -100 to 100"));
        }
    }
}

#[cfg(test)]
mod tests;
