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
fn factions_piracy_chance_over_100_is_error() {
    let text = FACTIONS.replace("chance = 50", "chance = 150");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("[factions.merchants]"))
    );
}

#[test]
fn factions_favours_over_100_is_error() {
    let text = FACTIONS.replace("favours = 60", "favours = 101");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("[factions.federation] drives and principle run 0-100"))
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

#[test]
fn factions_real_file_has_leaders_and_affinity() {
    let mut errors = Errors::default();
    let f = parse_factions(FACTIONS_FILE, FACTIONS, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(f.values().all(|d| !d.leaders.is_empty()));
    assert_eq!(f["federation"].affinity.get("cromdar"), Some(&-60));
}

#[test]
fn factions_drive_out_of_range_is_error() {
    let text = FACTIONS.replace("expand = 35,", "expand = 135,");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(messages(errors).iter().any(|m| m.contains("run 0-100")));
}

#[test]
fn factions_affinity_for_unknown_faction_is_error() {
    let text = FACTIONS.replace("merchants = 40,", "crabs = 40,");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("affinity for unknown faction `crabs`"))
    );
}

#[test]
fn factions_affinity_out_of_range_is_error() {
    let text = FACTIONS.replace("cromdar = -60", "cromdar = -160");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("runs -100 to 100"))
    );
}

#[test]
fn factions_leader_without_names_is_error() {
    let text = FACTIONS.replace(
        "names = [\"Sigrun Kald\", \"Eskil Thaw\", \"Ylva Rimeholt\"]",
        "names = []",
    );
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("leader `Careful broker` needs names"))
    );
}

#[test]
fn factions_leader_tilt_too_big_is_error() {
    let text = FACTIONS.replace("tilt = { pact = 15, expand = -10 }", "tilt = { pact = 60 }");
    let mut errors = Errors::default();
    parse_factions(FACTIONS_FILE, &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("tilt is beyond"))
    );
}
