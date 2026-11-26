use super::*;
use crate::config::GenConfig;

fn build() -> BuildId {
    BuildId::current(77)
}

fn sim_after(hours: u64) -> Sim {
    let content = sim_data::Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(GenConfig::with_seed(12), &content).unwrap_or_else(|e| panic!("{e}"));
    sim.step_hours(hours);
    sim
}

fn saved(sim: &Sim, build: &BuildId) -> Vec<u8> {
    encode(sim, build).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn save_round_trip_gives_identical_state() {
    let sim = sim_after(300);
    let loaded = decode(&saved(&sim, &build()), &build());
    assert_eq!(loaded, Ok(sim));
}

#[test]
fn save_load_then_continue_matches_uninterrupted_run() {
    let mut straight = sim_after(200);
    let mut resumed =
        decode(&saved(&straight, &build()), &build()).unwrap_or_else(|e| panic!("{e}"));
    straight.step_hours(200);
    resumed.step_hours(200);
    assert_eq!(resumed.state_hash(), straight.state_hash());
}

#[test]
fn save_fresh_run_round_trips() {
    let sim = sim_after(0);
    assert_eq!(decode(&saved(&sim, &build()), &build()), Ok(sim));
}

#[test]
fn save_other_version_is_refused() {
    let other = BuildId {
        version: "0.1.0".to_owned(),
        ..build()
    };
    let bytes = saved(&sim_after(1), &other);
    assert!(matches!(
        decode(&bytes, &build()),
        Err(SaveError::OtherVersion { .. })
    ));
}

#[test]
fn save_other_content_is_refused() {
    let bytes = saved(&sim_after(1), &BuildId::current(78));
    assert_eq!(decode(&bytes, &build()), Err(SaveError::OtherContent));
}

#[test]
fn save_other_format_is_refused() {
    let mut bytes = saved(&sim_after(1), &build());
    // Byte 4 is the varint format number (1); make it 2.
    bytes[4] = 2;
    assert!(matches!(
        decode(&bytes, &build()),
        Err(SaveError::OtherFormat { found: 2, .. })
    ));
}

#[test]
fn save_random_bytes_are_not_a_save() {
    assert_eq!(
        decode(b"PK\x03\x04junk", &build()),
        Err(SaveError::NotASave)
    );
}

#[test]
fn save_empty_file_is_not_a_save() {
    assert_eq!(decode(&[], &build()), Err(SaveError::NotASave));
}

#[test]
fn save_truncated_file_is_corrupt() {
    let bytes = saved(&sim_after(5), &build());
    let cut = &bytes[..bytes.len() / 2];
    assert!(matches!(decode(cut, &build()), Err(SaveError::Corrupt(_))));
}
