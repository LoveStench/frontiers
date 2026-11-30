//! The navy step (DESIGN.md §7b fleets): on its decision day each faction
//! may lay down a ship at its shipyard, and stations its fleets, both
//! decided in `sim_ai::navy` from its own records and beliefs. A faction
//! with manpower builds cheap and big; one still mobilising (restraint)
//! leaves its fleets where they are.

use sim_ai::navy::{self, NavyOutlook};

use super::Faction;
use super::politics::{Records, World};
use crate::fleets::Military;

/// Days a raid report counts when deciding where to hunt pirates.
const RAID_NEWS_DAYS: u32 = 90;

/// Each faction whose decision day it is orders ships and stations fleets.
pub fn navy_day(factions: &[Faction], military: &mut Military, w: &World) {
    let every = w.tuning.decide_every_days.max(1);
    for f in 0..factions.len() {
        if w.today % every != u32::try_from(f).unwrap_or(0) % every
            || factions[f].fate.fallen.is_some()
        {
            continue;
        }
        let records = Records::of(factions, f, w);
        let o = records.outlook(&factions[f], f, w);
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        if let Some(class) = navy::build_order(&navy_outlook(&factions[f], me, military, &o, w))
            && let Some(world) = shipyard(&factions[f], me, w)
        {
            military.order(me, world, (class, goods_pct(&factions[f])));
        }
        if factions[f].temper.mobilising(w.today) {
            continue;
        }
        let mut stations = sim_ai::war::stations(&o, military.fleets_of(me).count());
        let raids = factions[f]
            .beliefs
            .raided_since(w.today.saturating_sub(RAID_NEWS_DAYS));
        let hunt = navy::HuntOutlook {
            havens: &factions[f].beliefs.havens,
            raids: &raids,
        };
        // At peace, the strongest fleet hunts pirates.
        if let (Some(first), Some(target)) = (stations.first_mut(), navy::hunt(&o, &hunt)) {
            *first = target;
        }
        station(military, (me, factions[f].hub), &stations);
    }
}

/// % of a class's build goods faction `faction`'s yards need.
fn goods_pct(faction: &Faction) -> u32 {
    faction.traits.manpower.map_or(100, |m| m.goods_pct)
}

/// What faction `me` weighs about its navy.
fn navy_outlook(
    faction: &Faction,
    me: u8,
    military: &Military,
    o: &sim_ai::faction::Outlook,
    w: &World,
) -> NavyOutlook {
    let pct = u64::from(goods_pct(faction));
    let classes: Vec<(u32, u64)> = (0..military.classes.len())
        .map(|i| {
            let class = u16::try_from(i).unwrap_or(0);
            (
                military.classes[i].strength,
                military.base_cost(class, w.economy.bases()) * pct / 100,
            )
        })
        .collect();
    let on_order: Vec<u16> = military
        .yards
        .iter()
        .filter(|y| y.owner == me)
        .map(|y| y.class)
        .collect();
    let ships: usize =
        military.fleets_of(me).map(|f| f.ships.len()).sum::<usize>() + on_order.len();
    let t = &military.tuning;
    let extra = faction.traits.manpower.map_or(0, |m| m.extra_ships);
    let cap = usize::try_from(t.fleets_max * (t.ships_max + extra)).unwrap_or(0);
    NavyOutlook {
        navy: faction.navy,
        strength: military.strength_of(me),
        building: on_order
            .iter()
            .map(|&c| military.classes[usize::from(c)].strength)
            .sum(),
        held: u32::try_from(o.held.iter().filter(|&&h| h).count()).unwrap_or(0),
        threat: threat(o),
        treasury: faction.treasury,
        reserve: o.reserve,
        classes,
        room: u32::try_from(cap.saturating_sub(ships)).unwrap_or(0),
        hungry: military.fleets_of(me).any(|f| f.hungry_days > 0),
        cheapest: faction.traits.manpower.is_some(),
    }
}

/// Believed strength of the enemies a faction is at war with.
fn threat(o: &sim_ai::faction::Outlook) -> u32 {
    let forces = sim_ai::war::believed_forces(o);
    o.wars
        .iter()
        .map(|&(e, _)| forces.get(usize::from(e)).copied().unwrap_or(0))
        .sum()
}

/// Faction `me`'s shipyard: its most populous world in its hub system, or
/// anywhere if it holds none there.
fn shipyard(faction: &Faction, me: u8, w: &World) -> Option<u16> {
    shipyard_of(faction, me, w.economy, w.control)
}

/// As `shipyard`, from the economy and who controls what.
#[must_use]
pub fn shipyard_of(
    faction: &Faction,
    me: u8,
    economy: &crate::economy::Economy,
    control: &[u8],
) -> Option<u16> {
    let w = (economy, control);
    let systems = w.0.world_systems();
    let held = |x: usize| w.1[x] == me;
    let people = |x: usize| w.0.worlds[x].people;
    let in_hub = (0..w.1.len())
        .filter(|&x| held(x) && systems[x] == faction.hub)
        .max_by_key(|&x| people(x));
    in_hub
        .or_else(|| {
            (0..w.1.len())
                .filter(|&x| held(x))
                .max_by_key(|&x| people(x))
        })
        .and_then(|x| u16::try_from(x).ok())
}

/// Gives faction `me`'s fleets (strongest first) their stations.
fn station(military: &mut Military, (me, hub): (u8, u16), stations: &[u16]) {
    let classes = military.classes.clone();
    // A hungry fleet goes home to resupply; the rest take the stations.
    for f in &mut military.fleets {
        if f.owner == me && f.hungry_days > 0 {
            f.station = hub;
        }
    }
    let mut mine: Vec<(u32, usize)> = (0..military.fleets.len())
        .filter(|&i| military.fleets[i].owner == me && military.fleets[i].hungry_days == 0)
        .map(|i| (military.fleets[i].strength(&classes), i))
        .collect();
    mine.sort_unstable_by_key(|&(s, i)| (std::cmp::Reverse(s), i));
    for ((_, i), &system) in mine.iter().zip(stations) {
        military.fleets[*i].station = system;
    }
}
