//! Faction decisions (DESIGN.md §7b decision-making, §8.2): every faction
//! chooses from the same actions, scored by its drives (with its leader's
//! tilt), its principle and its desperation. Stage 8b: expand into worlds
//! it does not hold, consolidate worlds it holds, propose a pact, or break
//! one. Saving is choosing nothing.
//!
//! Beliefs only (§16 item 3): a faction knows its own records (treasury,
//! its influence everywhere, which worlds it holds, its pacts) for certain,
//! and everything else from its sightings, which may be old.

use sim_beliefs::observe::Sighting;
use sim_beliefs::rng::RngStream;
use sim_beliefs::routes::{NO_ROUTE, Routes};
use sim_data::factions::{FactionTuning, Restraint, WarNeed};

use crate::coalition::CoalitionView;

/// One action a faction takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Spend to raise its influence on a world it does not hold.
    Expand { world: u16 },
    /// Spend to raise its influence on a world it holds.
    Consolidate { world: u16 },
    /// Offer a pact (the other side decides with `pact_score`).
    ProposePact { with: u8 },
    /// Break its pact with a faction.
    BreakPact { with: u8 },
    /// Go to war with a faction.
    DeclareWar { on: u8 },
    /// Offer peace to a faction it is at war with (the other side decides
    /// with `accepts_peace`).
    ProposePeace { with: u8 },
}

/// A pact a faction is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pact {
    pub with: u8,
    pub until_day: u32,
}

/// Everything a faction decides from.
pub struct Outlook<'a> {
    pub me: u8,
    /// The system its hub is in (upkeep grows with distance from it).
    pub hub: u16,
    pub day: u32,
    pub treasury: u64,
    /// Credits it keeps back unless desperate.
    pub reserve: u64,
    /// Its own influence on each world (its own records), by world.
    pub own: &'a [u16],
    /// Worlds it holds (its governors report), by world.
    pub held: &'a [bool],
    /// Hours from the nearest system where it holds a world, by system
    /// (`NO_ROUTE` where none; see `reach_table`).
    pub reach: &'a [u32],
    /// On worlds it holds, the strongest other faction's influence (its
    /// governors report it); 0 elsewhere.
    pub pressure: &'a [u16],
    /// Its newest sighting of each world.
    pub known: &'a [Option<Sighting>],
    /// The system each world is in, and travel times (public geography).
    pub world_system: &'a [u16],
    /// The faction whose home region each world is in (`u8::MAX` for
    /// none; public geography).
    pub core_of: &'a [u8],
    pub routes: &'a Routes,
    pub pacts: &'a [Pact],
    /// How it feels about each faction (by index; its own entry unused).
    pub affinity: &'a [i32],
    /// Drives with the leader's tilt: expand, consolidate, pact.
    pub drives: [i32; 3],
    pub principle: i32,
    /// Its appetite for starting wars (0-100).
    pub aggression: i32,
    /// 0-100.
    pub desperation: u32,
    pub tuning: &'a FactionTuning,
    /// The strength of its own fleets (its own records).
    pub strength: u32,
    /// Its wars: (enemy, its own weariness).
    pub wars: &'a [(u8, u32)],
    /// Factions it is in a truce with.
    pub truces: &'a [u8],
    /// Systems where it holds worlds and an enemy fleet sits (its
    /// governors report them), with the enemy strength there.
    pub invaded: &'a [(u16, u32)],
    /// Hours from its worlds a fleet can still be supplied.
    pub supply_reach: u32,
    /// Worlds that seceded from it in strife (its own records); it does
    /// not expand into them (§8.1).
    pub closed: &'a [u16],
    /// Its coalition, if any (§8.1).
    pub coalition: CoalitionView<'a>,
    /// What its traits bring to war decisions (Stage 8d).
    pub temper: TemperView<'a>,
}

