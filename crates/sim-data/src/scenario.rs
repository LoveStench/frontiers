//! Ship scenarios (`data/scenarios/*.toml`): a ship, its starting crew,
//! optional system swaps, and optionally an opponent to fight.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::error::Errors;
use crate::systems::Role;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioDef {
    /// Ship layout id (file stem under `data/ships/`).
    pub ship: String,
    #[serde(default)]
    pub crew: Vec<CrewDef>,
    /// Swaps a placed system's kind: system id -> kind in `systems.toml`.
    #[serde(default)]
    pub systems: BTreeMap<String, String>,
    /// A ship to fight: opening this scenario starts a duel.
    #[serde(default)]
    pub opponent: Option<OpponentDef>,
    /// Who gives this ship its combat orders (default: orders from the UI).
    #[serde(default)]
    pub controller: Controller,
    /// Opening this scenario starts a boarding of this ship.
    #[serde(default)]
    pub boarding: Option<BoardingDef>,
}

/// A boarding: where the officer comes in and who defends the ship.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardingDef {
    /// Room the officer starts in.
    pub entry: String,
    #[serde(default)]
    pub enemies: Vec<BoardingEnemyDef>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardingEnemyDef {
    /// A kind in `[enemies]` of `boarding.toml`.
    pub kind: String,
    /// Room the enemy starts in.
    pub room: String,
}

/// The other side of a duel.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpponentDef {
    /// Another scenario file describing the opponent's ship and crew.
    pub scenario: String,
    pub controller: Controller,
    /// Starting range; defaults to `[combat] start_range_m`.
    #[serde(default)]
    pub start_range_m: Option<f64>,
}

/// The input source for a ship's combat orders. The player is one of these;
/// the sim treats every source the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Controller {
    /// Orders arrive as commands (the player, or the debug view).
    #[default]
    Orders,
    /// Closes in and fires at will.
    BotAggressive,
    /// Holds a longer range and favours shields.
    BotBalanced,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewDef {
    pub name: String,
    pub role: Role,
    /// Starting room id.
    pub room: String,
    /// System id this crew member mans at the start, if any.
    #[serde(default)]
    pub post: Option<String>,
}

/// Parses one scenario file. Cross-references are checked by `Content`.
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> Option<ScenarioDef> {
    match toml::from_str(text) {
        Ok(def) => Some(def),
        Err(e) => {
            errors.push(file, e.to_string());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_parses_crew() {
        let text = "ship = \"skiff\"\n[[crew]]\nname = \"A\"\nrole = \"helm\"\nroom = \"bridge\"\n";
        let mut errors = Errors::default();
        let def = parse("scenarios/x.toml", text, &mut errors);
        assert_eq!(def.map(|d| d.crew.len()), Some(1));
    }

    #[test]
    fn scenario_parses_opponent_and_swaps() {
        let text = "ship = \"skiff\"\n[systems]\nfore_gun = \"laser_s\"\n[opponent]\nscenario = \"r\"\ncontroller = \"bot_aggressive\"\n";
        let mut errors = Errors::default();
        let def =
            parse("scenarios/x.toml", text, &mut errors).unwrap_or_else(|| panic!("{errors:?}"));
        assert_eq!(
            def.systems.get("fore_gun").map(String::as_str),
            Some("laser_s")
        );
        assert_eq!(
            def.opponent.map(|o| o.controller),
            Some(Controller::BotAggressive)
        );
        assert_eq!(def.controller, Controller::Orders);
    }

    #[test]
    fn scenario_unknown_controller_is_error() {
        let text = "ship = \"skiff\"\ncontroller = \"psychic\"\n";
        let mut errors = Errors::default();
        assert!(parse("scenarios/x.toml", text, &mut errors).is_none());
    }

    #[test]
    fn scenario_missing_ship_is_error() {
        let mut errors = Errors::default();
        assert!(parse("scenarios/x.toml", "", &mut errors).is_none());
    }
}
