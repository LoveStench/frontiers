//! The contracts a faction posts at its hub (DESIGN.md §6b), chosen from
//! its beliefs only (§16 item 3): big deliveries to its own worlds it has
//! heard are short, scouting of the place it knows least about, and
//! smuggling of goods a rival bans into that rival's worlds.

use sim_beliefs::belief::Beliefs;
use sim_beliefs::observe::Sighting;
use sim_beliefs::routes::{NO_ROUTE, Routes};

/// What a faction knows when choosing contracts to post.
#[derive(Debug, Clone, Copy)]
pub struct Poster<'a> {
    /// Its index.
    pub me: u8,
    /// The system its hub is in.
    pub hub: u16,
    pub beliefs: &'a Beliefs,
    /// How it feels about each faction, by index.
    pub affinity: &'a [i32],
    /// Goods each faction bans (a bitset by good), by index (public law).
    pub banned: &'a [u32],
    /// Influence that holds a world (the public rule).
    pub control: u32,
    pub routes: &'a Routes,
    /// Each world's system (public geography).
    pub world_system: &'a [u16],
    pub day: u32,
}

impl Poster<'_> {
    /// The faction it believes holds the world seen in `s`, if any.
    fn holder(&self, s: &Sighting) -> Option<u8> {
        let k = s
            .influence
            .iter()
            .position(|&i| u32::from(i) >= self.control)?;
        u8::try_from(k).ok()
    }

    /// Hours from its hub to world `w`'s system (`NO_ROUTE` if none).
    fn distance(&self, w: u16) -> u32 {
        let system = self.world_system.get(usize::from(w)).copied();
        system.map_or(NO_ROUTE, |s| self.routes.hours(self.hub, s))
    }
}

/// A world it believes it holds, outside its hub system, that it last
/// heard was short of a good, with the units it lacked as last seen:
/// (world, good, units). The nearest first; `skip` leaves out ones
/// already posted for.
#[must_use]
pub fn big_delivery(p: &Poster, skip: &dyn Fn(u16, u8) -> bool) -> Option<(u16, u8, u32)> {
    let mut seen: Vec<(u16, u8)> = Vec::new();
    let mut best: Option<(u32, (u16, u8, u32))> = None;
    for h in p.beliefs.heard.iter().rev() {
        if seen.contains(&(h.world, h.good)) {
            continue;
        }
        seen.push((h.world, h.good));
        if !h.began || skip(h.world, h.good) {
            continue;
        }
        let Some(s) = p
            .beliefs
            .worlds
            .get(usize::from(h.world))
            .and_then(Option::as_ref)
        else {
            continue;
        };
        let g = usize::from(h.good);
        let lacks = s
            .target
            .get(g)
            .copied()
            .unwrap_or(0)
            .saturating_sub(s.stock[g]);
        let hours = p.distance(h.world);
        let ours = p.holder(s) == Some(p.me) && s.system != p.hub;
        if ours && lacks > 0 && hours != NO_ROUTE && best.is_none_or(|(b, _)| hours < b) {
            best = Some((hours, (h.world, h.good, lacks)));
        }
    }
    best.map(|(_, t)| t)
}

/// The world outside its own that it knows least about (news at least
/// `stale_days` old, or none), nearest its hub first: (system, world).
#[must_use]
pub fn scout_target(p: &Poster, stale_days: u32) -> Option<(u16, u16)> {
    let mut best: Option<(u32, (u16, u16))> = None;
    for (w, belief) in p.beliefs.worlds.iter().enumerate() {
        let Ok(w) = u16::try_from(w) else {
            break;
        };
        let stale = belief
            .as_ref()
            .is_none_or(|s| p.day.saturating_sub(s.day) >= stale_days && p.holder(s) != Some(p.me));
        let hours = p.distance(w);
        if !stale || hours == 0 || hours == NO_ROUTE {
            continue;
        }
        if best.is_none_or(|(b, _)| hours < b) {
            let system = p.world_system[usize::from(w)];
            best = Some((hours, (system, w)));
        }
    }
    best.map(|(_, t)| t)
}

/// The nearest world it believes a faction it dislikes holds, where that
/// faction bans a good: (world, good).
#[must_use]
pub fn smuggle_target(p: &Poster) -> Option<(u16, u8)> {
    let mut best: Option<(u32, (u16, u8))> = None;
    for (w, belief) in p.beliefs.worlds.iter().enumerate() {
        let (Ok(w), Some(s)) = (u16::try_from(w), belief.as_ref()) else {
            continue;
        };
        let Some(r) = p.holder(s).filter(|&r| r != p.me) else {
            continue;
        };
        let dislike = p.affinity.get(usize::from(r)).is_some_and(|a| *a < 0);
        let bans = p.banned.get(usize::from(r)).copied().unwrap_or(0);
        let hours = p.distance(w);
        if !dislike || bans == 0 || hours == NO_ROUTE {
            continue;
        }
        if best.is_none_or(|(b, _)| hours < b) {
            let good = u8::try_from(bans.trailing_zeros()).unwrap_or(0);
            best = Some((hours, (w, good)));
        }
    }
    best.map(|(_, t)| t)
}

#[cfg(test)]
mod tests;