/// What a faction's traits bring to its war decisions (DESIGN.md §7b
/// Federation and Cromdar): its own restraint and provocation, its own war
/// need, and everyone's deterrence (public: a power's reserve is known by
/// reputation).
#[derive(Debug, Clone, Copy, Default)]
pub struct TemperView<'a> {
    pub restraint: Option<Restraint>,
    /// Its provocation toward each faction, by index.
    pub provocation: &'a [u32],
    pub war_need: Option<WarNeed>,
    /// Its war need now (0-100).
    pub need: u32,
    /// Each faction's deterrence %, by index (100 for none).
    pub deterrence: &'a [u32],
    /// Added to how it values any pact (stalled growth).
    pub pact_lean: i32,
}

/// A scored option.
type Scored = (i64, Action);

/// Its actions this decision, best first, each affordable when chosen.
#[must_use]
pub fn decide(o: &Outlook, rng: &mut RngStream) -> Vec<Action> {
    let mut options = options(o, rng);
    options.sort_by_key(|&(score, a)| (std::cmp::Reverse(score), order_key(a)));
    let mut out = Vec::new();
    let reckless = o.desperation >= o.tuning.desperation.reckless;
    let mut purse = if reckless {
        o.treasury
    } else {
        o.treasury.saturating_sub(o.reserve)
    };
    let mut proposed = false;
    for (score, action) in options {
        if out.len() >= o.tuning.actions_per_decision as usize || score <= 0 {
            break;
        }
        let cost = cost_of(o, action);
        let proposal = matches!(
            action,
            Action::ProposePact { .. } | Action::DeclareWar { .. }
        );
        if cost > purse || (proposal && proposed) {
            continue;
        }
        purse -= cost;
        proposed |= proposal;
        out.push(action);
    }
    out
}

/// A stable order for equal scores.
fn order_key(a: Action) -> (u8, u16) {
    match a {
        Action::Expand { world } => (0, world),
        Action::Consolidate { world } => (1, world),
        Action::ProposePact { with } => (2, u16::from(with)),
        Action::BreakPact { with } => (3, u16::from(with)),
        Action::DeclareWar { on } => (4, u16::from(on)),
        Action::ProposePeace { with } => (5, u16::from(with)),
    }
}

/// Every option with its score (a little noise keeps factions from
/// marching in lockstep). Scores share one scale: a drive (0-100) times
/// what the action is worth, so that typical expansions, consolidations
/// and pacts all score in the low thousands and compete fairly.
fn options(o: &Outlook, rng: &mut RngStream) -> Vec<Scored> {
    let mut out = Vec::new();
    let mut blocked: Vec<(u8, i64)> = Vec::new();
    for w in 0..o.known.len() {
        if let Some(scored) = world_option(o, w, &mut blocked) {
            out.push(scored);
        }
    }
    out.extend(pact_options(o, &blocked));
    out.extend(crate::war::options(o));
    for (score, _) in &mut out {
        let noise = i64::try_from(rng.below(21)).unwrap_or(10) - 10;
        *score += *score * noise / 100;
    }
    out
}

/// Expand or consolidate on world `w`, if it is known and worth anything.
/// An expansion a pact forbids is noted in `blocked` (partner, score).
fn world_option(o: &Outlook, w: usize, blocked: &mut Vec<(u8, i64)>) -> Option<Scored> {
    let s = o.known[w].as_ref()?;
    let world = u16::try_from(w).ok()?;
    let weight = 1 + i64::try_from(s.people / 250_000).unwrap_or(i64::MAX);
    let max = i64::from(o.tuning.influence.max.max(1));
    let (rival, rival_id) = strongest_rival(o, s);
    if o.held[w] {
        let pressed = i64::from(o.pressure.get(w).copied().unwrap_or(0));
        let gain = i64::from(o.tuning.consolidate.gain);
        let worth = weight * gain * pressed * 2 / (cost_k(o.tuning.consolidate.cost) * max);
        let score = i64::from(o.drives[1]) * worth;
        return (score > 0).then_some((score, Action::Consolidate { world }));
    }
    expand_option(o, w, s, (rival, rival_id), blocked)
}

