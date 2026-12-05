//! Fleet ship classes and fleet tuning (`fleets/fleets.toml`, DESIGN.md
//! §7b fleets, war and supply). Cross-references (crew scenarios, goods)
//! are checked by `Content`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Errors;

pub const FLEETS_FILE: &str = "fleets/fleets.toml";

/// One warship class a fleet can field.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClassDef {
    pub name: String,
    /// The scenario giving its layout and crew.
    pub scenario: String,
    /// Goods bought at the shipyard to build one, by good id.
    pub build: BTreeMap<String, u32>,
    pub build_days: u32,
    /// Lane travel time, % of a trade ship's.
    pub speed_pct: u32,
    /// Goods one ship uses a day, by good id.
    pub supply: BTreeMap<String, u32>,
    /// Points it adds to its fleet's visible strength.
    pub strength: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FleetTuning {
    pub fleets_max: u32,
    pub ships_max: u32,
    pub supply_days: u32,
    pub starve_days: u32,
    pub supply_reach_hours: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FleetsContent {
    /// Classes by id, in id order.
    pub classes: BTreeMap<String, ClassDef>,
    #[serde(rename = "fleets")]
    pub tuning: FleetTuning,
    pub pirates: PirateTuning,
}

/// Innate pirate cells: havens, raiding, fencing and upkeep.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PirateTuning {
    pub cells: u32,
    pub start_ships: u32,
    /// The class pirate ships are (a key in `classes`).
    pub class: String,
    pub raid_reach_hours: u32,
    pub stay_days: u32,
    pub toll_pct: u32,
    pub grudge_refusals: u32,
    pub grudge_fade_days: u32,
    pub ships_max: u32,
    pub raid_take_pct: u32,
    pub fence_pct: u32,
    pub upkeep_per_ship: u64,
    pub respawn_days: u32,
    pub avoid_days: u32,
    /// Chance (%) a fleet catches a clan it outmatches.
    pub caught_pct: u32,
    pub names: Vec<String>,
    pub tempers: Vec<TemperDef>,
    pub packs: PackTuning,
    pub escape: EscapeTuning,
}

/// Packs on lanes (DESIGN.md §7b physical pirates, Draft 70).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PackTuning {
    /// Most ships in one pack.
    pub pack_ships: u32,
    /// Hours a pack is busy after stopping a ship.
    pub busy_hours: u32,
    /// Chance (%) per pack ship of stopping a full ship, up to `catch_max_pct`.
    pub catch_per_ship_pct: u32,
    pub catch_max_pct: u32,
    /// Share (%) of that chance left for a nearly empty hold.
    pub light_hold_pct: u32,
    /// Share (%) of that chance left with a faction fleet in the system.
    pub patrol_pct: u32,
    /// Days a paid toll keeps a ship safe from that clan.
    pub pass_days: u32,
    /// Chance (%) a clan tries somewhere new rather than its best ground.
    pub explore_pct: u32,
    /// Stays a clan remembers.
    pub ledger_max: u32,
}

/// Escaping an attack (DESIGN.md §7b physical pirates, Draft 70).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EscapeTuning {
    /// Odds (%) of a lone pirate with an empty hold, less `per_ship_pct`
    /// for each further pirate and `full_hold_pct` for a full hold, plus
    /// `dump_bonus_pct` for a hold dumped whole; held to `min_pct`-`max_pct`.
    pub base_pct: u32,
    pub per_ship_pct: u32,
    pub full_hold_pct: u32,
    pub dump_bonus_pct: u32,
    pub min_pct: u32,
    pub max_pct: u32,
    /// Share (%) of each lot dumped when dumping and running.
    pub dump_share_pct: u32,
    /// Share (%) of each lot a failed escape loses.
    pub fail_take_pct: u32,
    /// Chance (%) a failed escape destroys the ship.
    pub destroy_pct: u32,
    /// What a crew counts its ship and lives as worth, in credits.
    pub ship_worth: u64,
    /// Days until a lost crew is replaced at a hub.
    pub replace_days: u32,
}

