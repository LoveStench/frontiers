//! Contracts a crew takes and how it works them (DESIGN.md §6b), decided
//! from the boards it can see and its own memory only (§16 item 3). A
//! contract is taken when it pays more per trip hour than the best trade
//! run the crew knows of; a smuggling job only by a crew not too principled
//! for it, priced for the chance of being caught.

use sim_beliefs::contract::{Job, Offer, Task};
use sim_beliefs::observe::{Cargo, Sighting, price_at};
use sim_beliefs::routes::NO_ROUTE;

use crate::trader::{Outlook, Plan};

/// What a crew knows about itself, for contracts.
#[derive(Debug, Clone, Copy)]
pub struct Crew<'a> {
    pub credits: u64,
    pub hold: &'a [Cargo],
    /// Units its hold has room for still.
    pub room: u32,
    /// Goods it may carry, as a bitset (bulk freighters: common only).
    pub carries: u32,
    /// Its principled (+) or mercenary (-) alignment.
    pub principled: i32,
    pub memory: &'a [Sighting],
    /// Systems it steers clear of until a day.
    pub avoid: &'a [(u16, u32)],
}

/// The public rules a crew weighs contracts by.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// A crew more principled than this will not smuggle.
    pub principled_max: i32,
    /// Chance (%) of being caught smuggling where the holder has a fleet,
    /// and where it has none.
    pub caught_pct: u32,
    pub caught_unpatrolled_pct: u32,
}

/// Where a crew can get a cargo: the planet, its system, the cost and
/// the hours before it has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Source {
    world: u16,
    system: u16,
    cost: u64,
    hours: u64,
}

/// What taking the best of `offers` (posted at planets of this system)
/// means doing now, if one pays more per hour than `trade` (the best trade
/// run's score): take it here, or fly to the planet that posted it.
#[must_use]
pub fn pick(c: &Crew, offers: &[Offer], o: &Outlook, rules: &Rules, trade: u64) -> Option<Plan> {
    let mut best: Option<(u64, &Offer)> = None;
    for offer in offers {
        let Some(score) = appraise(c, offer, o, rules) else {
            continue;
        };
        if score > trade && best.is_none_or(|(b, _)| score > b) {
            best = Some((score, offer));
        }
    }
    let (_, offer) = best?;
    Some(if offer.at == o.at {
        Plan::Take { contract: offer.id }
    } else {
        Plan::Fetch {
            world: offer.at,
            system: o.here,
        }
    })
}

/// What `offer` is expected to make per trip hour (hundredths of a
/// credit), if the crew can do it in time and afford it.
fn appraise(c: &Crew, offer: &Offer, o: &Outlook, rules: &Rules) -> Option<u64> {
    if offer.bond > c.credits {
        return None;
    }
    let to_post = if offer.at == o.at { 0 } else { planet_trip(o) };
    let (value, hours) = match offer.task {
        Task::Deliver {
            good,
            qty,
            to,
            to_system,
        } => deliver_value(c, offer, (good, qty, to, to_system), o)?,
        Task::Smuggle {
            good,
            qty,
            to,
            to_system,
        } => smuggle_value(c, offer, (good, qty, to, to_system), o, rules)?,
        Task::Scout { system, .. } | Task::Rescue { system, .. } => {
            let hours = trip(o, o.here, system)? + trip(o, system, offer.at_system)?;
            (u128::from(offer.reward) * 100, hours)
        }
    };
    let hours = hours + to_post;
    let days = u32::try_from(hours.div_ceil(24)).unwrap_or(u32::MAX);
    if o.day.saturating_add(days) > offer.deadline {
        return None;
    }
    u64::try_from(value / u128::from(hours.max(1))).ok()
}

/// A delivery's value (the reward and the sale, less what the goods it
/// still needs cost) and hours.
fn deliver_value(
    c: &Crew,
    offer: &Offer,
    (good, qty, to, to_system): (u8, u32, u16, u16),
    o: &Outlook,
) -> Option<(u128, u64)> {
    let (cost, hours) = get_cargo(c, (good, qty), offer.bond, o)?;
    let from = source_system(c, (good, qty), o);
    let hours = hours + trip(o, from, to_system)?;
    let sale = u128::from(sale_price(c, (good, to, to_system), o)) * u128::from(qty);
    let value = (u128::from(offer.reward) + sale).saturating_sub(u128::from(cost));
    Some((value * 100, hours))
}

/// A smuggling job's value (the reward if not caught, less the goods'
/// cost and what being caught loses) and hours, home again included.
fn smuggle_value(
    c: &Crew,
    offer: &Offer,
    (good, qty, to, to_system): (u8, u32, u16, u16),
    o: &Outlook,
    rules: &Rules,
) -> Option<(u128, u64)> {
    if c.principled > rules.principled_max {
        return None;
    }
    let (cost, hours) = get_cargo(c, (good, qty), offer.bond, o)?;
    let from = source_system(c, (good, qty), o);
    let hours = hours + trip(o, from, to_system)? + trip(o, to_system, offer.at_system)?;
    let caught = u128::from(caught_pct(c, to, rules));
    let win = u128::from(offer.reward) * (100 - caught);
    let lose = (u128::from(cost) * 100 + u128::from(offer.bond) * caught).min(win);
    Some((win - lose, hours))
}

/// The chance (%) of being caught at world `to`: high if it was last
/// seen with any fleet in its system (or never seen).
fn caught_pct(c: &Crew, to: u16, rules: &Rules) -> u32 {
    let seen = c.memory.iter().find(|s| s.world == to);
    match seen {
        Some(s) if s.forces.iter().all(|f| *f == 0) => rules.caught_unpatrolled_pct,
        _ => rules.caught_pct,
    }
    .min(100)
}

