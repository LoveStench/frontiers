//! Converts the player's view, quotes and trade events into Godot values
//! for the trade map and market screen. Holds no game rules.

use godot::prelude::*;
use sim_core::economy::player_view::{MemoryView, PlayerView};
use sim_core::economy::trading::TradeNote;
use sim_core::economy::view::{EconomyView, Quote};
use sim_core::event::EventKind;
use sim_core::host::TollView;

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn ints<T: Copy + Into<i64>>(v: &[T]) -> PackedInt64Array {
    v.iter().map(|x| (*x).into()).collect()
}

/// `{}` with no player, else `{trader, credits, capacity, held, hold,
/// docked, docked_world, land, flight_hours, from, to, depart, arrive, rest,
/// hours_to, charted, memory,
/// traffic, last_raid, pirates_seen}`.
/// - `docked` is the system and `docked_world` the planet, or -1 under way;
///   `from == to` while docked or flying between planets of one system.
/// - `land` is the planet under way to, or -1 (the last system's port).
/// - `flight_hours`: hours to fly between planets of one system.
/// - `hold`: `[{good, qty, paid}]`; `held` is their units together.
/// - `hours_to[s]`: hours to system `s` by the player's charts, -1 if none.
/// - `charted[s]`: 1 if charted.
/// - `memory`: see [`memory`]; `traffic`: see [`note`].
/// - `last_raid`: `{}` if never raided, else `{hour, system, taken:
///   [{good, qty}], paid}` (`paid`: what the player paid for what was taken).
/// - `pirates_seen`: `[{system, raided_day, until_day}]`, systems the player
///   remembers being raided leaving.
#[must_use]
pub fn player(e: &EconomyView) -> VarDictionary {
    let Some(p) = &e.player else {
        return VarDictionary::new();
    };
    let hold: VarArray = p
        .hold
        .iter()
        .map(|c| vdict! {"good" => i64::from(c.good), "qty" => i64::from(c.qty), "paid" => i64::from(c.paid)}.to_variant())
        .collect();
    let held: u32 = p.hold.iter().map(|c| c.qty).sum();
    let hours_to: PackedInt64Array = p
        .hours_to
        .iter()
        .map(|h| i64::try_from(*h).unwrap_or(-1))
        .collect();
    let charted: PackedInt64Array = p.charted.iter().map(|c| i64::from(*c)).collect();
    let memory: VarArray = p.memory.iter().map(|m| memory(m).to_variant()).collect();
    let traffic: VarArray = p.traffic.iter().map(|n| note(n).to_variant()).collect();
    let mut d = place(
        p,
        vdict! {
            "trader" => i64::from(p.trader),
            "credits" => to_i64(p.credits),
            "capacity" => i64::from(p.capacity),
            "held" => i64::from(held),
            "hold" => &hold.to_variant(),
            "hours_to" => &hours_to.to_variant(),
            "charted" => &charted.to_variant(),
            "memory" => &memory.to_variant(),
            "traffic" => &traffic.to_variant(),
        },
    );
    add_raids(p, &mut d);
    d
}

/// The player's last raid and the systems it remembers pirates at.
fn add_raids(p: &PlayerView, d: &mut VarDictionary) {
    let last = p.last_raid.as_ref().map_or_else(VarDictionary::new, |r| {
        let taken: VarArray = r
            .taken
            .iter()
            .map(|&(g, q)| vdict! {"good" => i64::from(g), "qty" => i64::from(q)}.to_variant())
            .collect();
        vdict! {
            "hour" => to_i64(r.hour),
            "system" => i64::from(r.system),
            "taken" => &taken.to_variant(),
            "paid" => to_i64(r.paid),
        }
    });
    let seen: VarArray = p
        .pirates_seen
        .iter()
        .map(|&(s, day, until)| {
            vdict! {
                "system" => i64::from(s),
                "raided_day" => i64::from(day),
                "until_day" => i64::from(until),
            }
            .to_variant()
        })
        .collect();
    d.set("last_raid", &last.to_variant());
    d.set("pirates_seen", &seen.to_variant());
}

fn place(p: &PlayerView, mut d: VarDictionary) -> VarDictionary {
    d.set("docked", p.docked.map_or(-1, i64::from));
    d.set("docked_world", p.docked_world.map_or(-1, i64::from));
    d.set("land", p.land.map_or(-1, i64::from));
    d.set("flight_hours", i64::from(p.flight_hours));
    d.set("from", i64::from(p.from));
    d.set("to", i64::from(p.to));
    d.set("depart", to_i64(p.depart));
    d.set("arrive", to_i64(p.arrive));
    d.set("rest", &ints(&p.rest).to_variant());
    d
}