/// A clan temperament.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TemperDef {
    pub id: String,
    /// How often (%) it demands a toll before attacking.
    pub demand_pct: u32,
    /// Whether it slips away from other clans.
    pub avoids_fights: bool,
}

/// Parses and checks `fleets.toml` (numbers only; names are checked later).
pub fn parse(file: &str, text: &str, errors: &mut Errors) -> Option<FleetsContent> {
    let f: FleetsContent = match toml::from_str(text) {
        Ok(f) => f,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    if f.classes.is_empty() {
        errors.push(file, "needs at least one class");
    }
    for (id, c) in &f.classes {
        if c.build_days == 0 || c.speed_pct == 0 || c.strength == 0 {
            errors.push(
                file,
                format!("[classes.{id}] build_days, speed_pct and strength must be above 0"),
            );
        }
        if c.build.is_empty() {
            errors.push(
                file,
                format!("[classes.{id}] build needs at least one good"),
            );
        }
    }
    let t = &f.tuning;
    let positive = [
        t.fleets_max,
        t.ships_max,
        t.supply_days,
        t.starve_days,
        t.supply_reach_hours,
    ];
    if positive.contains(&0) {
        errors.push(file, "[fleets] values must all be above 0");
    }
    check_pirates(file, &f, errors);
    Some(f)
}

/// The pirate class exists and percentages run 0-100.
fn check_pirates(file: &str, f: &FleetsContent, errors: &mut Errors) {
    let p = &f.pirates;
    if !f.classes.contains_key(&p.class) {
        errors.push(
            file,
            format!("[pirates] class `{}` is not a class", p.class),
        );
    }
    if pirate_pcts(p).any(|v| v > 100) {
        errors.push(file, "[pirates] percentages run 0-100");
    }
    let (k, e) = (&p.packs, &p.escape);
    if p.tempers.is_empty() || p.names.is_empty() {
        errors.push(file, "[pirates] needs at least one temper and one name");
    }
    if p.ships_max == 0 || p.grudge_fade_days == 0 {
        errors.push(
            file,
            "[pirates] ships_max and grudge_fade_days must be above 0",
        );
    }
    if k.pack_ships == 0 || k.busy_hours == 0 || k.ledger_max == 0 {
        errors.push(
            file,
            "[pirates.packs] pack_ships, busy_hours and ledger_max must be above 0",
        );
    }
    if e.min_pct > e.max_pct {
        errors.push(file, "[pirates.escape] min_pct must not exceed max_pct");
    }
}

/// Every pirate percentage, tempers' included.
fn pirate_pcts(p: &PirateTuning) -> impl Iterator<Item = u32> + '_ {
    let (k, e) = (&p.packs, &p.escape);
    [
        p.raid_take_pct,
        p.fence_pct,
        p.toll_pct,
        p.caught_pct,
        k.catch_per_ship_pct,
        k.catch_max_pct,
        k.light_hold_pct,
        k.patrol_pct,
        k.explore_pct,
        e.base_pct,
        e.per_ship_pct,
        e.full_hold_pct,
        e.dump_bonus_pct,
        e.min_pct,
        e.max_pct,
        e.dump_share_pct,
        e.fail_take_pct,
        e.destroy_pct,
    ]
    .into_iter()
    .chain(p.tempers.iter().map(|t| t.demand_pct))
}