/// Expanding into world `w` (sighted as `s`, its strongest rival there
/// `rival`), if within reach and worth its upkeep. Where a pact partner
/// holds it, or is ahead of it there, the expansion is noted in `blocked`.
fn expand_option(
    o: &Outlook,
    w: usize,
    s: &Sighting,
    (rival, rival_id): (i64, Option<u8>),
    blocked: &mut Vec<(u8, i64)>,
) -> Option<Scored> {
    let world = u16::try_from(w).ok()?;
    if o.closed.contains(&world) {
        return None;
    }
    let hours = reach(o, w)?;
    let cost = o.tuning.expand.cost + u64::from(hours) * o.tuning.expand.cost_per_hour;
    // Worth taking only if its levy (as well supplied as it was seen)
    // beats its upkeep (more the farther from the hub); weighed by that
    // net gain a day.
    let upkeep = o
        .tuning
        .world_upkeep(o.routes.hours(o.hub, o.world_system[w]));
    let net = i64::try_from(o.tuning.levy(s.people, s.met_pct)).unwrap_or(0)
        - i64::try_from(upkeep).unwrap_or(i64::MAX);
    if net <= 0 {
        return None;
    }
    let max = i64::from(o.tuning.influence.max.max(1));
    let holds = u32::try_from(rival).unwrap_or(0) >= o.tuning.influence.keep;
    let gain = i64::from(gain_into(o, w, rival_id.filter(|_| holds)));
    let worth = (1 + net / 4) * gain * (max - rival).max(0) / (cost_k(cost) * max);
    let score = i64::from(o.drives[0]) * worth;
    let ahead = rival > i64::from(o.own[w]);
    // What a pact with this rival forbids (or would forbid) here.
    if let Some(r) = rival_id.filter(|_| holds || ahead) {
        blocked.push((r, score));
        if o.pacts.iter().any(|p| p.with == r) || o.coalition.allies.contains(&r) {
            return None;
        }
    }
    (score > 0).then_some((score, Action::Expand { world }))
}

/// The influence an expansion into world `w` achieves, held by `ruler`
/// (if anyone): less against a ruler, least in the ruler's home region.
#[must_use]
pub fn gain_into(o: &Outlook, w: usize, ruler: Option<u8>) -> u32 {
    let e = &o.tuning.expand;
    let pct = match ruler {
        Some(r) if o.core_of.get(w) == Some(&r) => e.core_gain_pct,
        Some(_) => e.contest_gain_pct,
        None => 100,
    };
    e.gain * pct / 100
}

/// Thousands of credits, at least 1.
fn cost_k(cost: u64) -> i64 {
    i64::try_from(cost / 1000).unwrap_or(i64::MAX).max(1)
}

/// The highest influence another faction had on the sighted world, and
/// whose it was.
fn strongest_rival(o: &Outlook, s: &Sighting) -> (i64, Option<u8>) {
    s.influence
        .iter()
        .enumerate()
        .filter(|&(f, _)| f != usize::from(o.me))
        .max_by_key(|&(f, i)| (*i, std::cmp::Reverse(f)))
        .map_or((0, None), |(f, i)| (i64::from(*i), u8::try_from(f).ok()))
}

/// Hours from the nearest world it holds to world `w`, if within reach.
fn reach(o: &Outlook, w: usize) -> Option<u32> {
    o.reach
        .get(usize::from(o.world_system[w]))
        .copied()
        .filter(|&h| h != NO_ROUTE && h <= o.tuning.expand.reach_hours)
}

/// For each system (up to the highest one with a world), hours from the
/// nearest system where `held` has a world (`NO_ROUTE` if none).
#[must_use]
pub fn reach_table(held: &[bool], world_system: &[u16], routes: &Routes) -> Vec<u32> {
    let mut from: Vec<u16> = (0..held.len())
        .filter(|&w| held[w])
        .map(|w| world_system[w])
        .collect();
    from.sort_unstable();
    from.dedup();
    let systems = world_system
        .iter()
        .copied()
        .max()
        .map_or(0, |m| usize::from(m) + 1);
    (0..systems)
        .map(|s| {
            let to = u16::try_from(s).unwrap_or(u16::MAX);
            from.iter()
                .map(|&h| routes.hours(h, to))
                .min()
                .unwrap_or(NO_ROUTE)
        })
        .collect()
}

