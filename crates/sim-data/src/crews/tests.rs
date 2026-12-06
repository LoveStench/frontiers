use super::*;

const REAL: &str = include_str!("../../../../data/crews/crews.toml");
const NAMES: &str = include_str!("../../../../data/crews/names.toml");

fn parsed(text: &str) -> (Option<CrewsParts>, Vec<String>) {
    let mut errors = Errors::default();
    let c = parse(CREWS_FILE, text, &mut errors);
    let messages = errors.into_vec().into_iter().map(|e| e.message).collect();
    (c, messages)
}

fn names(text: &str) -> Vec<String> {
    let mut errors = Errors::default();
    parse_names(CREW_NAMES_FILE, text, &mut errors);
    errors.into_vec().into_iter().map(|e| e.message).collect()
}

#[test]
fn parse_real_file_is_clean() {
    let (c, errors) = parsed(REAL);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(c.is_some_and(|c| c.values.contains_key("rescue")));
}

#[test]
fn parse_zero_cap_is_error() {
    let (_, errors) = parsed(&REAL.replace("cap = 16", "cap = 0"));
    assert!(errors.iter().any(|m| m.contains("cap")), "{errors:?}");
}

#[test]
fn parse_gossip_tier_zero_is_error() {
    let (_, errors) = parsed(&REAL.replace("gossip_tier = 1", "gossip_tier = 0"));
    assert!(
        errors.iter().any(|m| m.contains("gossip_tier")),
        "{errors:?}"
    );
}

#[test]
fn parse_weight_over_100_is_error() {
    let (_, errors) = parsed(&REAL.replace("base = 40", "base = 101"));
    assert!(
        errors.iter().any(|m| m.contains("[values.rescue]")),
        "{errors:?}"
    );
}

#[test]
fn parse_trade_value_is_error() {
    let (_, errors) = parsed(&format!("{REAL}\n[values.trade]\nbase = 5\n"));
    assert!(errors.iter().any(|m| m.contains("trade")), "{errors:?}");
}

#[test]
fn parse_names_real_file_is_clean() {
    assert!(names(NAMES).is_empty());
}

#[test]
fn parse_names_empty_list_is_error() {
    let text = "crew = []\nkind = [\"A\"]\nship_first = [\"B\"]\nship_second = [\"C\"]\n";
    let errors = names(text);
    assert!(errors.iter().any(|m| m.contains("`crew`")), "{errors:?}");
}

#[test]
fn parse_names_blank_name_is_error() {
    let text = "crew = [\" \"]\nkind = [\"A\"]\nship_first = [\"B\"]\nship_second = [\"C\"]\n";
    let errors = names(text);
    assert!(errors.iter().any(|m| m.contains("empty")), "{errors:?}");
}

#[test]
fn weight_neutral_crew_is_base() {
    let v = CrewValue {
        base: 20,
        principled: 0,
        merciful: 60,
    };
    assert_eq!(v.weight([0, 0], 1000), 20);
}

#[test]
fn weight_merciful_crew_adds_axis_share() {
    let v = CrewValue {
        base: 20,
        principled: 0,
        merciful: 60,
    };
    assert_eq!(v.weight([0, 500], 1000), 50);
}

#[test]
fn weight_mercenary_crew_flips_principled_dislike() {
    let v = CrewValue {
        base: -10,
        principled: -70,
        merciful: 0,
    };
    assert_eq!(v.weight([-1000, 0], 1000), 60);
}

#[test]
fn weight_is_held_to_100() {
    let v = CrewValue {
        base: 100,
        principled: 100,
        merciful: 100,
    };
    assert_eq!(v.weight([1000, 1000], 1000), 100);
    assert_eq!(v.weight([-1000, -1000], 1000), -100);
}
