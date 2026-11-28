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
use crate::war::Wars;

/// What the faction day reads besides the factions and economy.
pub struct Ground<'a> {
    pub cores: &'a [u8],
    /// Each faction's own fleet strength.
    pub strengths: &'a [u32],
    pub tuning: &'a FactionTuning,
    /// Hours from its worlds a fleet can be supplied.
    pub supply_reach: u32,
    /// Each faction's true hegemony score, %, and the hegemon with the day
    /// it became one (internal strife, §8.1).
    pub hegemony: &'a [u32],
    pub hegemon: Option<(u8, u32)>,
    /// Which systems are chokepoints (public geography).
    pub chokepoints: &'a [bool],
}

/// Runs one day for every faction. `control` is each world's controller as
/// of yesterday; it is updated, and every change becomes an event.
pub fn daily(
    factions: &mut [Faction],
    economy: &mut Economy,
    (control, wars): (&mut [u8], &mut Wars),
    g: &Ground,
    events: &mut Vec<EventKind>,
) {
    let (t, cores) = (g.tuning, g.cores);
    let today = economy.day;
    collect(factions, economy, control, t);
    tempers(factions, economy, (control, wars), t);
    if today.is_multiple_of(7) {
        weekly(factions, economy, control, g, today);
    }
    let w = World {
        economy,
        control,
        cores,
        tuning: t,
        today,
        wars,
        strengths: g.strengths,
        supply_reach: g.supply_reach,
        chokepoints: g.chokepoints,
    };
    politics::expire_pacts(factions, &w, events);
    successions(factions, &w, events);
    let chosen = decisions(factions, &w);
    for &(f, _) in &chosen {
        events.extend(politics::coalition_move(factions, f, &w));
    }
    for (f, actions) in chosen {
        act(factions, f, &actions, economy, (control, wars), g, events);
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
        faction.reserve = politics::reserve(upkeep, t);
    }
}

/// A faction's levy and upkeep for a day.
#[must_use]
pub fn accounts(
    economy: &Economy,
    control: &[u8],
    (me, hub): (u8, u16),
    t: &FactionTuning,
) -> (u64, u64) {
    realm::day_accounts(economy, control, (me, hub), t)
}

/// A day of each faction's temper: war need, and weak spells of real
/// hardship (war need alone is no weak spell).
fn tempers(
    factions: &mut [Faction],
    economy: &Economy,
    (control, wars): (&[u8], &Wars),
    t: &FactionTuning,
) {
    for (f, faction) in factions.iter_mut().enumerate() {
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let held = control.iter().filter(|&&c| c == me).count() as u64;
        let (_, upkeep) = realm::day_accounts(economy, control, (me, faction.hub), t);
        let desperate = politics::hardship(faction, (held, upkeep), t) >= t.desperation.reckless;
        let at_war = !wars.enemies_of(me).is_empty();
        let traits = faction.traits;
        faction.temper.daily(&traits, at_war, desperate);
    }
}

fn weekly(factions: &mut [Faction], economy: &mut Economy, control: &[u8], g: &Ground, today: u32) {
    let (t, cores) = (g.tuning, g.cores);
    for (f, faction) in factions.iter_mut().enumerate() {
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        if faction.unpaid {
            realm::unrest(economy, (control, cores), (me, faction.hub), t);
        }
        faction.temper.weekly(economy, (control, me), t);
    }
    for (world, &ruler) in economy.worlds.iter_mut().zip(control) {
        realm::weekly_drift(&mut world.influence, ruler, t);
    }
    strife(factions, economy, control, g, today);
    for faction in factions.iter_mut() {
        for g in &mut faction.grudges {
            *g = (*g - 1).max(0);
        }
    }
    politics::share_beliefs(factions, today);
}

