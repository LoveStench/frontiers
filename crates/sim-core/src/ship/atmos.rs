//! Per-zone air: gas amounts, temperature, pressure; flow through open doors,
//! links and breaches; heat through walls (DESIGN.md §11, life support layer).
//!
//! Flows use relaxation (`1 - exp(-rate * dt)` of the gap per step), so they
//! never overshoot and stay stable at any step size.

use serde::{Deserialize, Serialize};

use super::layout::Layout;
use crate::hash::StateHasher;

/// Gas constant, J/(mol·K).
pub const R: f64 = 8.314_462_618;
/// Molar heat capacity of air at constant volume, J/(mol·K).
pub const CV_AIR: f64 = 20.8;
/// Effective hole size of an open door to space, m².
pub const OPEN_HATCH_M2: f64 = 2.0;

/// Moles of each tracked gas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Gas {
    pub o2: f64,
    pub co2: f64,
    pub n2: f64,
}

impl Gas {
    #[must_use]
    pub fn total(&self) -> f64 {
        self.o2 + self.co2 + self.n2
    }

    /// This mixture scaled by `f`.
    #[must_use]
    pub fn scaled(&self, f: f64) -> Gas {
        Gas {
            o2: self.o2 * f,
            co2: self.co2 * f,
            n2: self.n2 * f,
        }
    }
}

/// Changing state of one zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneState {
    pub gas: Gas,
    pub temp_k: f64,
    /// Fire intensity, 0 (none) to 1.
    pub fire: f64,
    /// Open hull breach area, m².
    pub breach_m2: f64,
    /// Whether this zone's vent damper is open.
    pub damper_open: bool,
}

impl ZoneState {
    /// Fresh air at the tuning's starting pressure and temperature.
    #[must_use]
    pub fn initial(layout: &Layout, volume_m3: f64) -> Self {
        let a = &layout.tuning.atmosphere;
        let moles = a.initial_pressure_kpa * 1000.0 * volume_m3 / (R * a.initial_temperature_k);
        let co2 = moles * a.initial_co2_fraction;
        let o2 = moles * a.initial_o2_fraction;
        Self {
            gas: Gas {
                o2,
                co2,
                n2: moles - o2 - co2,
            },
            temp_k: a.initial_temperature_k,
            fire: 0.0,
            breach_m2: 0.0,
            damper_open: true,
        }
    }

    /// Partial pressure of `moles` in this zone, kPa.
    #[must_use]
    pub fn kpa(&self, moles: f64, volume_m3: f64) -> f64 {
        moles * R * self.temp_k / volume_m3 / 1000.0
    }

    #[must_use]
    pub fn pressure_kpa(&self, volume_m3: f64) -> f64 {
        self.kpa(self.gas.total(), volume_m3)
    }

    /// J/K: the air plus the room's structure.
    #[must_use]
    pub fn heat_capacity(&self, volume_m3: f64, structure_j_per_k_m3: f64) -> f64 {
        self.gas.total() * CV_AIR + volume_m3 * structure_j_per_k_m3
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        for v in [
            self.gas.o2,
            self.gas.co2,
            self.gas.n2,
            self.temp_k,
            self.fire,
            self.breach_m2,
        ] {
            h.write_f64(v);
        }
        h.write_u64(u64::from(self.damper_open));
    }
}

/// Fraction of a gap closed in one step at `rate` per second.
#[must_use]
pub fn relax(rate: f64, dt: f64) -> f64 {
    1.0 - libm::exp(-rate.max(0.0) * dt)
}

/// Adds `joules` of heat to a zone.
pub fn add_heat(layout: &Layout, zones: &mut [ZoneState], z: usize, joules: f64) {
    let c = zones[z].heat_capacity(layout.zones[z].volume_m3, structure(layout));
    zones[z].temp_k = (zones[z].temp_k + joules / c).max(2.7);
}

fn structure(layout: &Layout) -> f64 {
    layout.tuning.atmosphere.structure_heat_capacity_j_per_k_m3
}

