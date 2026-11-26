use super::*;
use crate::ship::Ship;

fn skiff() -> Ship {
    let content = sim_data::Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Ship::from_scenario(&content, "skiff_debug", 1, 0).unwrap_or_else(|e| panic!("{e}"))
}

fn total_moles(zones: &[ZoneState]) -> f64 {
    zones.iter().map(|z| z.gas.total()).sum()
}

fn energy(layout: &Layout, zones: &[ZoneState]) -> f64 {
    let s = layout.tuning.atmosphere.structure_heat_capacity_j_per_k_m3;
    zones
        .iter()
        .zip(&layout.zones)
        .map(|(z, l)| z.heat_capacity(l.volume_m3, s) * z.temp_k)
        .sum()
}

#[test]
fn relax_zero_rate_closes_nothing() {
    assert_eq!(relax(0.0, 0.05), 0.0);
}

#[test]
fn relax_negative_rate_is_treated_as_zero() {
    assert_eq!(relax(-5.0, 0.05), 0.0);
}

#[test]
fn relax_huge_rate_closes_whole_gap_without_overshoot() {
    let f = relax(1e9, 0.05);
    assert!(f > 0.999_999 && f <= 1.0);
}

#[test]
fn initial_zone_is_at_tuned_pressure() {
    let ship = skiff();
    let layout = ship.layout();
    let kpa = ship.zones()[0].pressure_kpa(layout.zones[0].volume_m3);
    assert!((kpa - 101.3).abs() < 1e-6, "{kpa}");
}

#[test]
fn exchange_conserves_moles() {
    let ship = skiff();
    let layout = ship.layout().clone();
    let mut zones = ship.zones().to_vec();
    zones[0].gas = zones[0].gas.scaled(0.5);
    let before = total_moles(&zones);
    exchange(&layout, &mut zones, 0, 1, 0.3, 0.3);
    assert!((total_moles(&zones) - before).abs() < 1e-9);
}

#[test]
fn exchange_repeated_equalises_pressure() {
    let ship = skiff();
    let layout = ship.layout().clone();
    let mut zones = ship.zones().to_vec();
    zones[0].gas = zones[0].gas.scaled(0.2);
    for _ in 0..200 {
        exchange(&layout, &mut zones, 0, 1, 0.2, 0.0);
    }
    let pa = zones[0].pressure_kpa(layout.zones[0].volume_m3);
    let pb = zones[1].pressure_kpa(layout.zones[1].volume_m3);
    assert!((pa - pb).abs() < 0.01, "{pa} vs {pb}");
}

#[test]
fn exchange_full_flow_does_not_overshoot() {
    let ship = skiff();
    let layout = ship.layout().clone();
    let mut zones = ship.zones().to_vec();
    zones[0].gas = zones[0].gas.scaled(0.2);
    exchange(&layout, &mut zones, 0, 1, 1.0, 0.0);
    let pa = zones[0].pressure_kpa(layout.zones[0].volume_m3);
    let pb = zones[1].pressure_kpa(layout.zones[1].volume_m3);
    assert!(pa <= pb + 1.0, "{pa} vs {pb}");
}

#[test]
fn vent_removes_gas() {
    let ship = skiff();
    let layout = ship.layout().clone();
    let mut zones = ship.zones().to_vec();
    let before = zones[0].gas.total();
    vent(&layout, &mut zones, 0, 0.1, 0.05);
    assert!(zones[0].gas.total() < before);
}

#[test]
fn vent_zero_hole_keeps_gas() {
    let ship = skiff();
    let layout = ship.layout().clone();
    let mut zones = ship.zones().to_vec();
    let before = zones[0].gas;
    vent(&layout, &mut zones, 0, 0.0, 0.05);
    assert_eq!(zones[0].gas, before);
}

#[test]
fn conduct_conserves_energy_and_narrows_gap() {
    let ship = skiff();
    let layout = ship.layout().clone();
    let mut zones = ship.zones().to_vec();
    zones[0].temp_k = 400.0;
    let before = energy(&layout, &zones);
    conduct(&layout, &mut zones, 0, 1, 0.1);
    assert!((energy(&layout, &zones) - before).abs() / before < 1e-12);
    assert!(zones[0].temp_k < 400.0 && zones[1].temp_k > 293.15);
}

#[test]
fn add_heat_raises_temperature() {
    let ship = skiff();
    let layout = ship.layout().clone();
    let mut zones = ship.zones().to_vec();
    add_heat(&layout, &mut zones, 0, 1.0e6);
    assert!(zones[0].temp_k > 293.15);
}
