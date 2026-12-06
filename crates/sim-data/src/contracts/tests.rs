use super::*;

const REAL: &str = include_str!("../../../../data/contracts/contracts.toml");

fn parsed(text: &str) -> (Option<ContractsContent>, Vec<String>) {
    let mut errors = Errors::default();
    let c = parse(CONTRACTS_FILE, text, &mut errors);
    let messages = errors.into_vec().into_iter().map(|e| e.message).collect();
    (c, messages)
}

#[test]
fn parse_real_file_is_clean() {
    let (c, errors) = parsed(REAL);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(c.is_some());
}

#[test]
fn parse_refuse_tier_above_neutral_is_error() {
    let (_, errors) = parsed(&REAL.replace("refuse_tier = -2", "refuse_tier = 1"));
    assert!(
        errors.iter().any(|m| m.contains("refuse_tier")),
        "{errors:?}"
    );
}

#[test]
fn parse_zero_delivery_days_is_error() {
    let (_, errors) = parsed(&REAL.replacen("days = 20", "days = 0", 1));
    assert!(
        errors.iter().any(|m| m.contains("[delivery]")),
        "{errors:?}"
    );
}

#[test]
fn parse_stranded_pct_over_100_is_error() {
    let (_, errors) = parsed(&REAL.replace("stranded_pct = 50", "stranded_pct = 101"));
    assert!(errors.iter().any(|m| m.contains("[rescue]")), "{errors:?}");
}

#[test]
fn parse_caught_pct_over_100_is_error() {
    let (_, errors) = parsed(&REAL.replace("caught_pct = 50", "caught_pct = 150"));
    assert!(errors.iter().any(|m| m.contains("caught")), "{errors:?}");
}

#[test]
fn parse_unknown_field_is_error() {
    let (c, errors) = parsed(&REAL.replace("[scout]", "[scout]\nbogus = 1"));
    assert!(c.is_none());
    assert!(!errors.is_empty());
}

#[test]
fn parse_fund_days_over_a_year_is_error() {
    let (_, errors) = parsed(&REAL.replace("fund_days = 10", "fund_days = 366"));
    assert!(errors.iter().any(|e| e.contains("fund_days")), "{errors:?}");
}

#[test]
fn parse_levy_pct_over_100_is_error() {
    let (_, errors) = parsed(&REAL.replace("levy_pct = 15", "levy_pct = 101"));
    assert!(errors.iter().any(|e| e.contains("levy_pct")), "{errors:?}");
}
