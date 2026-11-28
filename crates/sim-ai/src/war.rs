//! War and peace decisions (DESIGN.md §7b war, decision-making): a
//! faction declares war on a faction it hates enough for its aggression,
//! has no pact or truce with, believes it outguns, and holds worlds within
//! reach of. A war ends on its goals: a side offers peace, and accepts it,
//! when it is outmatched, has nothing left in reach to take, or is fully
//! weary; it offers peace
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
    for (f, v) in out.iter_mut().enumerate() {
        let pct = o.temper.deterrence.get(f).copied().unwrap_or(100);
        *v = u32::try_from(u64::from(*v) * u64::from(pct) / 100).unwrap_or(u32::MAX);
    }
    out
}

/// Worlds believed held by `enemy` within reach, as (world, people), the
/// most populous first.
#[must_use]
pub fn prizes(o: &Outlook, enemy: u8) -> Vec<(u16, u64)> {
    prizes_within(o, enemy, o.tuning.expand.reach_hours)
}

/// As `prizes`, within `hours` of the worlds it holds.
#[must_use]
pub fn prizes_within(o: &Outlook, enemy: u8, hours_max: u32) -> Vec<(u16, u64)> {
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
            hours <= hours_max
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
    for &(enemy, _) in o.wars {
        if done(o, &forces, enemy) {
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
    out.extend(call_to_arms(o));
    out
}

/// Score of answering an ally's call to arms (above any ordinary war).
pub const CALL_TO_ARMS: i64 = 6000;

/// Joining its allies' war on the power its coalition stands against,
/// unless already at war with it or in a truce.
fn call_to_arms(o: &Outlook) -> Option<(i64, Action)> {
    let on = crate::faction::pledged_against(o)?;
    let called = o.coalition.allied_wars.contains(&on);
    let free = !o.wars.iter().any(|w| w.0 == on) && !o.truces.contains(&on);
    (called && free).then_some((CALL_TO_ARMS, Action::DeclareWar { on }))
}

/// Its own strength plus its allies' believed forces.
fn allied_strength(o: &Outlook, forces: &[u32]) -> u64 {
    let allies: u64 = o
        .coalition
        .allies
        .iter()
        .map(|&a| u64::from(forces.get(usize::from(a)).copied().unwrap_or(0)))
        .sum();
    u64::from(o.strength) + allies
}

/// Whether it believes `enemy`'s forces outmatch its own (by the war edge).
fn outmatched(o: &Outlook, forces: &[u32], enemy: u8) -> bool {
    let theirs = u64::from(forces.get(usize::from(enemy)).copied().unwrap_or(0));
    u64::from(o.strength) * u64::from(o.tuning.war.edge_pct) < theirs * 100
}

/// How much it wants war with `on`, if it would declare at all. Against
/// the power its coalition stands against, it needs no hatred and counts
/// its allies' forces with its own.
fn war_score(o: &Outlook, forces: &[u32], on: u8) -> Option<i64> {
    let feeling = o.affinity.get(usize::from(on)).copied().unwrap_or(0);
    let excluded = on == o.me
        || o.wars.iter().any(|w| w.0 == on)
        || o.pacts.iter().any(|p| p.with == on)
        || o.truces.contains(&on);
    let pledged = crate::faction::pledged_against(o) == Some(on);
    let ours = if pledged {
        allied_strength(o, forces)
    } else {
        u64::from(o.strength)
    };
    let theirs = u64::from(forces.get(usize::from(on)).copied().unwrap_or(0));
    let edge = ours * 100 >= theirs * u64::from(o.tuning.war.edge_pct);
    if excluded || !(pledged || willing(o, on, feeling)) || o.strength == 0 || !edge {
        return None;
    }
    let feeling = if pledged {
        feeling.min(-o.tuning.war.hate)
    } else {
        feeling
    };
    let targets = prizes(o, on);
    let prizes = i64::try_from(targets.len().min(20)).unwrap_or(0);
    // A faction that needs war weighs hatred lightly, plunder and weakness
    // heavily.
    let hatred = if o.temper.war_need.is_some() { 10 } else { 40 };
    let plunder = o.temper.war_need.map_or(0, |n| {
        i64::from(n.plunder) * plunder(&targets, ours, theirs)
    });
    (prizes > 0)
        .then(|| i64::from((-feeling).max(0)) * hatred + i64::from(o.drives[0]) * prizes + plunder)
}

/// Whether it would go to war on `on` (feeling `feeling` about it): a
/// restrained faction only once provoked enough; others when they hate it
/// enough for their aggression, or when their war need is urgent.
fn willing(o: &Outlook, on: u8, feeling: i32) -> bool {
    if let Some(r) = o.temper.restraint {
        let provoked = o
            .temper
            .provocation
            .get(usize::from(on))
            .copied()
            .unwrap_or(0);
        return provoked >= r.provocation;
    }
    let hates = o.aggression * -feeling >= o.tuning.war.will && feeling <= -o.tuning.war.hate;
    let urgent = o.temper.war_need.is_some_and(|n| o.temper.need >= n.urgent);
    hates || urgent
}

/// Plunder worth taking from prize worlds `targets` (people, in millions,
/// up to 50), scaled by weakness: our strength's share of both sides'.
#[must_use]
pub fn plunder(targets: &[(u16, u64)], ours: u64, theirs: u64) -> i64 {
    let millions: u64 = targets.iter().map(|&(_, p)| p).sum::<u64>() / 1_000_000;
    let share = ours * 100 / (ours + theirs).max(1);
    i64::try_from(millions.min(50) * share / 100).unwrap_or(0)
}

/// Whether faction `o.me` is done with its war on `enemy`: fully weary,
/// outmatched, or with nothing left in reach to take.
fn done(o: &Outlook, forces: &[u32], enemy: u8) -> bool {
    let weariness = o.wars.iter().find(|w| w.0 == enemy).map_or(0, |w| w.1);
    weariness >= o.tuning.war.peace_weariness
        || outmatched(o, forces, enemy)
        || prizes(o, enemy).is_empty()
}

/// Whether faction `o.me` accepts peace offered by `from`: it is done with
/// the war too (a winner with prizes left fights on until weary).
#[must_use]
pub fn accepts_peace(o: &Outlook, from: u8) -> bool {
    done(o, &believed_forces(o), from)
}

/// Where a faction sends its fleets (strongest first): first to its own
/// invaded systems (the most enemy strength first), then at war the most
/// populous enemy world within supply reach for the next fleet (and the one after
/// when it has three or more); the rest hold the frontier, else the hub.
#[must_use]
pub fn stations(o: &Outlook, fleets: usize) -> Vec<u16> {
    let mut invaded: Vec<(u16, u32)> = o.invaded.to_vec();
    invaded.sort_unstable_by_key(|&(s, p)| (std::cmp::Reverse(p), s));
    let mut out: Vec<u16> = invaded.iter().map(|&(s, _)| s).take(fleets).collect();
    let fleets = fleets - out.len();
    let mut targets: Vec<u16> = Vec::new();
    let reach = o.supply_reach.min(o.tuning.expand.reach_hours);
    for &(enemy, _) in o.wars {
        for (w, _) in prizes_within(o, enemy, reach) {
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
    let attack: Vec<u16> = targets.into_iter().take(attackers).collect();
    let rest = crate::navy::stations(o, fleets.saturating_sub(attack.len()));
    out.extend(attack);
    out.extend(rest);
    out
}

#[cfg(test)]
mod tests;
