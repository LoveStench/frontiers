//! A faction's decisions, carried out (DESIGN.md §7b, §8.2): `sim-core`
//! builds each faction's view from its own records and its beliefs, calls
//! `sim_ai::faction` (beliefs only, §16 item 3), and applies what it
//! chose. Also pacts: proposals the other side accepts or refuses on its
//! own view, breaks that leave a grudge, expiry with renewal, and partners
//! sharing what they know.

use sim_ai::coalition::{self, CoalitionView, Move};
use sim_ai::faction::{self, Action, Outlook, Pact, TemperView};
use sim_data::factions::FactionTuning;

use super::{Faction, PactState, realm};
use crate::economy::Economy;
use crate::event::EventKind;
use crate::war::Wars;

/// Days in a year, for pact lengths.
const YEAR_DAYS: u32 = 365;

/// What a faction's view is built from, besides the faction itself.
pub struct World<'a> {
    pub economy: &'a Economy,
    pub control: &'a [u8],
    /// The faction whose home region each world is in.
    pub cores: &'a [u8],
    pub tuning: &'a FactionTuning,
    pub today: u32,
    pub wars: &'a Wars,
    /// Each faction's own fleet strength.
    pub strengths: &'a [u32],
    /// Hours from its worlds a fleet can be supplied (fleet tuning).
    pub supply_reach: u32,
    /// Which systems are chokepoints (public geography).
    pub chokepoints: &'a [bool],
}

/// Faction `f`'s own records (influence everywhere, worlds held) and pacts
/// in the planner's form.
pub struct Records {
    own: Vec<u16>,
    held: Vec<bool>,
    reach: Vec<u32>,
    pressure: Vec<u16>,
    /// Worlds held and their daily upkeep.
    realm: (u64, u64),
    pacts: Vec<Pact>,
    feelings: Vec<i32>,
    wars: Vec<(u8, u32)>,
    truces: Vec<u8>,
    invaded: Vec<(u16, u32)>,
    allies: Vec<u8>,
    /// Factions its allies are at war with.
    allied_wars: Vec<u8>,
    /// Worlds that seceded from it and are closed to its expansion.
    closed: Vec<u16>,
    /// Each faction's deterrence % (public reputation of its reserve).
    deterrence: Vec<u32>,
}

impl Records {
    pub fn of(factions: &[Faction], f: usize, w: &World) -> Self {
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let held = w.control.iter().filter(|&&c| c == me).count() as u64;
        let (_, upkeep) =
            realm::day_accounts(w.economy, w.control, (me, factions[f].hub), w.tuning);
        let held_worlds: Vec<bool> = w.control.iter().map(|&c| c == me).collect();
        let systems = w.economy.world_systems();
        let allies = Faction::allies(factions, f);
        Self {
            deterrence: deterrence(factions),
            closed: factions[f].seceded.iter().map(|&(x, _)| x).collect(),
            allied_wars: allied_wars(w, &allies),
            realm: (held, upkeep),
            reach: faction::reach_table(&held_worlds, systems, w.economy.routes()),
            own: own_influence(w, f),
            held: held_worlds,
            pressure: pressure(w, me),
            wars: w
                .wars
                .enemies_of(me)
                .into_iter()
                .map(|e| (e, w.wars.weariness(me, e)))
                .collect(),
            invaded: invaded(w, me, &allies),
            allies,
            truces: (0..factions.len())
                .filter_map(|o| u8::try_from(o).ok())
                .filter(|&o| w.wars.in_truce(me, o, w.today))
                .collect(),
            pacts: factions[f]
                .pacts
                .iter()
                .map(|p| Pact {
                    with: p.with,
                    until_day: p.until_day,
                })
                .collect(),
            feelings: factions[f].feelings(),
        }
    }

