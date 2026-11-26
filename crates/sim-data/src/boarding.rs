//! Boarding tuning (`data/ship/boarding.toml`, DESIGN.md §9b): the officer,
//! their weapons and kit, and each kind of enemy. Every field is required.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BoardingTuning {
    pub officer: OfficerTuning,
    pub rifle: GunTuning,
    pub sidearm: GunTuning,
    pub grenade: GrenadeTuning,
    /// Enemy kinds by name: `crew`, `elite`, `engineer`, `captain`.
    pub enemies: BTreeMap<String, EnemyTuning>,
    /// Chance that a shot passing over a conduit cuts it.
    pub conduit_hit_chance: f64,
    /// How close (tiles) the officer must be to use a door, airlock or breaker.
    pub use_reach_tiles: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OfficerTuning {
    pub speed_tiles_s: f64,
    pub radius_tiles: f64,
    pub health: f64,
    pub shield: f64,
    pub shield_regen_per_s: f64,
    /// Seconds without damage before the shield starts to recharge.
    pub shield_delay_s: f64,
    pub medkits: u32,
    pub medkit_heal: f64,
    pub grenades: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GunTuning {
    pub damage: f64,
    /// Seconds between shots while the trigger is held.
    pub interval_s: f64,
    pub magazine: u32,
    /// Spare magazines; 0 means unlimited.
    pub spare_magazines: u32,
    pub reload_s: f64,
    pub spread_deg: f64,
    pub range_tiles: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GrenadeTuning {
    pub throw_tiles: f64,
    pub speed_tiles_s: f64,
    pub fuse_s: f64,
    pub damage: f64,
    pub radius_tiles: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyTuning {
    pub health: f64,
    pub speed_tiles_s: f64,
    pub damage: f64,
    pub interval_s: f64,
    pub spread_deg: f64,
    pub range_tiles: f64,
    pub sight_tiles: f64,
    /// Distance it tries to keep from the officer; 0 for units that do not fight.
    pub preferred_tiles: f64,
}

/// Enemy kinds the boarding sim knows.
pub const ENEMY_KINDS: [&str; 4] = ["crew", "elite", "engineer", "captain"];

/// Parses and checks `boarding.toml`.
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> Option<BoardingTuning> {
    let tuning: BoardingTuning = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    for kind in ENEMY_KINDS {
        if !tuning.enemies.contains_key(kind) {
            errors.push(file, format!("[enemies.{kind}] is missing"));
        }
    }
    for kind in tuning.enemies.keys() {
        if !ENEMY_KINDS.contains(&kind.as_str()) {
            errors.push(
                file,
                format!(
                    "[enemies.{kind}]: unknown kind (use {})",
                    ENEMY_KINDS.join(", ")
                ),
            );
        }
    }
    let guns = [&tuning.rifle, &tuning.sidearm];
    if guns
        .iter()
        .any(|g| g.interval_s <= 0.0 || g.magazine == 0 || g.range_tiles <= 0.0)
    {
        errors.push(
            file,
            "guns need interval_s > 0, magazine > 0 and range_tiles > 0",
        );
    }
    Some(tuning)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../../../data/ship/boarding.toml");

    #[test]
    fn boarding_real_file_parses() {
        let mut errors = Errors::default();
        assert!(parse("ship/boarding.toml", REAL, &mut errors).is_some());
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn boarding_missing_enemy_kind_is_error() {
        let text = REAL.replace("[enemies.elite]", "[enemies.boss]");
        let mut errors = Errors::default();
        parse("ship/boarding.toml", &text, &mut errors);
        let messages = errors.into_vec();
        assert!(messages.iter().any(|e| e.message.contains("enemies.elite")));
        assert!(messages.iter().any(|e| e.message.contains("enemies.boss")));
    }

    #[test]
    fn boarding_zero_magazine_is_error() {
        let text = REAL.replacen("magazine = 30", "magazine = 0", 1);
        let mut errors = Errors::default();
        parse("ship/boarding.toml", &text, &mut errors);
        assert!(!errors.is_empty());
    }
}
