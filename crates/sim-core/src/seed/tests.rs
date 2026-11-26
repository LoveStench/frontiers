use super::*;

fn build() -> BuildId {
    BuildId::current(0x1234_5678_9ABC_DEF0)
}

fn config() -> GenConfig {
    GenConfig::with_seed(0xDEAD_BEEF_0102_0304)
}

#[test]
fn seed_round_trip_gives_same_config() {
    let s = encode(&config(), &build());
    assert_eq!(decode(&s, &build()), Ok(config()));
}

#[test]
fn seed_round_trip_extreme_values() {
    let c = GenConfig {
        seed: u64::MAX,
        drifters: 1024,
        grid: 4,
    };
    assert_eq!(decode(&encode(&c, &build()), &build()), Ok(c));
}

#[test]
fn seed_lowercase_and_spaces_are_accepted() {
    let s = encode(&config(), &build()).to_ascii_lowercase();
    let spaced = format!("  {s} ");
    assert_eq!(decode(&spaced, &build()), Ok(config()));
}

#[test]
fn seed_crockford_aliases_are_accepted() {
    let s = encode(&GenConfig::with_seed(0), &build());
    // The first config group of seed 0 is all zeros; type them as letter O.
    let aliased = s.replacen("-0000-", "-OOOO-", 1);
    assert_ne!(aliased, s);
    assert_eq!(decode(&aliased, &build()), Ok(GenConfig::with_seed(0)));
}

#[test]
fn seed_typo_is_refused_by_checksum() {
    let s = encode(&config(), &build());
    let mut chars: Vec<char> = s.chars().collect();
    let i = s.len() - 6;
    chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
    let typo: String = chars.into_iter().collect();
    assert_eq!(decode(&typo, &build()), Err(SeedError::Checksum));
}

#[test]
fn seed_other_version_is_refused() {
    let other = BuildId {
        version: "0.1.0".to_owned(),
        ..build()
    };
    let s = encode(&config(), &other);
    assert!(matches!(
        decode(&s, &build()),
        Err(SeedError::OtherVersion { .. })
    ));
}

#[test]
fn seed_other_content_is_refused() {
    let s = encode(&config(), &BuildId::current(1));
    assert!(matches!(
        decode(&s, &build()),
        Err(SeedError::OtherContent { .. })
    ));
}

#[test]
fn seed_garbage_is_malformed() {
    assert_eq!(decode("hello", &build()), Err(SeedError::Malformed));
}

#[test]
fn seed_empty_is_malformed() {
    assert_eq!(decode("", &build()), Err(SeedError::Malformed));
}

#[test]
fn seed_invalid_config_is_refused() {
    let c = GenConfig {
        drifters: 0,
        ..config()
    };
    assert!(matches!(
        decode(&encode(&c, &build()), &build()),
        Err(SeedError::BadConfig(_))
    ));
}

#[test]
fn seed_error_messages_mention_versions() {
    let e = SeedError::OtherVersion {
        found: "0.1.0".to_owned(),
        expected: "0.0.0".to_owned(),
    };
    let text = e.to_string();
    assert!(text.contains("0.1.0") && text.contains("0.0.0"));
}
