//! Contracts (`contracts/contracts.toml`; DESIGN.md §6b, Stage 9 part 3):
//! boards, who pays, and the numbers for each kind. Which goods each
//! faction bans is in `factions.toml`.

use serde::{Deserialize, Serialize};

use crate::error::Errors;

pub const CONTRACTS_FILE: &str = "contracts/contracts.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContractsContent {
    pub board: BoardTuning,
    pub delivery: DeliveryTuning,
    pub scout: ScoutTuning,
    pub rescue: RescueTuning,
    pub smuggle: SmuggleTuning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BoardTuning {
    /// Open local contracts a world's board holds at once.
    pub local_max: u32,
    /// Open big contracts of each kind a faction hub holds at once.
    pub big_max: u32,
    /// A world refuses contracts to a crew at this tier or worse.
    pub refuse_tier: i32,
    /// Share (%) of traders' sales to an independent world for its purse.
    pub purse_pct: u32,
    /// A faction posts only from credits above its reserve x this / 100.
    pub reserve_pct: u32,
    /// Share (%) of its daily levy a faction puts into its contract fund.
    pub levy_pct: u32,
    /// Most its contract fund holds, in days of its levy.
    pub fund_days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryTuning {
    /// Premium, % of base price x units.
    pub premium_pct: u32,
    /// The premium when the poster's people are hungry.
    pub hungry_premium_pct: u32,
    pub max_units: u32,
    pub days: u32,
    pub big_days: u32,
    /// `aid` deeds a big delivery counts as.
    pub big_deeds: u32,
    /// Bond for a big contract, % of its reward.
    pub bond_pct: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScoutTuning {
    pub stale_days: u32,
    pub reward: u32,
    pub days: u32,
    pub per_faction: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RescueTuning {
    pub stranded_pct: u32,
    pub stranded_days: u32,
    pub reward: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SmuggleTuning {
    pub units: u32,
    /// Reward, % of the goods' base value.
    pub reward_pct: u32,
    /// Influence the holder loses at the world per delivery.
    pub influence: u32,
    pub caught_pct: u32,
    pub caught_unpatrolled_pct: u32,
    pub days: u32,
    pub per_faction: u32,
    /// Crews more principled than this will not smuggle.
    pub principled_max: i32,
}

/// Parses and checks `contracts.toml`.
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> Option<ContractsContent> {
    let c: ContractsContent = match toml::from_str(text) {
        Ok(c) => c,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    check(file, &c, errors);
    Some(c)
}

fn check(file: &str, c: &ContractsContent, errors: &mut Errors) {
    let b = &c.board;
    if !(-3..=0).contains(&b.refuse_tier) {
        errors.push(file, "[board] refuse_tier runs -3 (Anathema) to 0");
    }
    if b.purse_pct > 100 {
        errors.push(file, "[board] purse_pct runs 0-100");
    }
    if b.levy_pct > 100 || b.fund_days > 365 {
        errors.push(file, "[board] levy_pct runs 0-100 and fund_days 0-365");
    }
    let d = &c.delivery;
    if d.max_units == 0 || d.days == 0 || d.big_days == 0 {
        errors.push(
            file,
            "[delivery] max_units, days and big_days must be above 0",
        );
    }
    if d.bond_pct > 100 {
        errors.push(file, "[delivery] bond_pct runs 0-100");
    }
    if c.scout.days == 0 || c.smuggle.days == 0 || c.smuggle.units == 0 {
        errors.push(
            file,
            "[scout] and [smuggle] days, and [smuggle] units, must be above 0",
        );
    }
    let r = &c.rescue;
    if r.stranded_pct > 100 || r.stranded_days == 0 {
        errors.push(
            file,
            "[rescue] stranded_pct runs 0-100 and stranded_days is above 0",
        );
    }
    let s = &c.smuggle;
    if s.caught_pct > 100 || s.caught_unpatrolled_pct > 100 {
        errors.push(file, "[smuggle] caught chances run 0-100");
    }
}

#[cfg(test)]
mod tests;
