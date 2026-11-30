//! Battles (DESIGN.md §7b; Draft 52): when fleets of two factions at war
//! are in the same system, their ships fight as pairings of ordinary Stage
//! 3 duels in abstract mode. Each round pairs the strongest remaining ship
//! of each side, then the next, and so on; ships left over wait for the
//! next round, so the side with more ships feeds fresh ones against
//! damaged winners. A beaten ship (hull down to 30% or no crew) is lost.
//! A round of nothing but draws ends the battle; a battle in which no ship
//! was lost is a stalemate, and the weaker side withdraws (it is not a
//! headline).

use std::collections::BTreeSet;

use sim_data::factions::WarTuning;
use sim_data::scenario::Controller;

use super::Wars;
use crate::bubble::Bubble;
use crate::combat::{Combat, Outcome};
use crate::event::EventKind;
use crate::fleets::{FleetShip, Military};

/// Seconds a duel may last before it is a draw (as in Stage 3).
const DUEL_LIMIT_S: u32 = 900;
/// Rounds of duels a battle may fight in one hour.
pub(crate) const ROUNDS: usize = 12;
/// Keeps clashes' random streams apart from the wars' (never change).
const CLASH_SEED: u64 = 0x5069_7261_7465_7321;
/// Range the duels open at, m.
const RANGE_M: f64 = 4000.0;

/// One side's ships in a battle, each with the fleet it came from.
type Side = Vec<(usize, FleetShip)>;

/// Fights every battle due this hour. Returns the sides that withdraw
/// after a stalemate, as (owner, system).
pub fn battles(
    m: &mut Military,
    wars: &mut Wars,
    t: &WarTuning,
    seed: u64,
    events: &mut Vec<EventKind>,
) -> Vec<(u8, u16)> {
    let mut withdraw = Vec::new();
    if wars.wars.is_empty() {
        return withdraw;
    }
    let systems: BTreeSet<u16> = m.fleets.iter().filter_map(|f| f.system()).collect();
    for system in systems {
        let owners: BTreeSet<u8> = m
            .fleets
            .iter()
            .filter(|f| f.system() == Some(system))
            .map(|f| f.owner)
            .collect();
        let owners: Vec<u8> = owners.into_iter().collect();
        for (i, &a) in owners.iter().enumerate() {
            for &b in &owners[i + 1..] {
                if wars.at_war(a, b)
                    && let Some(loser) = fight(m, wars, (a, b, system), (t, seed), events)
                {
                    withdraw.push((loser, system));
                }
            }
        }
    }
    m.fleets.retain(|f| !f.ships.is_empty());
    withdraw
}

/// One battle between `a` and `b` in `system`. Returns the side that
/// withdraws after a stalemate (the weaker; `b` on a tie).
fn fight(
    m: &mut Military,
    wars: &mut Wars,
    (a, b, system): (u8, u8, u16),
    (t, seed): (&WarTuning, u64),
    events: &mut Vec<EventKind>,
) -> Option<u8> {
    let mut side_a = take(m, a, system);
    let mut side_b = take(m, b, system);
    if side_a.is_empty() || side_b.is_empty() {
        put_back(m, side_a);
        put_back(m, side_b);
        return None;
    }
    let strengths: Vec<u32> = m.classes.iter().map(|c| c.strength).collect();
    let mut lost: [Vec<u16>; 2] = [Vec::new(), Vec::new()];
    rounds(
        &mut side_a,
        &mut side_b,
        &strengths,
        (&mut wars.duels, seed),
        &mut lost,
        ROUNDS,
    );
    if lost[0].is_empty() && lost[1].is_empty() {
        let power = |side: &Side| {
            side.iter()
                .map(|s| strengths[usize::from(s.1.class)])
                .sum::<u32>()
        };
        let weaker = if power(&side_a) < power(&side_b) {
            a
        } else {
            b
        };
        put_back(m, side_a);
        put_back(m, side_b);
        return Some(weaker);
    }
    put_back(m, side_a);
    put_back(m, side_b);
    record(wars, (a, b, system), &lost, t, events);
    None
}

/// Logs a battle's losses and lets them weigh on each side.
fn record(
    wars: &mut Wars,
    (a, b, system): (u8, u8, u16),
    lost: &[Vec<u16>; 2],
    t: &WarTuning,
    events: &mut Vec<EventKind>,
) {
    for (owner, classes) in [(a, &lost[0]), (b, &lost[1])] {
        for &class in classes {
            events.push(EventKind::ShipLost {
                owner,
                class,
                starved: false,
            });
        }
        wars.losses(owner, u32::try_from(classes.len()).unwrap_or(0), t);
    }
    events.push(EventKind::BattleFought {
        system,
        a,
        b,
        lost_a: u8::try_from(lost[0].len()).unwrap_or(u8::MAX),
        lost_b: u8::try_from(lost[1].len()).unwrap_or(u8::MAX),
    });
}