/// `{world, system, day, age_days, trust_pct, prices, estimate, buys,
/// spare}`; per-good arrays in goods order, `buys` a bitset.
fn memory(m: &MemoryView) -> VarDictionary {
    vdict! {
        "world" => i64::from(m.world),
        "system" => i64::from(m.system),
        "day" => i64::from(m.day),
        "age_days" => i64::from(m.age_days),
        "trust_pct" => i64::from(m.trust_pct),
        "prices" => &ints(&m.prices).to_variant(),
        "estimate" => &ints(&m.estimate).to_variant(),
        "buys" => i64::from(m.buys),
        "spare" => &ints(&m.spare).to_variant(),
    }
}

/// `{hour, trader, world, good, qty, sold, price_before, price_after}`.
fn note(n: &TradeNote) -> VarDictionary {
    vdict! {
        "hour" => to_i64(n.hour),
        "trader" => i64::from(n.trader),
        "world" => i64::from(n.world),
        "good" => i64::from(n.good),
        "qty" => i64::from(n.qty),
        "sold" => n.sold,
        "price_before" => i64::from(n.price_before),
        "price_after" => i64::from(n.price_after),
    }
}

/// `{ok, total, price_after}` (`ok` false for an unknown world or good).
#[must_use]
pub fn quote(e: &EconomyView, world: i64, good: i64, qty: i64, sell: bool) -> VarDictionary {
    let q = (|| {
        let qty = u32::try_from(qty).ok()?;
        e.quote(
            usize::try_from(world).ok()?,
            usize::try_from(good).ok()?,
            qty,
            sell,
        )
    })();
    match q {
        Some(Quote { total, price_after }) => vdict! {
            "ok" => true, "total" => to_i64(total), "price_after" => i64::from(price_after),
        },
        None => vdict! {"ok" => false, "total" => 0, "price_after" => 0},
    }
}

/// `{}` with no demand, else `{clan, temper, system, toll, value, refusals,
/// refusals_max, raid_pct, take_pct, in_cargo}`.
#[must_use]
pub fn toll(t: Option<&TollView>) -> VarDictionary {
    let Some(t) = t else {
        return VarDictionary::new();
    };
    vdict! {
        "clan" => &GString::from(t.clan.as_str()).to_variant(),
        "temper" => &GString::from(t.temper.as_str()).to_variant(),
        "system" => i64::from(t.system),
        "toll" => to_i64(t.toll),
        "value" => to_i64(t.value),
        "refusals" => i64::from(t.refusals),
        "refusals_max" => i64::from(t.refusals_max),
        "raid_pct" => i64::from(t.raid_pct),
        "take_pct" => i64::from(t.take_pct),
        "in_cargo" => t.in_cargo,
    }
}

/// Fills a trade event's fields; false if `kind` is not a trade event.
/// `traded`: `trader, world, good, qty, sold`; `departed`: `trader, from,
/// to`; `arrived`: `trader, system`; `raided` (pirates raided a trader
/// leaving `system`): `trader, system`; `toll_demanded`, `toll_paid` and
/// `toll_refused`: `trader`.
pub fn trade_event(kind: &EventKind, dict: &mut VarDictionary) -> bool {
    match *kind {
        EventKind::Traded {
            trader,
            world,
            good,
            qty,
            sold,
        } => {
            dict.set("kind", "traded");
            dict.set("trader", i64::from(trader));
            dict.set("world", i64::from(world));
            dict.set("good", i64::from(good));
            dict.set("qty", i64::from(qty));
            dict.set("sold", sold);
        }
        EventKind::Departed { trader, from, to } => {
            dict.set("kind", "departed");
            dict.set("trader", i64::from(trader));
            dict.set("from", i64::from(from));
            dict.set("to", i64::from(to));
        }
        EventKind::Arrived { trader, system } => {
            dict.set("kind", "arrived");
            dict.set("trader", i64::from(trader));
            dict.set("system", i64::from(system));
        }
        EventKind::TraderRaided { trader, system, .. } => {
            dict.set("kind", "raided");
            dict.set("trader", i64::from(trader));
            dict.set("system", i64::from(system));
        }
        EventKind::TollDemanded { trader, .. } => toll_event("toll_demanded", trader, dict),
        EventKind::TollPaid { trader, .. } => toll_event("toll_paid", trader, dict),
        EventKind::TollRefused { trader, .. } => toll_event("toll_refused", trader, dict),
        _ => return false,
    }
    true
}

fn toll_event(kind: &str, trader: u32, dict: &mut VarDictionary) {
    dict.set("kind", kind);
    dict.set("trader", i64::from(trader));
}
