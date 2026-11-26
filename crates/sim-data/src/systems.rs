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
    /// Fires volleys at an enemy ship (needs a gunner).
    Weapon,
    /// Absorbs incoming damage and regenerates.
    Shield,
    /// Thrusters: change range and facing in combat.
    Engine,
}

/// Weapon families (DESIGN.md §11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    /// Uses ammunition; shields absorb part of each hit.
    Kinetic,
    /// Uses power and makes heat; shields absorb all of it.
    Energy,
}

/// A weapon's numbers (`[<kind>.weapon]` in `systems.toml`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDef {
    pub family: Family,
    /// Seconds of full power to charge one volley.
    pub charge_s: f64,
    pub damage: f64,
    /// Rooms behind the first that a hit reaches.
    #[serde(default)]
    pub penetration: u32,
    /// Volleys carried; 0 means no ammunition is used.
    #[serde(default)]
    pub ammo: u32,
    pub range_m: f64,
    /// Hit chance at maximum range (falls linearly from the close-range chance).
    pub accuracy_at_max: f64,
    /// Heat dumped into the weapon's room per volley, J.
    #[serde(default)]
    pub volley_heat_j: f64,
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
    /// Damage a system takes before it breaks.
    #[serde(default = "default_health")]
    pub health: f64,
    #[serde(default)]
    pub shield_hp: f64,
    #[serde(default)]
    pub shield_regen_per_s: f64,
    /// Range change at full power, m/s.
    #[serde(default)]
    pub thrust_m_s: f64,
    #[serde(default)]
    pub turn_deg_s: f64,
    #[serde(default)]
    pub weapon: Option<WeaponDef>,
}

fn default_health() -> f64 {
    30.0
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
    if !numbers_valid(def) {
        errors.push(
            file,
            format!("[{id}]: numbers must be finite and not negative"),
        );
    }
    check_required(file, id, def, errors);
    if let Some(w) = &def.weapon {
        check_weapon(file, id, w, errors);
    }
}

/// Every number is finite and not negative.
fn numbers_valid(def: &SystemDef) -> bool {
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
        def.health,
        def.shield_hp,
        def.shield_regen_per_s,
        def.thrust_m_s,
        def.turn_deg_s,
    ];
    numbers.iter().all(|n| n.is_finite() && *n >= 0.0)
}

/// Each category needs its own key number above zero.
fn check_required(file: &str, id: &str, def: &SystemDef, errors: &mut Errors) {
    let missing = match def.category {
        Category::Reactor => (def.output_w <= 0.0).then_some("output_w"),
        Category::Battery => (def.capacity_j <= 0.0).then_some("capacity_j"),
        Category::Radiator => (def.cooling_w <= 0.0).then_some("cooling_w"),
        Category::Electrolyser => (def.o2_mol_s <= 0.0).then_some("o2_mol_s"),
        Category::Scrubber => (def.co2_mol_s <= 0.0).then_some("co2_mol_s"),
        Category::Vents => (def.duct_rate_per_s <= 0.0).then_some("duct_rate_per_s"),
        Category::Shield => (def.shield_hp <= 0.0).then_some("shield_hp"),
        Category::Engine => (def.thrust_m_s <= 0.0).then_some("thrust_m_s"),
        Category::Weapon => def.weapon.is_none().then_some("a [weapon] table"),
        Category::Consumer => None,
    };
    if let Some(field) = missing {
        errors.push(
            file,
            format!("[{id}]: {:?} needs {field} > 0", def.category),
        );
    }
}

fn check_weapon(file: &str, id: &str, w: &WeaponDef, errors: &mut Errors) {
    let positive = [w.charge_s, w.damage, w.range_m];
    if positive.iter().any(|n| !(n.is_finite() && *n > 0.0)) {
        errors.push(
            file,
            format!("[{id}.weapon]: charge_s, damage and range_m must be > 0"),
        );
    }
    let heat_ok = w.volley_heat_j.is_finite() && w.volley_heat_j >= 0.0;
    if !(0.0..=1.0).contains(&w.accuracy_at_max) || !heat_ok {
        errors.push(
            file,
            format!("[{id}.weapon]: accuracy_at_max must be 0..1 and volley_heat_j not negative"),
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

    const GUN: &str = "[g]\ncategory = \"weapon\"\n[g.weapon]\nfamily = \"kinetic\"\ncharge_s = 5.0\ndamage = 10.0\nrange_m = 3000.0\naccuracy_at_max = 0.5\n";

    #[test]
    fn systems_weapon_without_table_is_error() {
        assert!(parse_err("[g]\ncategory = \"weapon\"\n").contains("weapon"));
    }

    #[test]
    fn systems_weapon_parses() {
        let table = parse_ok(GUN);
        assert_eq!(
            table["g"].weapon.as_ref().map(|w| w.family),
            Some(Family::Kinetic)
        );
    }

    #[test]
    fn systems_weapon_bad_accuracy_is_error() {
        let text = GUN.replace("accuracy_at_max = 0.5", "accuracy_at_max = 1.5");
        assert!(parse_err(&text).contains("accuracy_at_max"));
    }

    #[test]
    fn systems_shield_without_hp_is_error() {
        assert!(parse_err("[s]\ncategory = \"shield\"\n").contains("shield_hp"));
    }

    #[test]
    fn systems_unknown_role_is_error() {
        let text = "[c]\ncategory = \"consumer\"\npost = \"chef\"\n";
        assert!(parse_err(text).contains("chef"));
    }
}