/// Up to `most` rounds of duels, until one side is gone or a round decides nothing.
fn rounds(
    side_a: &mut Side,
    side_b: &mut Side,
    strengths: &[u32],
    (duels, seed): (&mut u64, u64),
    lost: &mut [Vec<u16>; 2],
    most: usize,
) {
    for _ in 0..most {
        if side_a.is_empty()
            || side_b.is_empty()
            || !round(side_a, side_b, strengths, (duels, seed), lost)
        {
            break;
        }
    }
}

/// One round of paired duels; beaten ships are removed and their classes
/// added to `lost`. Returns whether any ship was lost.
fn round(
    side_a: &mut Side,
    side_b: &mut Side,
    strengths: &[u32],
    (duels, seed): (&mut u64, u64),
    lost: &mut [Vec<u16>; 2],
) -> bool {
    let strength =
        |s: &(usize, FleetShip)| strengths.get(usize::from(s.1.class)).copied().unwrap_or(0);
    side_a.sort_by_key(|s| std::cmp::Reverse(strength(s)));
    side_b.sort_by_key(|s| std::cmp::Reverse(strength(s)));
    let pairs = side_a.len().min(side_b.len());
    let mut beaten = [Vec::new(), Vec::new()];
    for k in 0..pairs {
        *duels += 1;
        match duel(&mut side_a[k].1, &mut side_b[k].1, seed, *duels) {
            Some(Outcome::Won(0)) => beaten[1].push(k),
            Some(Outcome::Won(_)) => beaten[0].push(k),
            _ => {}
        }
    }
    let any = !beaten[0].is_empty() || !beaten[1].is_empty();
    for (side, (gone, record)) in [side_a, side_b]
        .into_iter()
        .zip(beaten.iter().zip(lost.iter_mut()))
    {
        for &k in gone.iter().rev() {
            record.push(side.remove(k).1.class);
        }
    }
    any
}

/// Two groups of ships fight, as in a battle: up to `most` rounds of paired
/// duels until one side is gone or a round decides nothing. Beaten ships are
/// removed; returns how many each side lost. (Pirates fight this way too;
/// `duels` counts the caller's own duels, kept apart from the wars' by a
/// stream of its own.)
pub(crate) fn clash(
    a: &mut Vec<FleetShip>,
    b: &mut Vec<FleetShip>,
    m: &Military,
    (duels, seed): (&mut u64, u64),
    most: usize,
) -> [usize; 2] {
    let strengths: Vec<u32> = m.classes.iter().map(|c| c.strength).collect();
    let mut left: Side = a.drain(..).map(|s| (0, s)).collect();
    let mut right: Side = b.drain(..).map(|s| (0, s)).collect();
    let mut lost: [Vec<u16>; 2] = [Vec::new(), Vec::new()];
    rounds(
        &mut left,
        &mut right,
        &strengths,
        (duels, seed ^ CLASH_SEED),
        &mut lost,
        most,
    );
    a.extend(left.into_iter().map(|s| s.1));
    b.extend(right.into_iter().map(|s| s.1));
    [lost[0].len(), lost[1].len()]
}

/// An abstract duel between two ships, stepped a second at a time until
/// one is beaten or the time limit; both ships keep their damage.
fn duel(a: &mut FleetShip, b: &mut FleetShip, seed: u64, stream: u64) -> Option<Outcome> {
    let ships = vec![a.ship.clone(), b.ship.clone()];
    let bots = [Controller::BotAggressive, Controller::BotAggressive];
    let combat = Combat::new(&ships, bots, RANGE_M, seed, stream);
    let mut bubble = Bubble::new(ships, Some(combat));
    let mut scratch = Vec::new();
    bubble.set_abstract(true, &mut scratch);
    for _ in 0..DUEL_LIMIT_S {
        if bubble.combat.as_ref().is_some_and(|c| c.outcome.is_some()) {
            break;
        }
        bubble.step(1.0, &mut scratch);
        scratch.clear();
    }
    let outcome = bubble.combat.as_ref().and_then(|c| c.outcome);
    let mut ships = bubble.ships;
    if let (Some(sb), Some(sa)) = (ships.pop(), ships.pop()) {
        b.ship = sb;
        a.ship = sa;
    }
    outcome
}

/// Takes every ship of `owner`'s fleets in `system` out of their fleets.
fn take(m: &mut Military, owner: u8, system: u16) -> Side {
    let mut out = Vec::new();
    for (i, f) in m.fleets.iter_mut().enumerate() {
        if f.owner == owner && f.system() == Some(system) {
            out.extend(f.ships.drain(..).map(|s| (i, s)));
        }
    }
    out
}

/// Returns survivors to the fleets they came from.
fn put_back(m: &mut Military, side: Side) {
    for (i, s) in side {
        m.fleets[i].ships.push(s);
    }
}
