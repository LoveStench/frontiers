use super::*;

const SKIFF: &str = include_str!("../../../../data/ships/skiff.tmj");
const SYSTEMS: &str = include_str!("../../../../data/ship/systems.toml");
const TUNING: &str = include_str!("../../../../data/ship/sim.toml");
const SCENARIO: &str = include_str!("../../../../data/scenarios/skiff_debug.toml");
const BOARDING: &str = include_str!("../../../../data/ship/boarding.toml");
const GENERATION: &str = include_str!("../../../../data/galaxy/generation.toml");
const WORLD_TYPES: &str = include_str!("../../../../data/galaxy/world_types.toml");
const NAMES: &str = include_str!("../../../../data/galaxy/names.csv");
const GOODS: &str = include_str!("../../../../data/economy/goods.toml");
const INDUSTRIES: &str = include_str!("../../../../data/economy/industries.toml");
const ECONOMY: &str = include_str!("../../../../data/economy/economy.toml");
const FACTIONS: &str = include_str!("../../../../data/factions/factions.toml");
const HISTORY: &str = include_str!("../../../../data/history/history.toml");

fn real_files() -> Vec<(&'static str, String)> {
    vec![
        ("ships/skiff.tmj", SKIFF.to_owned()),
        ("ship/systems.toml", SYSTEMS.to_owned()),
        ("ship/sim.toml", TUNING.to_owned()),
        ("scenarios/skiff_debug.toml", SCENARIO.to_owned()),
        ("ship/boarding.toml", BOARDING.to_owned()),
        ("galaxy/generation.toml", GENERATION.to_owned()),
        ("galaxy/world_types.toml", WORLD_TYPES.to_owned()),
        ("galaxy/names.csv", NAMES.to_owned()),
        ("economy/goods.toml", GOODS.to_owned()),
        ("economy/industries.toml", INDUSTRIES.to_owned()),
        ("economy/economy.toml", ECONOMY.to_owned()),
        ("factions/factions.toml", FACTIONS.to_owned()),
        ("history/history.toml", HISTORY.to_owned()),
    ]
}

fn load(files: &[(&str, String)]) -> Result<Content, Vec<ContentError>> {
    Content::from_files(files.iter().map(|(p, t)| (*p, t.as_str())))
}

fn messages(result: Result<Content, Vec<ContentError>>) -> Vec<String> {
    match result {
        Ok(_) => Vec::new(),
        Err(list) => list.into_iter().map(|e| e.to_string()).collect(),
    }
}

#[test]
fn content_embedded_loads_without_errors() {
    let result = Content::embedded();
    assert!(result.is_ok(), "{:?}", messages(result));
}

#[test]
fn content_real_files_load() {
    let content = load(&real_files()).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(content.ships.contains_key("skiff"));
    assert!(content.scenarios.contains_key("skiff_debug"));
}

#[test]
fn content_real_files_include_galaxy() {
    let content = load(&real_files()).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(content.galaxy.world_types.contains_key("water"));
}

#[test]
fn content_missing_names_is_error() {
    let files: Vec<_> = real_files()
        .into_iter()
        .filter(|(p, _)| *p != "galaxy/names.csv")
        .collect();
    assert_eq!(
        messages(load(&files)),
        vec!["data/galaxy/names.csv: missing (galaxy generation needs it)".to_owned()]
    );
}

#[test]
fn content_missing_tuning_is_error() {
    let files: Vec<_> = real_files()
        .into_iter()
        .filter(|(p, _)| *p != "ship/sim.toml")
        .collect();
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("ship/sim.toml"))
    );
}

#[test]
fn content_unknown_system_kind_is_error() {
    let mut files = real_files();
    files[0].1 = SKIFF.replacen("reactor_mk1", "reactor_mk9", 1);
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("reactor_mk9"))
    );
}

#[test]
fn content_scenario_unknown_post_is_error() {
    let mut files = real_files();
    files[3].1 = SCENARIO.replace("post = \"reactor\"", "post = \"toaster\"");
    assert!(messages(load(&files)).iter().any(|m| m.contains("toaster")));
}

#[test]
fn content_unknown_file_is_error() {
    let mut files = real_files();
    files.push(("goods.toml", String::new()));
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("not a known content file"))
    );
}

#[test]
fn content_errors_name_the_file() {
    let mut files = real_files();
    files[1].1 = "[broken".to_owned();
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.starts_with("data/ship/systems.toml"))
    );
}

#[test]
fn stem_in_rejects_nested_paths() {
    assert_eq!(stem_in("ships/a/b.tmj", "ships/", ".tmj"), None);
    assert_eq!(stem_in("ships/skiff.tmj", "ships/", ".tmj"), Some("skiff"));
}

#[test]
fn content_missing_boarding_tuning_is_error() {
    let files: Vec<_> = real_files()
        .into_iter()
        .filter(|(p, _)| *p != "ship/boarding.toml")
        .collect();
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("ship/boarding.toml"))
    );
}

#[test]
fn content_boarding_unknown_room_is_error() {
    let mut files = real_files();
    files.push((
        "scenarios/b.toml",
        "ship = \"skiff\"\n[boarding]\nentry = \"hangar\"\n".to_owned(),
    ));
    assert!(messages(load(&files)).iter().any(|m| m.contains("hangar")));
}

fn replaced(path: &str, from: &str, to: &str) -> Vec<(&'static str, String)> {
    real_files()
        .into_iter()
        .map(|(p, t)| {
            if p == path {
                (p, t.replace(from, to))
            } else {
                (p, t)
            }
        })
        .collect()
}

#[test]
fn content_real_files_include_economy() {
    let content = load(&real_files()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(content.economy.goods.len(), 19);
}

#[test]
fn content_industry_unknown_good_is_error() {
    let files = replaced(
        "economy/industries.toml",
        "specimens = 60",
        "spesimens = 60",
    );
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("[types.wasteland] makes names unknown good `spesimens`"))
    );
}

#[test]
fn content_world_type_without_industry_is_error() {
    let files = replaced("economy/industries.toml", "[types.hub]", "[types.port]");
    let found = messages(load(&files));
    assert!(
        found.iter().any(|m| m.contains("[types.hub] is missing")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|m| m.contains("[types.port] is not a world type")),
        "{found:?}"
    );
}

#[test]
fn content_missing_economy_file_is_error() {
    let files: Vec<_> = real_files()
        .into_iter()
        .filter(|(p, _)| *p != "economy/goods.toml")
        .collect();
    assert_eq!(
        messages(load(&files)),
        vec!["data/economy/goods.toml: missing (the economy needs it)".to_owned()]
    );
}

#[test]
fn content_missing_factions_file_is_error() {
    let files: Vec<_> = real_files()
        .into_iter()
        .filter(|(p, _)| *p != "factions/factions.toml")
        .collect();
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("factions are required"))
    );
}

#[test]
fn content_missing_history_file_is_error() {
    let files: Vec<_> = real_files()
        .into_iter()
        .filter(|(p, _)| *p != "history/history.toml")
        .collect();
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("history tuning is required"))
    );
}

#[test]
fn content_unknown_headline_good_is_error() {
    let files: Vec<(&str, String)> = real_files()
        .into_iter()
        .map(|(p, t)| {
            let t = if p == "history/history.toml" {
                t.replace("\"water\"", "\"unobtainium\"")
            } else {
                t
            };
            (p, t)
        })
        .collect();
    assert!(
        messages(load(&files))
            .iter()
            .any(|m| m.contains("unknown good `unobtainium`"))
    );
}
