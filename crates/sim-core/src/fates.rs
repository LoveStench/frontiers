//! Fates (DESIGN.md §7b): a faction that has held no world for long enough
//! is beaten. By its piracy inclination its survivors turn pirate, as clans
//! that remember who they were, or join the living faction it likes best
//! (some leaving deserters behind). A remnant clan that grows strong can
//! bring its faction back under its old name and grudges.

use serde::{Deserialize, Serialize};
use sim_data::factions::{FactionTuning, FateTuning};

use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::{Faction, INDEPENDENT, Leader, realm};
use crate::fleets::{FleetShip, Military};
use crate::hash::StateHasher;
use crate::lever;
use crate::pirates::{Cell, Pirates, Remnant};
use crate::war::Wars;

/// How near a faction is to its end, or that it has met it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fate {
    /// Days in a row it has held no world.
    pub landless_days: u32,
    /// The day it was beaten, until it comes back.
    pub fallen: Option<u32>,
}

impl Fate {
    pub fn hash_into(self, h: &mut StateHasher) {
        h.write_u64(
            u64::from(self.landless_days) << 32 | u64::from(self.fallen.unwrap_or(u32::MAX)),
        );
    }
}

/// One ship in this many deserts when a faction joins another.
const DESERTER_SHARE: usize = 4;

/// Everything a fate can touch.
pub struct Realm<'a> {
    pub factions: &'a mut [Faction],
    pub economy: &'a mut Economy,
    pub control: &'a [u8],
    pub military: &'a mut Military,
    pub wars: &'a mut Wars,
    pub pirates: &'a mut Pirates,
    pub tuning: &'a FactionTuning,
}

/// One day: counts landless days, beats those due, and lets remnants
/// return.
pub fn daily(r: &mut Realm, events: &mut Vec<EventKind>) {
    for f in 0..r.factions.len() {
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        if r.factions[f].fate.fallen.is_some() {
            events.extend(try_return(r, f));
            continue;
        }
        let landless = !r.control.contains(&me);
        let faction = &mut r.factions[f];
        faction.fate.landless_days = if landless {
            faction.fate.landless_days + 1
        } else {
            0
        };
        if faction.fate.landless_days >= r.tuning.fates.landless_days {
            fall(r, f, events);
        }
    }
}

/// Faction `f` is beaten.
fn fall(r: &mut Realm, f: usize, events: &mut Vec<EventKind>) {
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    let mut ships = r.military.disband(me);
    let purse = std::mem::take(&mut r.factions[f].treasury);
    let friend = friend_of(r.factions, f);
    cut_ties(r, f);
    lever::dispossess(r.economy, me);
    r.factions[f].fate.fallen = Some(r.economy.day);
    let piracy = r.factions[f].piracy.clone();
    let turns = r.factions[f].rng.below(100) < u64::from(piracy.chance);
    match friend.filter(|_| !turns) {
        Some(by) => {
            let keep = if piracy.deserters == 0 {
                ships.len()
            } else {
                ships.len() - ships.len() / DESERTER_SHARE
            };
            let leaving = ships.split_off(keep);
            let cells = scatter(r, f, piracy.deserters, (leaving, 0));
            join(r, f, usize::from(by), (ships, purse));
            events.push(EventKind::FactionAbsorbed {
                faction: me,
                by,
                cells,
            });
        }
        None => {
            let cells = scatter(r, f, piracy.cells.max(1), (ships, purse));
            events.push(EventKind::FactionCollapsed { faction: me, cells });
        }
    }
}

/// The living faction `f` feels best about (and not badly), if any.
fn friend_of(all: &[Faction], f: usize) -> Option<u8> {
    let feelings = all[f].feelings();
    (0..all.len())
        .filter(|&g| g != f && all[g].fate.fallen.is_none() && feelings[g] >= 0)
        .max_by_key(|&g| (feelings[g], std::cmp::Reverse(g)))
        .and_then(|g| u8::try_from(g).ok())
}

/// Ends every pact, war and coalition of or against faction `f`.
fn cut_ties(r: &mut Realm, f: usize) {
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    r.wars.forget(me);
    for other in r.factions.iter_mut() {
        other.pacts.retain(|p| p.with != me);
        if other.coalition.is_some_and(|c| c.0 == me) {
            other.coalition = None;
        }
    }
    let faction = &mut r.factions[f];
    faction.pacts.clear();
    faction.coalition = None;
    faction.strife_since = None;
}

