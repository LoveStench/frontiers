//! Occupation and blockade (DESIGN.md §7b war: ground invasions are
//! abstracted into arms consumed plus orbital control). A fleet holding a
//! system with no fleet of the worlds' controller there takes influence
//! from the controller on each enemy-held world each day (the ruler loses
//! what the occupier gains), using munitions from its stores. An
//! enemy fleet in a system blocks supply passing through it.

use sim_data::factions::WarTuning;

use super::Wars;
use crate::economy::Economy;
use crate::factions::realm_add;
use crate::fleets::Military;

/// One day of occupation by every fleet that holds an enemy system.
/// `munitions` is the good index fleets spend on it.
pub fn occupy(
    m: &mut Military,
    wars: &Wars,
    economy: &mut Economy,
    (control, cores): (&[u8], &[u8]),
    (t, munitions, max, core_pct): (&WarTuning, u8, u32, u32),
) {
    let systems = economy.world_systems().to_vec();
    for f in 0..m.fleets.len() {
        let (owner, Some(at)) = (m.fleets[f].owner, m.fleets[f].system()) else {
            continue;
        };
        let targets: Vec<usize> = (0..control.len())
            .filter(|&w| systems[w] == at && wars.at_war(owner, control[w]))
            .filter(|&w| {
                !m.fleets
                    .iter()
                    .any(|g| g.owner == control[w] && g.system() == Some(at))
            })
            .collect();
        if targets.is_empty() || !spend(&mut m.fleets[f].stores, munitions, t.occupy_munitions) {
            continue;
        }
        for w in targets {
            // The ruler loses what the occupier gains (orbital control).
            let inf = &mut economy.worlds[w].influence;
            let ruler = usize::from(control[w]);
            let gain = if cores.get(w) == Some(&control[w]) {
                t.occupy_gain * core_pct / 100
            } else {
                t.occupy_gain
            };
            let loss = u16::try_from(gain).unwrap_or(u16::MAX);
            if let Some(r) = inf.get_mut(ruler) {
                *r = r.saturating_sub(loss);
            }
            realm_add(inf, usize::from(owner), gain, max);
        }
    }
}

/// Takes `units` of good `g` from `stores`; false (nothing taken) if short.
fn spend(stores: &mut [(u8, u32)], g: u8, units: u32) -> bool {
    match stores.iter_mut().find(|(k, _)| *k == g) {
        Some((_, have)) if *have >= units => {
            *have -= units;
            true
        }
        _ => false,
    }
}

/// Where every fleet not under way sits: (owner, system). An enemy fleet
/// in a system blocks supply passing through it.
#[must_use]
pub fn positions(m: &Military) -> Vec<(u8, u16)> {
    m.fleets
        .iter()
        .filter_map(|f| Some((f.owner, f.system()?)))
        .collect()
}

/// Sets each world's visible forces: every faction's fleet strength in its
/// system.
pub fn update_forces(m: &Military, economy: &mut Economy, factions: usize) {
    let systems = economy.world_systems().to_vec();
    for w in &mut economy.worlds {
        w.forces.clear();
        w.forces.resize(factions, 0);
    }
    for f in &m.fleets {
        let Some(at) = f.system() else {
            continue;
        };
        let slot = usize::from(f.owner);
        let strength = u16::try_from(f.strength(&m.classes)).unwrap_or(u16::MAX);
        for (w, world) in economy.worlds.iter_mut().enumerate() {
            if systems[w] == at
                && let Some(v) = world.forces.get_mut(slot)
            {
                *v = v.saturating_add(strength);
            }
        }
    }
}
