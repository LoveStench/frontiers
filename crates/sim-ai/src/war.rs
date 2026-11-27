//! War and peace decisions (DESIGN.md §7b war, decision-making): a
//! faction declares war on a faction it hates enough for its aggression,
//! has no pact or truce with, believes it outguns, and holds worlds within
//! reach of; it offers peace
//! when weary or outmatched, and accepts peace once weary itself. Forces
//! are believed from sightings (the newest sighting of each system).

use crate::faction::{Action, Outlook};

/// Believed fleet strength of each faction: per system, the forces in the
/// newest sighting of a world there; summed over systems.
#[must_use]
pub fn believed_forces(o: &Outlook) -> Vec<u32> {
    let factions = o.affinity.len();
    let mut newest: Vec<(u16, u32, Vec<u16>)> = Vec::new();
    for s in o.known.iter().flatten() {
        match newest.iter_mut().find(|(sys, _, _)| *sys == s.system) {
            Some(entry) if entry.1 < s.day => *entry = (s.system, s.day, s.forces.clone()),
            Some(_) => {}
            None => newest.push((s.system, s.day, s.forces.clone())),
        }
    }
    let mut out = vec![0u32; factions];
    for (_, _, forces) in &newest {
        for (f, v) in forces.iter().enumerate().take(factions) {
            out[f] += u32::from(*v);
        }
    }
    out
}

/// Worlds believed held by `enemy` within reach, as (world, people), the
/// most populous first.
#[must_use]
pub fn prizes(o: &Outlook, enemy: u8) -> Vec<(u16, u64)> {
    let mut out: Vec<(u16, u64)> = o
        .known
        .iter()
        .flatten()
        .filter(|s| {
            u32::from(s.influence.get(usize::from(enemy)).copied().unwrap_or(0))
                >= o.tuning.influence.control
        })
        .filter(|s| {
            let hours = o
                .reach
                .get(usize::from(s.system))
                .copied()
                .unwrap_or(u32::MAX);
            hours <= o.tuning.expand.reach_hours
        })
        .map(|s| (s.world, s.people))
        .collect();
    out.sort_unstable_by_key(|&(w, p)| (std::cmp::Reverse(p), w));
    out
}

/// War and peace options, scored on the shared scale.
#[must_use]
pub fn options(o: &Outlook) -> Vec<(i64, Action)> {
    let forces = believed_forces(o);
    let mut out = Vec::new();
    for (&(enemy, weariness), _) in o.wars.iter().zip(0..) {
        if weariness >= o.tuning.war.peace_weariness || outmatched(o, &forces, enemy) {
            out.push((5000, Action::ProposePeace { with: enemy }));
        }
    }
    for f in 0..o.affinity.len() {
        let Ok(on) = u8::try_from(f) else {
            continue;
        };
        if let Some(score) = war_score(o, &forces, on) {
            out.push((score, Action::DeclareWar { on }));
        }
    }
    out
}

/// Whether it believes `enemy`'s forces outmatch its own (by the war edge).
fn outmatched(o: &Outlook, forces: &[u32], enemy: u8) -> bool {
    let theirs = u64::from(forces.get(usize::from(enemy)).copied().unwrap_or(0));
    u64::from(o.strength) * u64::from(o.tuning.war.edge_pct) < theirs * 100
}

/// How much it wants war with `on`, if it would declare at all.
fn war_score(o: &Outlook, forces: &[u32], on: u8) -> Option<i64> {
    let feeling = o.affinity.get(usize::from(on)).copied().unwrap_or(0);
    let excluded = on == o.me
        || o.wars.iter().any(|w| w.0 == on)
        || o.pacts.iter().any(|p| p.with == on)
        || o.truces.contains(&on);
    let theirs = u64::from(forces.get(usize::from(on)).copied().unwrap_or(0));
    let edge = u64::from(o.strength) * 100 >= theirs * u64::from(o.tuning.war.edge_pct);
    let willing = o.aggression * -feeling >= o.tuning.war.will;
    if excluded || feeling > -o.tuning.war.hate || !willing || o.strength == 0 || !edge {
        return None;
    }
    let prizes = i64::try_from(prizes(o, on).len().min(20)).unwrap_or(0);
    (prizes > 0).then(|| i64::from(-feeling) * 40 + i64::from(o.drives[0]) * prizes)
}

/// Whether faction `o.me` accepts peace offered by `from`: it is weary
/// (half the peace weariness) or believes itself outmatched.
#[must_use]
pub fn accepts_peace(o: &Outlook, from: u8) -> bool {
    let weariness = o.wars.iter().find(|w| w.0 == from).map_or(0, |w| w.1);
    weariness * 2 >= o.tuning.war.peace_weariness || outmatched(o, &believed_forces(o), from)
}

/// Where a faction at war sends its fleets (strongest first): the most
/// populous enemy world in reach for the strongest, the next for the
/// second when it has three or more; the rest hold the frontier, else the
/// hub. In peace, the frontier then the hub.
#[must_use]
pub fn stations(o: &Outlook, fleets: usize) -> Vec<u16> {
    let mut targets: Vec<u16> = Vec::new();
    for &(enemy, _) in o.wars {
        for (w, _) in prizes(o, enemy) {
            let system = o.world_system[usize::from(w)];
            if !targets.contains(&system) {
                targets.push(system);
            }
        }
    }
    let attackers = if fleets >= 3 {
        2
    } else {
        usize::from(fleets >= 1)
    };
    let mut out: Vec<u16> = targets.into_iter().take(attackers).collect();
    let rest = crate::navy::stations(o, fleets.saturating_sub(out.len()));
    out.extend(rest);
    out
}