    /// The faction's whole view.
    pub fn outlook<'a>(&'a self, faction: &'a Faction, f: usize, w: &'a World) -> Outlook<'a> {
        Outlook {
            me: u8::try_from(f).unwrap_or(u8::MAX),
            hub: faction.hub,
            day: w.today,
            treasury: faction.treasury,
            reserve: reserve(self.realm.1, w.tuning),
            own: &self.own,
            held: &self.held,
            reach: &self.reach,
            pressure: &self.pressure,
            known: &faction.beliefs.worlds,
            world_system: w.economy.world_systems(),
            core_of: w.cores,
            routes: w.economy.routes(),
            pacts: &self.pacts,
            affinity: &self.feelings,
            drives: faction.effective_drives(w.today),
            principle: faction.principle,
            aggression: faction.aggression,
            desperation: desperation(faction, self.realm, w.tuning),
            tuning: w.tuning,
            strength: w.strengths.get(f).copied().unwrap_or(0),
            wars: &self.wars,
            truces: &self.truces,
            invaded: &self.invaded,
            supply_reach: w.supply_reach,
            closed: &self.closed,
            temper: temper_view(faction, &self.deterrence, w.today),
            coalition: CoalitionView {
                pledge: faction.coalition,
                left: faction.coalition_left,
                allies: &self.allies,
                allied_wars: &self.allied_wars,
                chokepoints: w.chokepoints,
            },
        }
    }
}

/// Faction `f`'s influence on each world (its own records).
fn own_influence(w: &World, f: usize) -> Vec<u16> {
    w.economy
        .worlds
        .iter()
        .map(|x| x.influence.get(f).copied().unwrap_or(0))
        .collect()
}