/// Internal strife (§8.1 slow decay): it begins when a faction becomes
/// the hegemon and lasts, through the end of its hegemony, until its score
/// falls below `strife_until_pct`; meanwhile its far worlds lose influence.
fn strife(factions: &mut [Faction], economy: &mut Economy, control: &[u8], g: &Ground, today: u32) {
    let h = &g.tuning.hegemony;
    for (f, faction) in factions.iter_mut().enumerate() {
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let score = g.hegemony.get(f).copied().unwrap_or(0);
        if let Some((_, since)) = g.hegemon.filter(|&(x, _)| x == me) {
            faction.strife_since.get_or_insert(since);
        }
        if score < h.strife_until_pct {
            faction.strife_since = None;
        }
        let Some(since) = faction.strife_since else {
            continue;
        };
        let loss = h.strife(score, today.saturating_sub(since) / 365);
        let gone = realm::strife(
            economy,
            (control, g.cores),
            (me, faction.hub),
            (loss, g.tuning),
        );
        faction.seceded.extend(gone.into_iter().map(|w| (w, today)));
    }
    for faction in factions.iter_mut() {
        faction
            .seceded
            .retain(|&(_, day)| today.saturating_sub(day) < h.secession_days);
    }
}

/// Leaders who have reached their day are succeeded; one facing a
/// challenge (a lost war or a weak spell, for factions with `challenge`)
/// is overthrown by the fiercest rival.
fn successions(factions: &mut [Faction], w: &World, events: &mut Vec<EventKind>) {
    for (f, faction) in factions.iter_mut().enumerate() {
        let since = faction.leader.since_day;
        let overthrown = faction
            .temper
            .challenge_due(&faction.traits, since, w.today, w.tuning);
        if w.today < faction.leader.until_day && !overthrown {
            continue;
        }
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let held = w.control.iter().filter(|&&c| c == me).count() as u64;
        let (_, upkeep) = realm::day_accounts(w.economy, w.control, (me, faction.hub), w.tuning);
        let desperate = politics::desperation(faction, (held, upkeep), w.tuning)
            >= w.tuning.desperation.reckless;
        let (rng, defs) = (&mut faction.rng, &faction.leader_defs);
        let leader = if overthrown {
            faction.temper.challenged();
            Leader::challenger(rng, defs, w.today, w.tuning)
        } else {
            Leader::succeed(rng, defs, w.today, w.tuning, desperate)
        };
        faction.leader = leader;
        events.push(EventKind::LeaderSucceeded {
            faction: me,
            archetype: leader.archetype,
            name: leader.name,
            desperate,
            overthrown,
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
    (control, wars): (&[u8], &mut Wars),
    g: &Ground,
    events: &mut Vec<EventKind>,
) {
    let (t, today) = (g.tuning, economy.day);
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    for &a in actions {
        let event = match a {
            Action::Expand { .. } | Action::Consolidate { .. } => {
                let w = world(economy, control, wars, g);
                if let Some((world, gain)) = politics::pay_for(factions, f, a, &w) {
                    let inf = &mut economy.worlds[usize::from(world)].influence;
                    realm::add(inf, f, gain, t.influence.max);
                }
                None
            }
            Action::ProposePact { with } => {
                let w = world(economy, control, wars, g);
                politics::propose(factions, f, with, &w)
            }
            Action::BreakPact { with } => politics::break_pact(factions, f, with, t),
            Action::DeclareWar { on } => {
                let event = wars.declare(me, on, today);
                if event.is_some() {
                    politics::cancel_pact(factions, f, on);
                }
                event
            }
            Action::ProposePeace { with } => {
                let accepted = politics::accepts_peace(
                    factions,
                    usize::from(with),
                    me,
                    &world(economy, control, wars, g),
                );
                accepted
                    .then(|| wars.make_peace(me, with, today, &t.war))
                    .flatten()
            }
        };
        events.extend(event);
    }
}

/// The view every faction decision reads.
fn world<'a>(economy: &'a Economy, control: &'a [u8], wars: &'a Wars, g: &'a Ground) -> World<'a> {
    World {
        economy,
        control,
        cores: g.cores,
        tuning: g.tuning,
        today: economy.day,
        wars,
        strengths: g.strengths,
        supply_reach: g.supply_reach,
        chokepoints: g.chokepoints,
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