/// What getting `qty` of `good` aboard costs and the hours it takes: none
/// if already aboard; else the best source it knows of, if it has room
/// and the credits (keeping back the bond).
fn get_cargo(c: &Crew, (good, qty): (u8, u32), bond: u64, o: &Outlook) -> Option<(u64, u64)> {
    if c.carries >> good & 1 == 0 {
        return None;
    }
    let need = qty.saturating_sub(held(c, good));
    if need == 0 {
        return Some((0, 0));
    }
    if need > c.room {
        return None;
    }
    let s = source(c, (good, need), o)?;
    (s.cost.saturating_add(bond) <= c.credits).then_some((s.cost, s.hours))
}

/// The system a cargo run sets out from towards its destination.
fn source_system(c: &Crew, (good, qty): (u8, u32), o: &Outlook) -> u16 {
    let need = qty.saturating_sub(held(c, good));
    if need == 0 {
        return o.here;
    }
    source(c, (good, need), o).map_or(o.here, |s| s.system)
}

/// Units of `good` aboard.
fn held(c: &Crew, good: u8) -> u32 {
    c.hold
        .iter()
        .filter(|l| l.good == good)
        .map(|l| l.qty)
        .sum()
}

/// The quickest place it knows of to buy `need` of `good`: a planet of
/// this system with that much spare, else a remembered market elsewhere.
fn source(c: &Crew, (good, need): (u8, u32), o: &Outlook) -> Option<Source> {
    let g = usize::from(good);
    let local = o
        .local
        .iter()
        .filter(|m| m.for_sale(g) >= u64::from(need))
        .map(|m| Source {
            world: m.world,
            system: o.here,
            cost: u64::from(m.prices[g]) * u64::from(need),
            hours: if m.world == o.at { 0 } else { planet_trip(o) },
        })
        .min_by_key(|s| (s.hours, s.cost));
    local.or_else(|| remembered_source(c, (good, need), o))
}

/// The nearest remembered market elsewhere that had `need` of `good` spare.
fn remembered_source(c: &Crew, (good, need): (u8, u32), o: &Outlook) -> Option<Source> {
    let g = usize::from(good);
    let avoided = |s: &Sighting| c.avoid.iter().any(|&(a, u)| a == s.system && u > o.day);
    c.memory
        .iter()
        .filter(|s| s.system != o.here && !avoided(s))
        .filter(|s| s.stock[g].saturating_sub(s.target[g]) >= need)
        .filter_map(|s| {
            let price = price_at(s, g, u64::from(s.stock[g]), o.bases, o.market);
            Some(Source {
                world: s.world,
                system: s.system,
                cost: u64::from(price) * u64::from(need),
                hours: trip(o, o.here, s.system)?,
            })
        })
        .min_by_key(|s| (s.hours, s.cost))
}

/// What world `to` is expected to pay for `good`: live if it is in this
/// system, else as last seen, else the base price.
fn sale_price(c: &Crew, (good, to, to_system): (u8, u16, u16), o: &Outlook) -> u32 {
    let g = usize::from(good);
    if to_system == o.here
        && let Some(m) = o.local.iter().find(|m| m.world == to)
    {
        return m.prices[g];
    }
    match c.memory.iter().find(|s| s.world == to) {
        Some(s) => price_at(s, g, u64::from(s.stock[g]), o.bases, o.market),
        None => o.bases.get(g).copied().unwrap_or(0),
    }
}

/// Hours from system `a` to docking in system `b` (a flight between
/// planets if they are the same), if there is a route.
fn trip(o: &Outlook, a: u16, b: u16) -> Option<u64> {
    if a == b {
        return Some(planet_trip(o));
    }
    let hours = o.routes.hours(a, b);
    (hours != NO_ROUTE).then(|| u64::from(hours) + u64::from(o.tuning.dock_hours.max(1)))
}

/// Hours to fly to another planet of this system and dock there.
fn planet_trip(o: &Outlook) -> u64 {
    u64::from(o.tuning.flight_hours.max(1)) + u64::from(o.tuning.dock_hours)
}

/// What a crew working `job` does next.
#[must_use]
pub fn next_step(c: &Crew, job: &Job, o: &Outlook) -> Plan {
    let offer = &job.offer;
    if job.homeward {
        return go_to(o, offer.at, offer.at_system);
    }
    match offer.task {
        Task::Scout { system, world } | Task::Rescue { system, world } => {
            if o.here == system {
                Plan::Wait
            } else {
                go_to(o, world, system)
            }
        }
        Task::Deliver {
            good,
            qty,
            to,
            to_system,
        }
        | Task::Smuggle {
            good,
            qty,
            to,
            to_system,
        } => cargo_step(c, (good, qty), (to, to_system), o),
    }
}

/// Head for planet `world` of `system`, or wait if there already.
fn go_to(o: &Outlook, world: u16, system: u16) -> Plan {
    if o.at == world {
        Plan::Wait
    } else {
        Plan::Fetch { world, system }
    }
}

/// The next step of a cargo job: carry it if aboard, else buy or fetch it.
fn cargo_step(c: &Crew, (good, qty): (u8, u32), (to, to_system): (u16, u16), o: &Outlook) -> Plan {
    let need = qty.saturating_sub(held(c, good));
    if need == 0 {
        if o.at == to {
            return Plan::Wait;
        }
        return Plan::Carry {
            sell_at: to,
            system: to_system,
        };
    }
    match source(c, (good, need), o) {
        Some(s) if s.world == o.at => Plan::Buy {
            world: o.at,
            good,
            qty: need,
            sell_at: to,
            system: to_system,
        },
        Some(s) => Plan::Fetch {
            world: s.world,
            system: s.system,
        },
        None => Plan::Wait,
    }
}

#[cfg(test)]
mod tests;
