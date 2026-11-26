//! Ship system definitions (`data/ship/systems.toml`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

/// What a system does in the ship sim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Reactor,
    Battery,
    Radiator,
    Electrolyser,
    Scrubber,
    Vents,
    Consumer,
}

/// Crew roles (DESIGN.md §11, crew 4c).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Helm,
    Gunnery,
    Engineering,
    DamageControl,
    Medical,
    Security,
}

/// One kind of ship system. Fields a category does not use stay zero.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SystemDef {
    pub category: Category,
    #[serde(default)]
    pub draw_w: f64,
    #[serde(default = "default_priority")]
    pub priority: u8,
    #[serde(default)]
    pub heat_w: f64,
    #[serde(default)]
    pub output_w: f64,
    #[serde(default)]
    pub capacity_j: f64,
    #[serde(default)]
    pub max_discharge_w: f64,
    #[serde(default)]
    pub max_charge_w: f64,
    #[serde(default)]
    pub cooling_w: f64,
    #[serde(default)]
    pub o2_mol_s: f64,
    #[serde(default)]
    pub co2_mol_s: f64,
    #[serde(default)]
    pub duct_rate_per_s: f64,
    #[serde(default)]
    pub post: Option<Role>,
    #[serde(default = "default_max_temp")]
    pub max_temp_k: f64,
}

fn default_priority() -> u8 {
    9
}

fn default_max_temp() -> f64 {
    380.0
}

/// Parses and checks `systems.toml`.
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> BTreeMap<String, SystemDef> {
    let table: BTreeMap<String, SystemDef> = match toml::from_str(text) {
        Ok(table) => table,
        Err(e) => {
            errors.push(file, e.to_string());
            return BTreeMap::new();
        }
    };
    for (id, def) in &table {
        check(file, id, def, errors);
    }
    table
}

fn check(file: &str, id: &str, def: &SystemDef, errors: &mut Errors) {
    let numbers = [
        def.draw_w,
        def.heat_w,
        def.output_w,
        def.capacity_j,
        def.max_discharge_w,
        def.max_charge_w,
        def.cooling_w,
        def.o2_mol_s,
        def.co2_mol_s,
        def.duct_rate_per_s,
        def.max_temp_k,
    ];
    if numbers.iter().any(|n| !n.is_finite() || *n < 0.0) {
        errors.push(
            file,
            format!("[{id}]: numbers must be finite and not negative"),
        );
    }
    let missing = match def.category {
        Category::Reactor => (def.output_w <= 0.0).then_some("output_w"),
        Category::Battery => (def.capacity_j <= 0.0).then_some("capacity_j"),
        Category::Radiator => (def.cooling_w <= 0.0).then_some("cooling_w"),
        Category::Electrolyser => (def.o2_mol_s <= 0.0).then_some("o2_mol_s"),
        Category::Scrubber => (def.co2_mol_s <= 0.0).then_some("co2_mol_s"),
        Category::Vents => (def.duct_rate_per_s <= 0.0).then_some("duct_rate_per_s"),
        Category::Consumer => None,
    };
    if let Some(field) = missing {
        errors.push(
            file,
            format!("[{id}]: {:?} needs {field} > 0", def.category),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(text: &str) -> BTreeMap<String, SystemDef> {
        let mut errors = Errors::default();
        let out = parse("systems.toml", text, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        out
    }

    fn parse_err(text: &str) -> String {
        let mut errors = Errors::default();
        parse("systems.toml", text, &mut errors);
        match errors.finish(()) {
            Err(list) => list[0].message.clone(),
            Ok(()) => panic!("expected an error"),
        }
    }

    #[test]
    fn systems_parse_reactor_with_defaults() {
        let table = parse_ok("[r]\ncategory = \"reactor\"\noutput_w = 10.0\n");
        assert_eq!(table["r"].priority, 9);
        assert_eq!(table["r"].post, None);
    }

    #[test]
    fn systems_reactor_without_output_is_error() {
        assert!(parse_err("[r]\ncategory = \"reactor\"\n").contains("output_w"));
    }

    #[test]
    fn systems_unknown_field_is_error() {
        assert!(parse_err("[c]\ncategory = \"consumer\"\nwatts = 3.0\n").contains("watts"));
    }

    #[test]
    fn systems_negative_number_is_error() {
        assert!(parse_err("[c]\ncategory = \"consumer\"\ndraw_w = -1.0\n").contains("negative"));
    }

    #[test]
    fn systems_unknown_role_is_error() {
        let text = "[c]\ncategory = \"consumer\"\npost = \"chef\"\n";
        assert!(parse_err(text).contains("chef"));
    }
}
