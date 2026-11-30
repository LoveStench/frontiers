//! Factions react to what happened (Stage 8d, DESIGN.md §7b): every event
//! the sim logs passes through here once. A restrained faction is provoked
//! by attacks on it and its partners, and mobilises when a war starts; a
//! world taken in war is stripped and starts to resist; each war's swing of
//! worlds is kept, and a war lost is held against the loser's leader.

use sim_data::factions::FactionTuning;

use super::{Faction, INDEPENDENT};
use crate::economy::Economy;
use crate::event::EventKind;
use crate::war::Wars;

/// What reactions read besides the factions and the economy.
pub struct Scene<'a> {
    pub wars: &'a Wars,
    pub tuning: &'a FactionTuning,
}

/// Every faction reacts to `events`, in order.
pub fn react(factions: &mut [Faction], economy: &mut Economy, events: &[EventKind], s: &Scene) {
    for event in events {
        match *event {
            EventKind::WarDeclared { by, on } => war_declared(factions, (by, on), s, economy.day),
            EventKind::BattleFought {
                a,
                b,
                lost_a,
                lost_b,
                ..
            } => battle(factions, (a, lost_a), (b, lost_b), s.tuning),
            EventKind::WorldChangedHands { world, from, to } => {
                changed_hands(factions, economy, (world, from, to), s);
            }
            EventKind::PeaceMade { a, b, .. } => {
                for (x, y) in [(a, b), (b, a)] {
                    if let Some(f) = factions.get_mut(usize::from(x)) {
                        f.temper.war_ended(y);
                    }
                }
            }
            _ => {}
        }
    }
}

/// `by` declared war on `on`: a restrained `on` and `on`'s restrained pact
/// partners are provoked; each restrained side starting its only war
/// mobilises.
fn war_declared(factions: &mut [Faction], (by, on): (u8, u8), s: &Scene, today: u32) {
    let p = &s.tuning.provocation;
    for (i, f) in factions.iter_mut().enumerate() {
        if f.traits.restraint.is_none() {
            continue;
        }
        let me = u8::try_from(i).unwrap_or(u8::MAX);
        if me == on {
            f.temper.provoke(by, p.war_on_it);
        } else if me != by && f.pacts.iter().any(|x| x.with == on) {
            f.temper.provoke(by, p.war_on_partner);
        }
    }
    for side in [by, on] {
        let Some(f) = factions.get_mut(usize::from(side)) else {
            continue;
        };
        f.temper.war_swing(if side == by { on } else { by }, 0);
        let only_war = s.wars.enemies_of(side).len() <= 1;
        if let Some(r) = f.traits.restraint.filter(|_| only_war) {
            let days = crate::galaxy::range(&mut f.rng, r.mobilise_days);
            f.temper.mobilised_on = today + days;
        }
    }
}

/// A battle: a restrained side is provoked by the ships it lost.
fn battle(
    factions: &mut [Faction],
    (a, lost_a): (u8, u8),
    (b, lost_b): (u8, u8),
    t: &FactionTuning,
) {
    for (me, lost, by) in [(a, lost_a, b), (b, lost_b, a)] {
        if let Some(f) = factions.get_mut(usize::from(me))
            && f.traits.restraint.is_some()
        {
            f.temper
                .provoke(by, u32::from(lost) * t.provocation.per_ship);
        }
    }
}

/// World `world` passed from `from` to `to`. A restrained loser is
/// provoked; a world taken in war is stripped (the conqueror is paid) and
/// resists, and the war's swing is kept.
fn changed_hands(
    factions: &mut [Faction],
    economy: &mut Economy,
    (world, from, to): (u16, u8, u8),
    s: &Scene,
) {
    if let Some(f) = factions.get_mut(usize::from(to)) {
        f.temper.grown_on = economy.day;
    }
    if from == INDEPENDENT || to == INDEPENDENT {
        return;
    }
    let t = s.tuning;
    if let Some(f) = factions.get_mut(usize::from(from)) {
        if f.traits.restraint.is_some() {
            f.temper.provoke(to, t.provocation.per_world);
        }
        if s.wars.at_war(from, to) {
            f.temper.war_swing(to, -1);
        }
    }
    if !s.wars.at_war(from, to) {
        return;
    }
    let plunder = economy.strip(usize::from(world), t.conquest.strip_pct);
    if let Some(f) = factions.get_mut(usize::from(to)) {
        f.treasury = f.treasury.saturating_add(plunder);
        f.temper.conquests.push((world, economy.day));
        f.temper.war_swing(from, 1);
    }
}

#[cfg(test)]
mod tests;
