//! Galaxy generation content (DESIGN.md §14b): `galaxy/generation.toml`
//! (tuning and the rules every galaxy must pass), `galaxy/world_types.toml`
//! and `galaxy/names.csv` (syllables for generated names).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

/// World types the generator places itself; they must exist.
pub const HUB_TYPE: &str = "hub";
pub const WATER_TYPE: &str = "water";

/// Name table slots in `names.csv`.
pub const NAME_SLOTS: [&str; 4] = ["start", "middle", "end", "region"];

/// Everything galaxy generation reads from `data/galaxy/`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GalaxyContent {
    pub generation: Generation,
    /// World types by id, in id order.
    pub world_types: BTreeMap<String, WorldTypeDef>,
    pub names: NameTables,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Generation {
    pub units_per_hour: u32,
    pub max_attempts: u32,
    pub regions: RegionTuning,
    pub worlds: WorldTuning,
    pub rules: Rules,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegionTuning {
    pub border_gap: u32,
    pub ring_jitter_deg: u32,
    pub home_share: u32,
    pub starter_share: u32,
    pub independent_share: u32,
    pub min_spacing: u32,
    pub spread: u32,
    pub extra_borders: [u32; 2],
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorldTuning {
    pub per_system: [u32; 2],
    pub water: [u32; 2],
}

/// The §14b checks, as data so they can be tuned with the generator.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub lane_hours: [u32; 2],
    pub cross_region_days: [u32; 2],
    pub chokepoints: [u32; 2],
    pub chokepoint_detour: f64,
    /// Most hours from any world to the nearest world that makes food.
    pub food_hours: u32,
    /// The worlds within this many hours of a system must together make
    /// `water_near_pct` % of the water they need (mid-range populations).
    pub water_hours: u32,
    pub water_near_pct: u32,
}

/// Relative chances of a world type, by the role of the region it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoleWeights {
    pub home: u32,
    pub starter: u32,
    pub independent: u32,
    pub unclaimed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorldTypeDef {
    pub weights: RoleWeights,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldTypesFile {
    types: BTreeMap<String, WorldTypeDef>,
}

/// Name syllables by slot, in file order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NameTables {
    pub start: Vec<String>,
    pub middle: Vec<String>,
    pub end: Vec<String>,
    pub region: Vec<String>,
}

/// Parses and checks `generation.toml`.
pub fn parse_generation(file: &str, text: &str, errors: &mut Errors) -> Option<Generation> {
    let g: Generation = match toml::from_str(text) {
        Ok(g) => g,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    check_generation(file, &g, errors);
    Some(g)
}

fn check_generation(file: &str, g: &Generation, errors: &mut Errors) {
    let ranges = [
        ("regions.extra_borders", g.regions.extra_borders),
        ("worlds.per_system", g.worlds.per_system),
        ("worlds.water", g.worlds.water),
        ("rules.lane_hours", g.rules.lane_hours),
        ("rules.cross_region_days", g.rules.cross_region_days),
        ("rules.chokepoints", g.rules.chokepoints),
    ];
    for (name, [min, max]) in ranges {
        if min > max {
            errors.push(file, format!("{name} = [{min}, {max}]: min is above max"));
        }
    }
    let positive = [
        ("units_per_hour", g.units_per_hour),
        ("max_attempts", g.max_attempts),
        ("regions.min_spacing", g.regions.min_spacing),
        ("regions.spread", g.regions.spread),
        ("regions.home_share", g.regions.home_share),
        ("regions.starter_share", g.regions.starter_share),
        ("regions.independent_share", g.regions.independent_share),
        ("worlds.per_system (min)", g.worlds.per_system[0]),
        ("rules.food_hours", g.rules.food_hours),
        ("rules.water_hours", g.rules.water_hours),
        ("rules.water_near_pct", g.rules.water_near_pct),
    ];
    for (name, value) in positive {
        if value == 0 {
            errors.push(file, format!("{name} must be above 0"));
        }
    }
    if g.rules.chokepoint_detour <= 1.0 {
        errors.push(file, "rules.chokepoint_detour must be above 1");
    }
}

/// Parses and checks `world_types.toml`.
pub fn parse_world_types(
    file: &str,
    text: &str,
    errors: &mut Errors,
) -> BTreeMap<String, WorldTypeDef> {
    let types = match toml::from_str::<WorldTypesFile>(text) {
        Ok(f) => f.types,
        Err(e) => {
            errors.push(file, e.to_string());
            return BTreeMap::new();
        }
    };
    for required in [HUB_TYPE, WATER_TYPE] {
        if !types.contains_key(required) {
            errors.push(file, format!("[types.{required}] is required"));
        }
    }
    if types.get(WATER_TYPE).is_some_and(|t| t.weights != zero()) {
        errors.push(
            file,
            "[types.water] weights must all be 0: the generator places water worlds itself",
        );
    }
    check_role_totals(file, &types, errors);
    types
}

fn zero() -> RoleWeights {
    RoleWeights {
        home: 0,
        starter: 0,
        independent: 0,
        unclaimed: 0,
    }
}

/// Every role needs at least one type it can roll.
fn check_role_totals(file: &str, types: &BTreeMap<String, WorldTypeDef>, errors: &mut Errors) {
    let total = |pick: fn(&RoleWeights) -> u32| types.values().map(|t| pick(&t.weights)).sum();
    let roles: [(&str, u32); 4] = [
        ("home", total(|w| w.home)),
        ("starter", total(|w| w.starter)),
        ("independent", total(|w| w.independent)),
        ("unclaimed", total(|w| w.unclaimed)),
    ];
    for (role, sum) in roles {
        if sum == 0 {
            errors.push(file, format!("no world type has a {role} weight above 0"));
        }
    }
}

#[derive(Deserialize)]
struct NameRow {
    slot: String,
    text: String,
}

/// Parses `names.csv` (columns `slot,text`). Errors name the line.
pub fn parse_names(file: &str, text: &str, errors: &mut Errors) -> NameTables {
    let mut tables = NameTables::default();
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers = match reader.headers() {
        Ok(h) => h.clone(),
        Err(e) => {
            errors.push(file, csv_message(&e));
            return tables;
        }
    };
    for result in reader.records() {
        let row = result.and_then(|r| {
            let line = r.position().map_or(0, csv::Position::line);
            r.deserialize::<NameRow>(Some(&headers))
                .map(|row| (line, row))
        });
        match row {
            Ok((line, row)) => add_name(&mut tables, row, line, file, errors),
            Err(e) => errors.push(file, csv_message(&e)),
        }
    }
    for slot in NAME_SLOTS {
        if slot_mut(&mut tables, slot).is_some_and(|v| v.is_empty()) {
            errors.push(file, format!("no `{slot}` names"));
        }
    }
    tables
}

fn add_name(tables: &mut NameTables, row: NameRow, line: u64, file: &str, errors: &mut Errors) {
    if row.text.is_empty() {
        errors.push(file, format!("line {line}: `{}` row has no text", row.slot));
        return;
    }
    match slot_mut(tables, &row.slot) {
        Some(list) => list.push(row.text),
        None => errors.push(
            file,
            format!(
                "line {line}: unknown slot `{}` (use {})",
                row.slot,
                NAME_SLOTS.join(", ")
            ),
        ),
    }
}

fn slot_mut<'a>(tables: &'a mut NameTables, slot: &str) -> Option<&'a mut Vec<String>> {
    match slot {
        "start" => Some(&mut tables.start),
        "middle" => Some(&mut tables.middle),
        "end" => Some(&mut tables.end),
        "region" => Some(&mut tables.region),
        _ => None,
    }
}

/// A CSV error as `line N: ...`.
fn csv_message(e: &csv::Error) -> String {
    match e.position() {
        Some(p) => format!("line {}: {}", p.line(), csv_kind(e)),
        None => csv_kind(e),
    }
}

fn csv_kind(e: &csv::Error) -> String {
    match e.kind() {
        csv::ErrorKind::UnequalLengths {
            expected_len, len, ..
        } => format!("expected {expected_len} columns, found {len}"),
        _ => e.to_string(),
    }
}

#[cfg(test)]
mod tests;