/// Pacts to propose (factions it has none with and would want one with,
/// unless it would break the pact at once) and pacts to break (when what a
/// pact blocks is worth more than the pact itself plus what its principle
/// lets it ignore).
fn pact_options(o: &Outlook, blocked: &[(u8, i64)]) -> Vec<Scored> {
    let mut out = Vec::new();
    for f in 0..o.affinity.len() {
        let Ok(with) = u8::try_from(f) else {
            continue;
        };
        if with == o.me || pledged_against(o) == Some(with) {
            continue;
        }
        let forbids = blocked.iter().filter(|b| b.0 == with).map(|b| b.1).max();
        let keep = keep_value(o, with);
        if o.pacts.iter().any(|p| p.with == with) {
            if let Some(gain) = forbids.filter(|g| *g > keep) {
                out.push((gain - keep, Action::BreakPact { with }));
            }
        } else {
            let score = pact_score(o, with);
            let would_break = forbids.is_some_and(|g| g > keep);
            if score >= o.tuning.pacts.accept && !would_break {
                out.push((
                    i64::from(o.drives[2]) * i64::from(score),
                    Action::ProposePact { with },
                ));
            }
        }
    }
    out
}

/// Whether faction `o.me` takes a pact offered by `from`: it wants one
/// enough, and would not break it at once over what it forbids.
#[must_use]
pub fn accepts(o: &Outlook, from: u8) -> bool {
    let mut blocked = Vec::new();
    for w in 0..o.known.len() {
        let _ = world_option(o, w, &mut blocked);
    }
    let forbids = blocked.iter().filter(|b| b.0 == from).map(|b| b.1).max();
    pledged_against(o) != Some(from)
        && pact_score(o, from) >= o.tuning.pacts.accept
        && forbids.is_none_or(|g| g <= keep_value(o, from))
}

/// The power its coalition stands against, if it is in one.
#[must_use]
pub fn pledged_against(o: &Outlook) -> Option<u8> {
    o.coalition.pledge.map(|(against, _)| against)
}

/// What keeping a pact with `with` is worth: the pact itself (pact drive
/// times pact score) plus its principle (less when desperate).
fn keep_value(o: &Outlook, with: u8) -> i64 {
    let honour = i64::from(o.principle) * i64::from(o.tuning.pacts.break_cost);
    let honour = honour * (200 - i64::from(o.desperation.min(100))) / 200;
    honour + i64::from(o.drives[2]) * i64::from(pact_score(o, with).max(0))
}

/// How much faction `o.me` wants a pact with `other`: affinity, plus
/// contact (worlds where both are believed to have a hold, 2 each up to
/// 10), plus a quarter of its desperation (desperate factions want
/// friends).
#[must_use]
pub fn pact_score(o: &Outlook, other: u8) -> i32 {
    let affinity = o.affinity.get(usize::from(other)).copied().unwrap_or(0);
    let contact = o
        .known
        .iter()
        .flatten()
        .filter(|s| {
            let mine = o.own.get(usize::from(s.world)).copied().unwrap_or(0) > 0;
            let theirs = s.influence.get(usize::from(other)).copied().unwrap_or(0) > 0;
            mine && theirs
        })
        .count();
    let contact = i32::try_from(contact.min(10)).unwrap_or(10) * 2;
    let desperate = i32::try_from(o.desperation.min(100)).unwrap_or(0) / 4;
    affinity + contact + desperate + o.temper.pact_lean
}

/// Credits an action costs (pacts cost nothing).
#[must_use]
pub fn cost_of(o: &Outlook, a: Action) -> u64 {
    match a {
        Action::Expand { world } => {
            let hours = reach(o, usize::from(world)).unwrap_or(o.tuning.expand.reach_hours);
            o.tuning.expand.cost + u64::from(hours) * o.tuning.expand.cost_per_hour
        }
        Action::Consolidate { .. } => o.tuning.consolidate.cost,
        Action::ProposePact { .. }
        | Action::BreakPact { .. }
        | Action::DeclareWar { .. }
        | Action::ProposePeace { .. } => 0,
    }
}

#[cfg(test)]
pub(crate) mod tests;
