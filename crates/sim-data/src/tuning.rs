//! Ship-sim tuning (`data/ship/sim.toml`). Every field is required, so a
//! missing or misspelt number is caught by the lint rather than defaulted.

use serde::{Deserialize, Serialize};

use crate::error::Errors;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShipTuning {
    pub atmosphere: AtmosphereTuning,
    pub fire: FireTuning,
    pub crew: CrewTuning,
    pub systems: SystemsTuning,
    pub combat: CombatTuning,
}

/// Ship-to-ship combat (DESIGN.md §11): range and facing, volleys, shields,
/// the hit model, and the abstract stepper.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CombatTuning {
    pub start_range_m: f64,
    pub min_range_m: f64,
    pub max_range_m: f64,
    /// Hit chance at zero range.
    pub hit_chance_close: f64,
    /// Share of a hit that shields absorb, by weapon family.
    pub shield_absorb_kinetic: f64,
    pub shield_absorb_energy: f64,
    /// Room structure points per m² of floor.
    pub room_hp_per_m2: f64,
    /// Each room behind the first takes this share of the previous room's damage.
    pub penetration_falloff: f64,
    pub breach_m2_per_damage: f64,
    /// Chance per point of damage that a hit starts a fire.
    pub fire_chance_per_damage: f64,
    pub crew_injury_per_damage: f64,
    /// A weapon fires when the enemy is within this many degrees of its arc's centre.
    pub arc_half_deg: f64,
    /// A ship is beaten when its hull falls to this share of full.
    pub defeat_hull_fraction: f64,
    pub max_duration_s: f64,
    /// Step length of the abstract stepper, s.
    pub abstract_step_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AtmosphereTuning {
    pub deck_height_m: f64,
    pub tile_size_m: f64,
    pub initial_temperature_k: f64,
    pub initial_pressure_kpa: f64,
    pub initial_o2_fraction: f64,
    pub initial_co2_fraction: f64,
    pub door_flow_rate_per_s: f64,
    pub door_mix_rate_per_s: f64,
    pub zone_link_rate_per_s: f64,
    pub breach_rate: f64,
    pub damper_close_kpa: f64,
    pub wall_heat_rate_per_s: f64,
    pub structure_heat_capacity_j_per_k_m3: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FireTuning {
    pub min_o2_kpa: f64,
    pub growth_per_s: f64,
    pub decay_per_s: f64,
    pub burn_o2_mol_per_s: f64,
    pub heat_per_mol_o2_j: f64,
    pub spread_per_s: f64,
    pub autoignite_k: f64,
    pub ignite_intensity: f64,
    pub out_below: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrewTuning {
    pub walk_speed_m_s: f64,
    pub o2_use_mol_per_s: f64,
    pub co2_out_mol_per_s: f64,
    pub safe_o2_kpa: f64,
    pub harm_low_o2_per_s: f64,
    pub max_co2_kpa: f64,
    pub harm_co2_per_s: f64,
    pub vacuum_kpa: f64,
    pub harm_vacuum_per_s: f64,
    pub max_temp_k: f64,
    pub harm_heat_per_s: f64,
    pub harm_fire_per_s: f64,
    pub fight_fire_per_s: f64,
    pub patch_m2_per_s: f64,
    pub repair_hp_per_s: f64,
    pub unmanned_efficiency: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SystemsTuning {
    pub overheat_reset_margin_k: f64,
    pub overheat_fire_chance_per_s: f64,
}

/// Parses and checks `sim.toml`.
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> Option<ShipTuning> {
    let tuning: ShipTuning = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    check(file, &tuning, errors);
    Some(tuning)
}

fn check(file: &str, t: &ShipTuning, errors: &mut Errors) {
    let a = &t.atmosphere;
    let positive = [
        ("atmosphere.deck_height_m", a.deck_height_m),
        ("atmosphere.tile_size_m", a.tile_size_m),
        ("atmosphere.initial_temperature_k", a.initial_temperature_k),
        ("crew.walk_speed_m_s", t.crew.walk_speed_m_s),
    ];
    for (name, value) in positive {
        if !(value.is_finite() && value > 0.0) {
            errors.push(file, format!("{name} must be > 0"));
        }
    }
    let fractions = a.initial_o2_fraction + a.initial_co2_fraction;
    if !(0.0..=1.0).contains(&fractions) {
        errors.push(
            file,
            "atmosphere: O2 and CO2 fractions must sum to at most 1",
        );
    }
    if !(0.0..=1.0).contains(&t.crew.unmanned_efficiency) {
        errors.push(file, "crew.unmanned_efficiency must be between 0 and 1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../../../data/ship/sim.toml");

    #[test]
    fn tuning_real_file_parses() {
        let mut errors = Errors::default();
        assert!(parse("ship/sim.toml", REAL, &mut errors).is_some());
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn tuning_missing_section_is_error() {
        let mut errors = Errors::default();
        assert!(parse("ship/sim.toml", "[fire]\n", &mut errors).is_none());
        assert!(!errors.is_empty());
    }

    #[test]
    fn tuning_bad_fractions_are_error() {
        let text = REAL.replace("initial_o2_fraction = 0.21", "initial_o2_fraction = 1.5");
        let mut errors = Errors::default();
        parse("ship/sim.toml", &text, &mut errors);
        assert!(!errors.is_empty());
    }
}