/// Ships, money and news go to faction `to`.
fn join(r: &mut Realm, f: usize, to: usize, (ships, purse): (Vec<FleetShip>, u64)) {
    let today = r.economy.day;
    let known: Vec<_> = r.factions[f].beliefs.worlds.clone();
    let hub = r.factions[to].hub;
    let owner = u8::try_from(to).unwrap_or(u8::MAX);
    r.military.muster(owner, hub, ships);
    r.factions[to].treasury = r.factions[to].treasury.saturating_add(purse);
    for s in known.iter().flatten() {
        r.factions[to].beliefs.learn(s, today);
    }
}

/// Forms up to `n` remnant clans of faction `f`, sharing out its ships and
/// money; returns how many found a haven.
fn scatter(r: &mut Realm, f: usize, n: u32, (ships, purse): (Vec<FleetShip>, u64)) -> u8 {
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    let worst = worst_enemy(r.factions, f);
    let mut shares: Vec<Vec<FleetShip>> = (0..n).map(|_| Vec::new()).collect();
    for (k, ship) in ships.into_iter().enumerate() {
        let to = k % shares.len().max(1);
        if let Some(share) = shares.get_mut(to) {
            share.push(ship);
        }
    }
    let mut formed = 0;
    let each = u64::from(n.max(1));
    for (k, share) in shares.into_iter().enumerate() {
        // The first clan has the odd credits.
        let odd = if k == 0 { purse % each } else { 0 };
        let remnant = Remnant {
            origin: me,
            against: worst,
            temper: r.factions[f].piracy.temper.clone(),
            ships: share,
            credits: purse / each + odd,
        };
        if r.pirates
            .remnant(remnant, (r.economy, r.control), r.military)
        {
            formed += 1;
        }
    }
    formed
}

/// The faction `f` feels worst about.
fn worst_enemy(all: &[Faction], f: usize) -> Option<u8> {
    let feelings = all[f].feelings();
    (0..all.len())
        .filter(|&g| g != f)
        .min_by_key(|&g| (feelings[g], g))
        .and_then(|g| u8::try_from(g).ok())
}

/// Brings faction `f` back if one of its remnant clans is strong enough,
/// years after its fall, and its haven's system has a free world to hold.
fn try_return(r: &mut Realm, f: usize) -> Option<EventKind> {
    let me = u8::try_from(f).ok()?;
    let t = r.tuning.fates;
    let since = r.factions[f].fate.fallen?;
    if r.economy.day.saturating_sub(since) < t.return_days {
        return None;
    }
    let strong = |c: &Cell| c.origin == Some(me) && ready(c, &t);
    let c = r.pirates.cells.iter().position(strong)?;
    let haven = r.pirates.cells[c].haven;
    if r.control.get(usize::from(haven)) != Some(&INDEPENDENT) {
        return None;
    }
    let clan = r.pirates.cells.remove(c);
    settle(r, f, &clan);
    let hub = clan.haven_system;
    r.military.muster(me, hub, clan.ships);
    rejoin(r, f);
    Some(EventKind::FactionReturned {
        faction: me,
        world: haven,
    })
}

/// Whether a remnant clan is strong enough to bring its faction back.
fn ready(c: &Cell, t: &FateTuning) -> bool {
    c.size() >= t.return_ships && c.credits >= t.return_credits
}

/// Faction `f` takes the free worlds of its clan's haven system.
fn settle(r: &mut Realm, f: usize, clan: &Cell) {
    let today = r.economy.day;
    let start = u16::try_from(r.tuning.influence.home_start).unwrap_or(u16::MAX);
    let systems = r.economy.world_systems().to_vec();
    for w in 0..r.control.len() {
        if systems[w] == clan.haven_system && r.control[w] == INDEPENDENT {
            let inf = &mut r.economy.worlds[w].influence;
            let room = r.tuning.influence.max;
            realm::add(inf, f, u32::from(start), room);
        }
    }
    let faction = &mut r.factions[f];
    faction.fate.fallen = None;
    faction.fate.landless_days = 0;
    faction.hub = clan.haven_system;
    faction.treasury = clan.credits;
    faction.peak_worlds = 0;
    faction.unpaid = false;
    let (rng, defs) = (&mut faction.rng, &faction.leader_defs);
    faction.leader = Leader::succeed(rng, defs, today, r.tuning, false);
}

/// Every other remnant clan of faction `f` comes home.
fn rejoin(r: &mut Realm, f: usize) {
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    let hub = r.factions[f].hub;
    while let Some(c) = r.pirates.cells.iter().position(|c| c.origin == Some(me)) {
        let clan = r.pirates.cells.remove(c);
        r.factions[f].treasury += clan.credits;
        r.military.muster(me, hub, clan.ships);
    }
}

#[cfg(test)]
mod tests;
