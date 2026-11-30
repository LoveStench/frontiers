//! Economy content (DESIGN.md §5b): `economy/goods.toml`,
//! `economy/industries.toml` (what each world type makes, needs and wants)
//! and `economy/economy.toml` (tuning). Cross-checks against world types and
//! goods live in `content.rs`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

/// Scarcity tiers (§5b-2).
pub const TIERS: [&str; 3] = ["common", "mid", "rare"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EconomyContent {
    /// Goods by id, in id order (the order every per-good table uses).
    pub goods: BTreeMap<String, GoodDef>,
    /// Industries by world type id.
    pub industries: BTreeMap<String, IndustryDef>,
    pub tuning: EconomyTuning,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoodDef {
    pub name: String,
    pub base_price: u32,
    pub tier: String,
}

/// Amounts are per million people per day.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IndustryDef {
    /// Thousands of people.
    pub population: [u32; 2],
    #[serde(default)]
    pub makes: BTreeMap<String, u32>,
    #[serde(default)]
    pub needs: BTreeMap<String, u32>,
    #[serde(default)]
    pub wants: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EconomyTuning {
    pub population: PopulationTuning,
    pub market: MarketTuning,
    pub production: ProductionTuning,
    pub gaps: GapsTuning,
    pub traders: TraderTuning,
    pub player: PlayerTuning,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationTuning {
    pub needs: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MarketTuning {
    pub cover_days: u32,
    pub storage_days: u32,
    pub price_floor_pct: u32,
    pub price_ceiling_pct: u32,
    pub need_ceiling_pct: u32,
    pub trend_pct: u32,
    pub shortage_days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProductionTuning {
    pub min_output_pct: u32,
    pub growth_ppm_per_day: u32,
    pub decline_ppm_per_day: u32,
    pub met_for_growth_pct: u32,
    pub met_for_decline_pct: u32,
    /// The population grows only while each of its own needs (food, water)
    /// is stocked at or above this % of the wanted stock, so a world levels
    /// off below what it can be supplied with instead of cycling through
    /// famine (DESIGN.md §5b-3).
    pub grow_with_cover_pct: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GapsTuning {
    pub supply_pct: u32,
    /// A gap may leave a region making no less than this % of its own
    /// need of each staple (the people's own needs) at mid-range
    /// populations, where any gap can.
    pub staple_cover_pct: u32,
    pub important: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TraderTuning {
    pub per_ten_systems: u32,
    pub capacity: u32,
    pub bulk_pct: u32,
    pub bulk_capacity: u32,
    pub start_credits: u32,
    pub dock_hours: u32,
    /// Hours to fly between two planets of one system (§5f).
    pub flight_hours: u32,
    pub memory: u32,
    pub stale_pct_per_day: u32,
    pub min_margin_pct: u32,
    pub explore_pct: u32,
}

/// The player's trader (DESIGN.md §5b-4). Everything else about it (hold,
/// starting credits) uses the regular trader tuning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerTuning {
    /// Markets the player remembers (NPC traders: `traders.memory`).
    pub memory: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoodsFile {
    goods: BTreeMap<String, GoodDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndustriesFile {
    types: BTreeMap<String, IndustryDef>,
}

/// Most goods the content may define: the sim keeps per-good flags (such as
/// which goods a market needs) in a `u32` bitset.
pub const MAX_GOODS: usize = 32;

/// Parses and checks `goods.toml`.
pub fn parse_goods(file: &str, text: &str, errors: &mut Errors) -> BTreeMap<String, GoodDef> {
    let goods = match toml::from_str::<GoodsFile>(text) {
        Ok(f) => f.goods,
        Err(e) => {
            errors.push(file, e.to_string());
            return BTreeMap::new();
        }
    };
    if goods.is_empty() || goods.len() > MAX_GOODS {
        errors.push(file, format!("needs between 1 and {MAX_GOODS} goods"));
    }
    for (id, g) in &goods {
        if g.base_price == 0 {
            errors.push(file, format!("[goods.{id}] base_price must be above 0"));
        }
        if !TIERS.contains(&g.tier.as_str()) {
            errors.push(
                file,
                format!(
                    "[goods.{id}] unknown tier `{}` (use {})",
                    g.tier,
                    TIERS.join(", ")
                ),
            );
        }
    }
    goods
}

/// Parses and checks `industries.toml` (goods are checked in `content.rs`).
pub fn parse_industries(
    file: &str,
    text: &str,
    errors: &mut Errors,
) -> BTreeMap<String, IndustryDef> {
    let types = match toml::from_str::<IndustriesFile>(text) {
        Ok(f) => f.types,
        Err(e) => {
            errors.push(file, e.to_string());
            return BTreeMap::new();
        }
    };
    for (id, t) in &types {
        let [min, max] = t.population;
        if min == 0 || min > max {
            errors.push(
                file,
                format!("[types.{id}] population = [{min}, {max}] needs 0 < min <= max"),
            );
        }
    }
    types
}

/// Parses and checks `economy.toml`.
pub fn parse_tuning(file: &str, text: &str, errors: &mut Errors) -> Option<EconomyTuning> {
    let t: EconomyTuning = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    let positive = [
        ("market.cover_days", t.market.cover_days),
        ("market.storage_days", t.market.storage_days),
        ("market.price_floor_pct", t.market.price_floor_pct),
        ("traders.capacity", t.traders.capacity),
        ("traders.memory", t.traders.memory),
        ("player.memory", t.player.memory),
    ];
    for (name, value) in positive {
        if value == 0 {
            errors.push(file, format!("{name} must be above 0"));
        }
    }
    if t.market.price_floor_pct > 100
        || t.market.price_ceiling_pct < 100
        || t.market.need_ceiling_pct < t.market.price_ceiling_pct
    {
        errors.push(
            file,
            "market prices need floor <= 100% <= ceiling <= need ceiling",
        );
    }
    if t.production.min_output_pct > 100
        || t.traders.explore_pct > 100
        || t.production.grow_with_cover_pct > 100
    {
        errors.push(file, "percentages must be 100 or less");
    }
    Some(t)
}

#[cfg(test)]
mod tests;
