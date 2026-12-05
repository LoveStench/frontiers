//! What the player's screens show of their own trader (DESIGN.md §5b-4):
//! hold, position, charts, and their remembered markets with age, trust and
//! the planner's own on-arrival estimate. Live prices come from the market
//! views, and the UI shows them only for the system the player is docked at.

use super::Economy;
use super::chart::charted_hours;
use super::orders::NO_WORLD;
use super::trader::{self, Place, RaidNote, Sighting, Trader};
use super::trading::TradeNote;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LotView {
    pub good: u8,
    pub qty: u32,
    /// Average credits paid per unit.
    pub paid: u32,
}

/// One remembered market.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryView {
    pub world: u16,
    pub system: u16,
    pub day: u32,
    pub age_days: u32,
    pub trust_pct: u32,
    /// Price of each good when seen.
    pub prices: Vec<u32>,
    /// Price expected on arrival from where the player is now (the same rule
    /// NPC traders plan with); the price when seen if there is no route.
    pub estimate: Vec<u32>,
    /// Goods it was buying, as a bitset.
    pub buys: u32,
    /// Units it had spare to sell of each good.
    pub spare: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerView {
    pub trader: u32,
    pub credits: u64,
    pub capacity: u32,
    pub hold: Vec<LotView>,
    /// The system docked at, if docked, and the planet.
    pub docked: Option<u16>,
    pub docked_world: Option<u16>,
    /// The lane under way (`from == to` while docked) and the hours.
    pub from: u16,
    pub to: u16,
    pub depart: u64,
    pub arrive: u64,
    /// Systems still to come after `to`, and the planet to arrive at (none:
    /// the last system's port).
    pub rest: Vec<u16>,
    pub land: Option<u16>,
    /// Hours to fly between planets of one system.
    pub flight_hours: u32,
    /// Hours from where the player is (or next docks) to each system by
    /// their charts (`u64::MAX`: no route).
    pub hours_to: Vec<u64>,
    pub charted: Vec<bool>,
    pub memory: Vec<MemoryView>,
    /// Recent trades at the docked system (empty under way), oldest first.
    pub traffic: Vec<TradeNote>,
    /// The last time pirates raided it, if any.
    pub last_raid: Option<RaidNote>,
    /// Systems it remembers pirates at (raided leaving them):
    /// (system, day raided, day it stops remembering).
    pub pirates_seen: Vec<(u16, u32, u32)>,
}

impl PlayerView {
    #[must_use]
    pub fn of(e: &Economy, i: usize) -> Self {
        let t = &e.traders[i];
        let (docked, from, to, depart, arrive, rest) = place_parts(&t.place);
        let (docked_world, land) = planets(&t.place);
        let hours_to = charted_hours(&t.chart, &e.lanes, to);
        let memory = t
            .memory
            .iter()
            .map(|s| memory_view(e, s, &hours_to))
            .collect();
        Self {
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            credits: t.credits,
            capacity: e.capacity(i),
            hold: lots(t),
            docked,
            docked_world,
            from,
            to,
            depart,
            arrive,
            rest,
            land,
            flight_hours: e.trading.flight_hours,
            hours_to,
            charted: (0..e.lanes.len())
                .map(|s| t.chart.contains(u16::try_from(s).unwrap_or(u16::MAX)))
                .collect(),
            memory,
            traffic: docked.map_or_else(Vec::new, |s| e.recent[usize::from(s)].clone()),
            last_raid: t.last_raid.clone(),
            pirates_seen: t
                .avoid
                .iter()
                .filter(|&&(_, until)| until > e.day)
                .map(|&(s, until)| (s, until.saturating_sub(e.raid_memory_days), until))
                .collect(),
        }
    }
}

/// (the planet docked at, the planet under way to), if any.
fn planets(place: &Place) -> (Option<u16>, Option<u16>) {
    match place {
        Place::Docked { world, .. } => (Some(*world), None),
        Place::Travelling { land, .. } => (None, Some(*land).filter(|w| *w != NO_WORLD)),
        Place::Lost { .. } => (None, None),
    }
}

type PlaceParts = (Option<u16>, u16, u16, u64, u64, Vec<u16>);

/// (docked at, from, to, depart, arrive, rest) for either kind of place.
fn place_parts(place: &Place) -> PlaceParts {
    match place {
        Place::Docked { system, .. } => (Some(*system), *system, *system, 0, 0, Vec::new()),
        Place::Lost { system, .. } => (None, *system, *system, 0, 0, Vec::new()),
        Place::Travelling {
            from,
            to,
            depart,
            arrive,
            rest,
            ..
        } => (None, *from, *to, *depart, *arrive, rest.clone()),
    }
}

fn lots(t: &Trader) -> Vec<LotView> {
    t.hold
        .iter()
        .map(|c| LotView {
            good: c.good,
            qty: c.qty,
            paid: c.paid,
        })
        .collect()
}

fn memory_view(e: &Economy, s: &Sighting, hours_to: &[u64]) -> MemoryView {
    let age_days = e.day.saturating_sub(s.day);
    let hours = hours_to
        .get(usize::from(s.system))
        .copied()
        .unwrap_or(u64::MAX);
    let cover = u64::from(e.market.cover_days);
    let goods = s.stock.len();
    let prices: Vec<u32> = (0..goods)
        .map(|g| trader::price_at(s, g, u64::from(s.stock[g]), &e.bases, &e.market))
        .collect();
    let estimate = if hours == u64::MAX {
        prices.clone()
    } else {
        let days = u64::from(age_days) + hours / 24;
        (0..goods)
            .map(|g| {
                let left = trader::expected_left(s, g, days, cover);
                trader::price_at(s, g, left, &e.bases, &e.market)
            })
            .collect()
    };
    MemoryView {
        world: s.world,
        system: s.system,
        day: s.day,
        age_days,
        trust_pct: trader::trust_pct(age_days, e.trading.stale_pct_per_day),
        prices,
        estimate,
        buys: (0..goods)
            .filter(|&g| s.target[g] > 0)
            .fold(0, |b, g| b | 1 << g),
        spare: (0..goods)
            .map(|g| s.stock[g].saturating_sub(s.target[g]))
            .collect(),
    }
}

#[cfg(test)]
mod tests;