/// Every class's scenario and goods exist.
pub fn check(f: &FleetsContent, scenarios: &[&String], goods: &[&String], errors: &mut Errors) {
    for (id, c) in &f.classes {
        if !scenarios.iter().any(|s| **s == c.scenario) {
            errors.push(
                FLEETS_FILE,
                format!("[classes.{id}] unknown scenario `{}`", c.scenario),
            );
        }
        for g in c.build.keys().chain(c.supply.keys()) {
            if !goods.contains(&g) {
                errors.push(FLEETS_FILE, format!("[classes.{id}] unknown good `{g}`"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLEETS: &str = include_str!("../../../data/fleets/fleets.toml");

    fn messages(text: &str) -> Vec<String> {
        let mut errors = Errors::default();
        parse(FLEETS_FILE, text, &mut errors);
        errors.into_vec().into_iter().map(|e| e.message).collect()
    }

    #[test]
    fn fleets_real_file_parses_with_three_classes() {
        let mut errors = Errors::default();
        let f = parse(FLEETS_FILE, FLEETS, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let ids: Vec<String> = f
            .map(|f| f.classes.into_keys().collect())
            .unwrap_or_default();
        assert_eq!(ids, ["corvette", "cruiser", "frigate"]);
    }

    #[test]
    fn fleets_zero_strength_is_error() {
        let text = FLEETS.replace("strength = 2", "strength = 0");
        assert!(
            messages(&text)
                .iter()
                .any(|m| m.contains("[classes.corvette]"))
        );
    }

    #[test]
    fn fleets_zero_tuning_is_error() {
        let text = FLEETS.replace("ships_max = 6", "ships_max = 0");
        assert!(messages(&text).iter().any(|m| m.contains("[fleets]")));
    }

    #[test]
    fn pirates_unknown_class_is_error() {
        let text = FLEETS.replace("class = \"corvette\"", "class = \"galleon\"");
        assert!(
            messages(&text)
                .iter()
                .any(|m| m.contains("class `galleon`"))
        );
    }

    #[test]
    fn pirates_percentage_over_100_is_error() {
        let text = FLEETS.replace("raid_take_pct = 50", "raid_take_pct = 150");
        assert!(messages(&text).iter().any(|m| m.contains("percentages")));
    }

    #[test]
    fn pirates_without_tempers_or_names_is_error() {
        let text = FLEETS.replace("\r\n", "\n");
        let names = text
            .lines()
            .find(|l| l.starts_with("names = "))
            .unwrap_or("");
        let text = text.replace(names, "names = []");
        assert!(messages(&text).iter().any(|m| m.contains("one temper")));
    }

    #[test]
    fn pirates_toll_over_100_is_error() {
        let text = FLEETS.replace("toll_pct = 10", "toll_pct = 110");
        assert!(messages(&text).iter().any(|m| m.contains("percentages")));
    }

    #[test]
    fn pirates_zero_grudge_fade_is_error() {
        let text = FLEETS.replace("grudge_fade_days = 180", "grudge_fade_days = 0");
        assert!(
            messages(&text)
                .iter()
                .any(|m| m.contains("grudge_fade_days"))
        );
    }

    #[test]
    fn pirates_zero_pack_ships_is_error() {
        let text = FLEETS.replace("pack_ships = 3", "pack_ships = 0");
        assert!(messages(&text).iter().any(|m| m.contains("pack_ships")));
    }

    #[test]
    fn pirates_escape_over_100_is_error() {
        let text = FLEETS.replace("destroy_pct = 10", "destroy_pct = 101");
        assert!(messages(&text).iter().any(|m| m.contains("percentages")));
    }

    #[test]
    fn pirates_escape_min_above_max_is_error() {
        let text = FLEETS.replace("min_pct = 5", "min_pct = 99");
        assert!(messages(&text).iter().any(|m| m.contains("min_pct")));
    }

    #[test]
    fn check_unknown_scenario_and_good_are_errors() {
        let mut errors = Errors::default();
        let f = parse(FLEETS_FILE, FLEETS, &mut errors).expect("fleets");
        let scenario = "corvette_crew".to_owned();
        let alloys = "alloys".to_owned();
        check(&f, &[&scenario], &[&alloys], &mut errors);
        let all: Vec<String> = errors.into_vec().into_iter().map(|e| e.message).collect();
        assert!(
            all.iter()
                .any(|m| m.contains("unknown scenario `frigate_crew`"))
        );
        assert!(
            all.iter()
                .any(|m| m.contains("unknown good `ship_components`"))
        );
    }
}