/// Moves `moved` (taken from zone `from`) into zone `to`, mixing its heat.
fn transfer(layout: &Layout, zones: &mut [ZoneState], from: usize, to: usize, moved: Gas) {
    let carried_t = zones[from].temp_k;
    let c_to = zones[to].heat_capacity(layout.zones[to].volume_m3, structure(layout));
    let c_moved = moved.total() * CV_AIR;
    let src = &mut zones[from].gas;
    src.o2 -= moved.o2;
    src.co2 -= moved.co2;
    src.n2 -= moved.n2;
    let dst = &mut zones[to];
    dst.gas.o2 += moved.o2;
    dst.gas.co2 += moved.co2;
    dst.gas.n2 += moved.n2;
    if c_to + c_moved > 0.0 {
        dst.temp_k = (c_to * dst.temp_k + c_moved * carried_t) / (c_to + c_moved);
    }
}

/// Bulk flow toward equal pressure, then species mixing, between two zones.
pub fn exchange(layout: &Layout, zones: &mut [ZoneState], a: usize, b: usize, flow: f64, mix: f64) {
    let (va, vb) = (layout.zones[a].volume_m3, layout.zones[b].volume_m3);
    let (ta, tb) = (zones[a].temp_k, zones[b].temp_k);
    let gap = zones[a].gas.total() * ta / va - zones[b].gas.total() * tb / vb;
    let moles = gap / (ta / va + tb / vb) * flow;
    let (from, to, moles) = if moles >= 0.0 {
        (a, b, moles)
    } else {
        (b, a, -moles)
    };
    let source_total = zones[from].gas.total();
    if source_total > 0.0 && moles > 0.0 {
        let moved = zones[from].gas.scaled((moles / source_total).min(1.0));
        transfer(layout, zones, from, to, moved);
    }
    mix_species(layout, zones, a, b, mix);
}

/// Equal-pressure diffusion: each gas moves toward equal concentration.
fn mix_species(layout: &Layout, zones: &mut [ZoneState], a: usize, b: usize, mix: f64) {
    if mix <= 0.0 {
        return;
    }
    let (va, vb) = (layout.zones[a].volume_m3, layout.zones[b].volume_m3);
    let reduced = va * vb / (va + vb);
    let ga = zones[a].gas;
    let gb = zones[b].gas;
    let d = Gas {
        o2: (ga.o2 / va - gb.o2 / vb) * reduced * mix,
        co2: (ga.co2 / va - gb.co2 / vb) * reduced * mix,
        n2: (ga.n2 / va - gb.n2 / vb) * reduced * mix,
    };
    zones[a].gas = Gas {
        o2: ga.o2 - d.o2,
        co2: ga.co2 - d.co2,
        n2: ga.n2 - d.n2,
    };
    zones[b].gas = Gas {
        o2: gb.o2 + d.o2,
        co2: gb.co2 + d.co2,
        n2: gb.n2 + d.n2,
    };
}

/// Vents `hole_m2` of zone `z` to space for one step.
pub fn vent(layout: &Layout, zones: &mut [ZoneState], z: usize, hole_m2: f64, dt: f64) {
    let rate = layout.tuning.atmosphere.breach_rate * hole_m2 / layout.zones[z].volume_m3;
    let keep = 1.0 - relax(rate, dt);
    zones[z].gas = zones[z].gas.scaled(keep);
}

/// Heat leaking through a wall or closed door between two zones.
pub fn conduct(layout: &Layout, zones: &mut [ZoneState], a: usize, b: usize, f: f64) {
    let s = structure(layout);
    let ca = zones[a].heat_capacity(layout.zones[a].volume_m3, s);
    let cb = zones[b].heat_capacity(layout.zones[b].volume_m3, s);
    let joules = (zones[a].temp_k - zones[b].temp_k) * (ca * cb / (ca + cb)) * f;
    zones[a].temp_k -= joules / ca;
    zones[b].temp_k += joules / cb;
}

#[cfg(test)]
mod tests;
