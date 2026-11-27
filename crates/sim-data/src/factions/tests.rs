use super::*;

const FACTIONS: &str = include_str!("../../../../data/factions/factions.toml");
const HISTORY: &str = include_str!("../../../../data/history/history.toml");

fn messages(errors: Errors) -> Vec<String> {
    errors.into_vec().into_iter().map(|e| e.message).collect()
}

#[test]
fn factions_real_file_has_the_three_majors() {
    let mut errors = Errors::default();
    let f = parse_factions(FACTIONS_FILE, FACTIONS, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    let ids: Vec<&str> = f.keys().map(String::as_str).collect();
    assert_eq!(ids, ["cromdar", "federation", "merchants"]);
}

#[test]
fn factions_unknown_home_is_error() {
    let text = FACTIONS.replace("home = \"home_central\"", "home = \"moon\"");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("unknown home `moon`"))
    );
}

#[test]
fn factions_too_many_in_one_home_is_error() {
    let text = FACTIONS.replace("home = \"home_central\"", "home = \"home_edge\"");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("3 factions start in `home_edge`"))
    );
}

#[test]
fn factions_empty_name_is_error() {
    let text = FACTIONS.replace("name = \"Federation of Sol\"", "name = \" \"");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("[factions.federation] name is empty"))
    );
}

#[test]
fn history_real_file_parses_cleanly() {
    let mut errors = Errors::default();
    let t = parse_history(HISTORY_FILE, HISTORY, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(t.map(|t| t.full_detail_days), Some(365));
}

#[test]
fn history_zero_detail_days_is_error() {
    let text = HISTORY.replace("full_detail_days = 365", "full_detail_days = 0");
    let mut errors = Errors::default();
    parse_history(HISTORY_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("full_detail_days must be above 0"))
    );
}

#[test]
fn history_zero_famine_days_is_error() {
    let text = HISTORY.replace("famine_after_days = 14", "famine_after_days = 0");
    let mut errors = Errors::default();
    parse_history(HISTORY_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("famine_after_days must be above 0"))
    );
}
