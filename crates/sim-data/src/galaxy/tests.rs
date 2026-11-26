use super::*;

const GENERATION: &str = include_str!("../../../../data/galaxy/generation.toml");
const WORLD_TYPES: &str = include_str!("../../../../data/galaxy/world_types.toml");
const NAMES: &str = include_str!("../../../../data/galaxy/names.csv");

fn messages(errors: Errors) -> Vec<String> {
    errors.into_vec().into_iter().map(|e| e.message).collect()
}

#[test]
fn generation_real_file_parses_cleanly() {
    let mut errors = Errors::default();
    assert!(parse_generation("galaxy/generation.toml", GENERATION, &mut errors).is_some());
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn generation_reversed_range_is_error() {
    let text = GENERATION.replace("per_system = [2, 5]", "per_system = [5, 2]");
    let mut errors = Errors::default();
    parse_generation("galaxy/generation.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("worlds.per_system") && m.contains("min is above max"))
    );
}

#[test]
fn generation_zero_speed_is_error() {
    let text = GENERATION.replace("units_per_hour = 1", "units_per_hour = 0");
    let mut errors = Errors::default();
    parse_generation("galaxy/generation.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("units_per_hour"))
    );
}

#[test]
fn generation_detour_of_one_is_error() {
    let text = GENERATION.replace("chokepoint_detour = 1.5", "chokepoint_detour = 1.0");
    let mut errors = Errors::default();
    parse_generation("galaxy/generation.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("chokepoint_detour"))
    );
}

#[test]
fn generation_unknown_field_is_error() {
    let text = format!("{GENERATION}\nwobble = 3\n");
    let mut errors = Errors::default();
    assert!(parse_generation("galaxy/generation.toml", &text, &mut errors).is_none());
    assert!(!errors.is_empty());
}

#[test]
fn world_types_real_file_has_all_six() {
    let mut errors = Errors::default();
    let types = parse_world_types("galaxy/world_types.toml", WORLD_TYPES, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(types.len(), 6);
}

#[test]
fn world_types_missing_hub_is_error() {
    let text = WORLD_TYPES.replace("[types.hub]", "[types.station]");
    let mut errors = Errors::default();
    parse_world_types("galaxy/world_types.toml", &text, &mut errors);
    assert!(messages(errors).iter().any(|m| m.contains("[types.hub]")));
}

#[test]
fn world_types_weighted_water_is_error() {
    let text = WORLD_TYPES.replace(
        "weights = { home = 0, starter = 0, independent = 0, unclaimed = 0 }",
        "weights = { home = 1, starter = 0, independent = 0, unclaimed = 0 }",
    );
    let mut errors = Errors::default();
    parse_world_types("galaxy/world_types.toml", &text, &mut errors);
    assert!(messages(errors).iter().any(|m| m.contains("water")));
}

#[test]
fn world_types_role_with_no_weight_is_error() {
    let text = "[types.hub]\nweights = { home = 1, starter = 1, independent = 1, unclaimed = 0 }\n\
                [types.water]\nweights = { home = 0, starter = 0, independent = 0, unclaimed = 0 }\n";
    let mut errors = Errors::default();
    parse_world_types("galaxy/world_types.toml", text, &mut errors);
    assert_eq!(
        messages(errors),
        vec!["no world type has a unclaimed weight above 0".to_owned()]
    );
}

#[test]
fn names_real_file_fills_every_slot() {
    let mut errors = Errors::default();
    let names = parse_names("galaxy/names.csv", NAMES, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(names.start.len() >= 20 && names.end.len() >= 20);
    assert!(!names.middle.is_empty() && !names.region.is_empty());
}

#[test]
fn names_extra_column_names_the_line() {
    let text = "slot,text\nstart,al\nstart,bras,oops\n";
    let mut errors = Errors::default();
    parse_names("galaxy/names.csv", text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m == "line 3: expected 2 columns, found 3"),
    );
}

#[test]
fn names_unknown_slot_names_the_line() {
    let text = "slot,text\nstart,al\nmiddel,a\n";
    let mut errors = Errors::default();
    parse_names("galaxy/names.csv", text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.starts_with("line 3: unknown slot `middel`"))
    );
}

#[test]
fn names_empty_slot_is_error() {
    let text = "slot,text\nstart,al\nmiddle,a\nend,os\n";
    let mut errors = Errors::default();
    parse_names("galaxy/names.csv", text, &mut errors);
    assert_eq!(messages(errors), vec!["no `region` names".to_owned()]);
}