/// Factions any of `allies` is at war with, in order.
fn allied_wars(w: &World, allies: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = allies.iter().flat_map(|&a| w.wars.enemies_of(a)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Systems where faction `me` or a coalition ally holds a world and
/// `me`'s enemies' forces sit, with their strength (governors report them,
/// and allies share their reports): members defend each other's systems.
fn invaded(w: &World, me: u8, allies: &[u8]) -> Vec<(u16, u32)> {
    let enemies = w.wars.enemies_of(me);
    let systems = w.economy.world_systems();
    let mut out: Vec<(u16, u32)> = Vec::new();
    for (x, world) in w.economy.worlds.iter().enumerate() {
        let ours = w.control[x] == me || allies.contains(&w.control[x]);
        if !ours || out.iter().any(|(s, _)| *s == systems[x]) {
            continue;
        }
        let strength: u32 = enemies
            .iter()
            .map(|&e| u32::from(world.forces.get(usize::from(e)).copied().unwrap_or(0)))
            .sum();
        if strength > 0 {
            out.push((systems[x], strength));
        }
    }
    out
}

/// Each faction's deterrence %: what all believe of its reserve (100 for
/// none).
fn deterrence(factions: &[Faction]) -> Vec<u32> {
    factions
        .iter()
        .map(|x| x.traits.restraint.map_or(100, |r| r.deterrence_pct))
        .collect()
}

/// What `faction`'s traits bring to its war decisions.
fn temper_view<'a>(faction: &'a Faction, deterrence: &'a [u32], today: u32) -> TemperView<'a> {
    let stalled = faction.temper.stalled(&faction.traits, today);
    TemperView {
        restraint: faction.traits.restraint,
        provocation: &faction.temper.provocation,
        war_need: faction.traits.war_need,
        need: faction.temper.war_need(&faction.traits),
        deterrence,
        pact_lean: stalled.map_or(0, |g| g.pact),
    }
}

/// On each world faction `me` holds, the strongest other faction's
/// influence (its governors report it); 0 elsewhere.
fn pressure(w: &World, me: u8) -> Vec<u16> {
    w.economy
        .worlds
        .iter()
        .zip(w.control)
        .map(|(x, &c)| {
            let others = x.influence.iter().enumerate();
            let strongest = others
                .filter(|&(g, _)| g != usize::from(me))
                .map(|(_, &i)| i)
                .max();
            if c == me { strongest.unwrap_or(0) } else { 0 }
        })
        .collect()
}

/// Credits a faction keeps back: half its desperation line (`upkeep` a
/// day for `reserve_days`), so spending alone never makes it desperate.
#[must_use]
pub fn reserve(upkeep: u64, t: &FactionTuning) -> u64 {
    upkeep * t.desperation.reserve_days / 2
}

/// 0-100: how hard pressed the faction is (`hardship`) or how badly it
/// needs a war (war need), whichever is worse.
#[must_use]
pub fn desperation(faction: &Faction, realm: (u64, u64), t: &FactionTuning) -> u32 {
    let need = faction.temper.war_need(&faction.traits);
    hardship(faction, realm, t).max(need)
}

/// 0-100: how short of money (under `reserve_days` of upkeep) or of worlds
/// (fewer than its peak) the faction is, whichever is worse.
#[must_use]
pub fn hardship(faction: &Faction, (count, upkeep): (u64, u64), t: &FactionTuning) -> u32 {
    let reserve = upkeep * t.desperation.reserve_days;
    let money = if reserve > faction.treasury {
        (reserve - faction.treasury) * 100 / reserve
    } else {
        0
    };
    let peak = u64::from(faction.peak_worlds);
    let lost = if peak > count {
        (peak - count) * 200 / peak
    } else {
        0
    };
    u32::try_from(money.max(lost).min(100)).unwrap_or(100)
}

/// Faction `f` decides; returns its actions (the faction's RNG moves on).
pub fn choose(factions: &mut [Faction], f: usize, w: &World) -> Vec<Action> {
    let records = Records::of(factions, f, w);
    let mut rng = factions[f].rng.clone();
    let actions = faction::decide(&records.outlook(&factions[f], f, w), &mut rng);
    factions[f].rng = rng;
    actions
}

/// Pays for faction `f`'s expand or consolidate action from its treasury;
/// returns the world and the influence to add there (scaled by its
/// leader's strength), or `None` if it cannot pay or the action spends
/// nothing.
pub fn pay_for(factions: &mut [Faction], f: usize, a: Action, w: &World) -> Option<(u16, u32)> {
    let records = Records::of(factions, f, w);
    let outlook = records.outlook(&factions[f], f, w);
    let (world, gain) = match a {
        Action::Expand { world } => {
            let ruler = w.control[usize::from(world)];
            let rival = (ruler != super::INDEPENDENT && usize::from(ruler) != f).then_some(ruler);
            (
                world,
                faction::gain_into(&outlook, usize::from(world), rival),
            )
        }
        Action::Consolidate { world } => (world, w.tuning.consolidate.gain),
        Action::ProposePact { .. }
        | Action::BreakPact { .. }
        | Action::DeclareWar { .. }
        | Action::ProposePeace { .. } => return None,
    };
    let cost = faction::cost_of(&outlook, a);
    factions[f].treasury = factions[f].treasury.checked_sub(cost)?;
    Some((world, factions[f].leader.scale(gain)))
}

/// Faction `f` offers a pact to `other`, which accepts if its own view
/// scores one high enough. Returns the event, if signed.
pub fn propose(factions: &mut [Faction], f: usize, other: u8, w: &World) -> Option<EventKind> {
    let o = usize::from(other);
    if o >= factions.len() || o == f || factions[f].pacts.iter().any(|p| p.with == other) {
        return None;
    }
    if factions[o].fate.fallen.is_some() {
        return None;
    }
    let me = u8::try_from(f).ok()?;
    let records = Records::of(factions, o, w);
    if !faction::accepts(&records.outlook(&factions[o], o, w), me) {
        return None;
    }
    let years = crate::galaxy::range(&mut factions[f].rng, w.tuning.pacts.years);
    let until_day = w.today + years * YEAR_DAYS;
    factions[f].pacts.push(PactState {
        with: other,
        until_day,
    });
    factions[o].pacts.push(PactState {
        with: me,
        until_day,
    });
    Some(EventKind::PactSigned {
        a: me.min(other),
        b: me.max(other),
    })
}

/// Faction `f` breaks its pact with `other`; `other` bears a grudge, the
/// bigger for each time `f` has done it before (up to 200).
pub fn break_pact(
    factions: &mut [Faction],
    f: usize,
    other: u8,
    t: &FactionTuning,
) -> Option<EventKind> {
    let o = usize::from(other);
    let me = u8::try_from(f).ok()?;
    let had = factions[f].pacts.iter().any(|p| p.with == other);
    if !had || o >= factions.len() {
        return None;
    }
    factions[f].pacts.retain(|p| p.with != other);
    factions[o].pacts.retain(|p| p.with != me);
    let wronged = &mut factions[o];
    wronged.betrayals[f] += 1;
    let times = i32::try_from(wronged.betrayals[f]).unwrap_or(i32::MAX);
    wronged.grudges[f] = (wronged.grudges[f] + t.pacts.grudge.saturating_mul(times)).min(200);
    Some(EventKind::PactBroken {
        by: me,
        with: other,
    })
}

/// Pacts that have run their term: renewed if both sides still want one,
/// otherwise they lapse.
pub fn expire_pacts(factions: &mut [Faction], w: &World, events: &mut Vec<EventKind>) {
    for f in 0..factions.len() {
        let due: Vec<u8> = factions[f]
            .pacts
            .iter()
            .filter(|p| usize::from(p.with) > f && p.until_day <= w.today)
            .map(|p| p.with)
            .collect();
        for other in due {
            events.push(renew_or_lapse(factions, f, other, w));
        }
    }
}

fn renew_or_lapse(factions: &mut [Faction], f: usize, other: u8, w: &World) -> EventKind {
    let o = usize::from(other);
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    let wants = |of: usize, with: u8| {
        let records = Records::of(factions, of, w);
        faction::pact_score(&records.outlook(&factions[of], of, w), with) >= w.tuning.pacts.accept
    };
    if wants(f, other) && wants(o, me) {
        let years = crate::galaxy::range(&mut factions[f].rng, w.tuning.pacts.years);
        let until = w.today + years * YEAR_DAYS;
        for (a, b) in [(f, other), (o, me)] {
            for p in factions[a].pacts.iter_mut().filter(|p| p.with == b) {
                p.until_day = until;
            }
        }
        EventKind::PactRenewed { a: me, b: other }
    } else {
        factions[f].pacts.retain(|p| p.with != other);
        factions[o].pacts.retain(|p| p.with != me);
        EventKind::PactLapsed { a: me, b: other }
    }
}

/// A declaration of war ends any pact between `f` and `other` (no grudge:
/// the war is the grudge).
pub fn cancel_pact(factions: &mut [Faction], f: usize, other: u8) {
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    factions[f].pacts.retain(|p| p.with != other);
    if let Some(o) = factions.get_mut(usize::from(other)) {
        o.pacts.retain(|p| p.with != me);
    }
}

/// Whether faction `o` accepts peace from `from`, on its own view.
#[must_use]
pub fn accepts_peace(factions: &[Faction], o: usize, from: u8, w: &World) -> bool {
    if o >= factions.len() {
        return false;
    }
    let records = Records::of(factions, o, w);
    sim_ai::war::accepts_peace(&records.outlook(&factions[o], o, w), from)
}

/// Faction `f`'s coalition move this decision (joining or leaving),
/// carried out, as an event.
pub fn coalition_move(factions: &mut [Faction], f: usize, w: &World) -> Option<EventKind> {
    let records = Records::of(factions, f, w);
    let choice = coalition::stance(&records.outlook(&factions[f], f, w))?;
    let member = u8::try_from(f).ok()?;
    match choice {
        Move::Join { against } => {
            factions[f].coalition = Some((against, w.today));
            Some(EventKind::CoalitionJoined { member, against })
        }
        Move::Leave => {
            let (against, since) = factions[f].coalition.take()?;
            factions[f].coalition_left = Some((against, w.today));
            Some(EventKind::CoalitionLeft {
                member,
                against,
                days: w.today.saturating_sub(since),
            })
        }
    }
}

/// Partners share everything they know (DESIGN.md §7b: maps and news are
/// shared automatically under pacts, and within a coalition).
pub fn share_beliefs(factions: &mut [Faction], today: u32) {
    for f in 0..factions.len() {
        let mut partners: Vec<usize> = factions[f]
            .pacts
            .iter()
            .map(|p| usize::from(p.with))
            .chain(Faction::allies(factions, f).into_iter().map(usize::from))
            .filter(|&o| o > f && o < factions.len())
            .collect();
        partners.sort_unstable();
        partners.dedup();
        for o in partners {
            let mine: Vec<_> = factions[f]
                .beliefs
                .worlds
                .iter()
                .flatten()
                .cloned()
                .collect();
            let theirs: Vec<_> = factions[o]
                .beliefs
                .worlds
                .iter()
                .flatten()
                .cloned()
                .collect();
            factions[o].beliefs.learn_all(&mine, today);
            factions[f].beliefs.learn_all(&theirs, today);
        }
    }
}

#[cfg(test)]
mod tests;
