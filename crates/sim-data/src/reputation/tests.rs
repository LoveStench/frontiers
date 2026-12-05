use super::*;

const REAL: &str = include_str!("../../../../data/factions/reputation.toml");

fn parsed(text: &str) -> (Option<ReputationContent>, Vec<String>) {
    let mut errors = Errors::default();
    let r = parse(REPUTATION_FILE, text, &mut errors);
    let messages = errors.into_vec().into_iter().map(|e| e.message).collect();
    (r, messages)
}

fn real() -> ReputationContent {
    let (r, errors) = parsed(REAL);
    assert!(errors.is_empty(), "{errors:?}");
    r.unwrap_or_else(|| panic!("no content"))
}

#[test]
fn parse_real_file_has_every_deed_tag() {
    let r = real();
    for id in DEED_TAGS {
        assert!(r.tags.contains_key(id), "{id}");
    }
}

#[test]
fn parse_missing_tag_is_error() {
    let text = REAL.replace("[tags.betray]", "[tags.betrayal]");
    let (_, errors) = parsed(&text);
    assert!(
        errors.iter().any(|e| e.contains("[tags.betray]")),
        "{errors:?}"
    );
}

#[test]
fn parse_tiers_not_rising_is_error() {
    let text = REAL.replace("tiers = [100, 400, 800]", "tiers = [400, 100, 800]");
    let (_, errors) = parsed(&text);
    assert!(errors.iter().any(|e| e.contains("tiers")), "{errors:?}");
}

#[test]
fn parse_tier_above_scale_is_error() {
    let text = REAL.replace("tiers = [100, 400, 800]", "tiers = [100, 400, 1001]");
    let (_, errors) = parsed(&text);
    assert!(errors.iter().any(|e| e.contains("tiers")), "{errors:?}");
}

#[test]
fn parse_ceiling_above_scale_is_error() {
    let text = REAL.replace("size = 5\nceiling = 150", "size = 5\nceiling = 1500");
    let (_, errors) = parsed(&text);
    assert!(
        errors.iter().any(|e| e.contains("[tags.trade]")),
        "{errors:?}"
    );
}

#[test]
fn parse_independent_unknown_tag_is_error() {
    let text = REAL.replace("[independent]\n", "[independent]\nbribe = 10\n");
    let (_, errors) = parsed(&text);
    assert!(errors.iter().any(|e| e.contains("`bribe`")), "{errors:?}");
}

#[test]
fn parse_independent_weight_out_of_range_is_error() {
    let text = REAL.replace("[independent]\ntrade = 30", "[independent]\ntrade = 130");
    let (_, errors) = parsed(&text);
    assert!(
        errors.iter().any(|e| e.contains("-100 to 100")),
        "{errors:?}"
    );
}

#[test]
fn parse_price_pct_out_of_range_is_error() {
    let text = REAL.replace("price_pct = [0, 10,", "price_pct = [0, 60,");
    let (_, errors) = parsed(&text);
    assert!(errors.iter().any(|e| e.contains("price_pct")), "{errors:?}");
}

#[test]
fn tag_index_follows_id_order() {
    let r = real();
    assert_eq!(r.tag("aid"), Some(0));
    assert_eq!(
        r.tag("trade").map(usize::from),
        r.tags.keys().position(|k| k == "trade")
    );
    assert_eq!(r.tag("bribe"), None);
}

#[test]
fn weights_fill_missing_tags_with_zero() {
    let r = real();
    let values = BTreeMap::from([("trade".to_owned(), 25)]);
    let w = r.weights(&values);
    assert_eq!(w.len(), r.tags.len());
    let trade = usize::from(r.tag("trade").unwrap_or(0));
    assert_eq!(w[trade], 25);
    assert_eq!(w.iter().filter(|&&v| v != 0).count(), 1);
}
