//! Ship scenarios (`data/scenarios/*.toml`): a ship plus its starting crew.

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
    fn scenario_missing_ship_is_error() {
        let mut errors = Errors::default();
        assert!(parse("scenarios/x.toml", "", &mut errors).is_none());
    }
}
