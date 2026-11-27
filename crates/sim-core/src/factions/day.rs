//! A faction day (DESIGN.md §7b): levies against upkeep; weekly influence
//! drift, fading grudges and partners sharing beliefs; pacts running out;
//! leaders dying of age; each faction deciding on its own day of the cycle;
//! and worlds changing hands. Factions act in index order.

use sim_ai::faction::Action;
use sim_data::factions::FactionTuning;

use super::leader::Leader;
use super::politics::{self, World};
use super::{Faction, realm};
use crate::economy::Economy;
use crate::event::EventKind;

/// Runs one day for every faction. `control` is each world's controller as
/// of yesterday; it is updated, and every change becomes an event.
pub fn daily(
    factions: &mut [Faction],
    economy: &mut Economy,
    (control, cores): (&mut [u8], &[u8]),
    t: &FactionTuning,
    events: &mut Vec<EventKind>,
) {
    let today = economy.day;
    collect(factions, economy, control, t);
    if today.is_multiple_of(7) {
        weekly(factions, economy, control, t, today);
    }
    let w = World {
        economy,
        control,
        cores,
        tuning: t,
        today,
    };
    politics::expire_pacts(factions, &w, events);
    successions(factions, &w, events);
    let chosen = decisions(factions, &w);
    for (f, actions) in chosen {
        act(factions, f, &actions, economy, (control, cores), t, events);
    }
    update_control(factions, economy, control, t, events);
}

/// Levies in, upkeep out (a treasury never goes below zero).
fn collect(factions: &mut [Faction], economy: &Economy, control: &[u8], t: &FactionTuning) {
    for (f, faction) in factions.iter_mut().enumerate() {
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let (levy, upkeep) = realm::day_accounts(economy, control, (me, faction.hub), t);
        let purse = faction.treasury + levy;
        faction.unpaid = purse < upkeep;
        faction.treasury = purse.saturating_sub(upkeep);
    }
}

fn weekly(
    factions: &mut [Faction],
    economy: &mut Economy,
    control: &[u8],
    t: &FactionTuning,
    today: u32,
) {
    for (f, faction) in factions.iter().enumerate() {
        if faction.unpaid {
            let me = u8::try_from(f).unwrap_or(u8::MAX);
            realm::unrest(economy, control, (me, faction.hub), t);
        }
    }
    for (world, &ruler) in economy.worlds.iter_mut().zip(control) {
        realm::weekly_drift(&mut world.influence, ruler, t);
    }
    for faction in factions.iter_mut() {
        for g in &mut faction.grudges {
            *g = (*g - 1).max(0);
        }
    }
    politics::share_beliefs(factions, today);
}

/// Leaders who have reached their day are succeeded.
fn successions(factions: &mut [Faction], w: &World, events: &mut Vec<EventKind>) {
    for (f, faction) in factions.iter_mut().enumerate() {
        if w.today < faction.leader.until_day {
            continue;
        }
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let held = w.control.iter().filter(|&&c| c == me).count() as u64;
        let (_, upkeep) = realm::day_accounts(w.economy, w.control, (me, faction.hub), w.tuning);
        let desperate = politics::desperation(faction, (held, upkeep), w.tuning)
            >= w.tuning.desperation.reckless;
        let leader = Leader::succeed(
            &mut faction.rng,
            &faction.leader_defs,
            w.today,
            w.tuning,
            desperate,
        );
        faction.leader = leader;
        events.push(EventKind::LeaderSucceeded {
            faction: u8::try_from(f).unwrap_or(u8::MAX),
            archetype: leader.archetype,
            name: leader.name,
            desperate,
        });
    }
}

/// Factions whose day it is choose their actions (against the state as it
/// stands before any of them act).
fn decisions(factions: &mut [Faction], w: &World) -> Vec<(usize, Vec<Action>)> {
    let every = w.tuning.decide_every_days.max(1);
    (0..factions.len())
        .filter(|&f| w.today % every == u32::try_from(f).unwrap_or(0) % every)
        .map(|f| (f, politics::choose(factions, f, w)))
        .collect()
}

/// Carries out one faction's chosen actions in order.
fn act(
    factions: &mut [Faction],
    f: usize,
    actions: &[Action],
    economy: &mut Economy,
    (control, cores): (&[u8], &[u8]),
    t: &FactionTuning,
    events: &mut Vec<EventKind>,
) {
    let today = economy.day;
    for &a in actions {
        let event = match a {
            Action::Expand { .. } | Action::Consolidate { .. } => {
                let w = World {
                    economy,
                    control,
                    cores,
                    tuning: t,
                    today,
                };
                if let Some((world, gain)) = politics::pay_for(factions, f, a, &w) {
                    let inf = &mut economy.worlds[usize::from(world)].influence;
                    realm::add(inf, f, gain, t.influence.max);
                }
                None
            }
            Action::ProposePact { with } => {
                let w = World {
                    economy,
                    control,
                    cores,
                    tuning: t,
                    today,
                };
                politics::propose(factions, f, with, &w)
            }
            Action::BreakPact { with } => politics::break_pact(factions, f, with, t),
        };
        events.extend(event);
    }
}

/// Recomputes who controls each world; a change is an event, and each
/// faction's peak holding is kept.
fn update_control(
    factions: &mut [Faction],
    economy: &Economy,
    control: &mut [u8],
    t: &FactionTuning,
    events: &mut Vec<EventKind>,
) {
    for (w, world) in economy.worlds.iter().enumerate() {
        let now = realm::ruler_after(&world.influence, control[w], t);
        if now != control[w] {
            events.push(EventKind::WorldChangedHands {
                world: u16::try_from(w).unwrap_or(u16::MAX),
                from: control[w],
                to: now,
            });
            control[w] = now;
        }
    }
    for (f, faction) in factions.iter_mut().enumerate() {
        let held = control.iter().filter(|&&c| usize::from(c) == f).count();
        faction.peak_worlds = faction.peak_worlds.max(u32::try_from(held).unwrap_or(0));
    }
}

#[cfg(test)]
mod tests;
