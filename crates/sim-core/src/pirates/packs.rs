//! Packs on lanes (DESIGN.md §7b physical pirates, Draft 70). A clan
//! spreads its ships into packs of up to `pack_ships`, each on a lane out of
//! the system it works, busiest lanes first by the traffic it has seen. A
//! pack stops only ships crossing its lane at that end (setting out along
//! it, or arriving down it), one at a time, with a chance from its size,
//! the hold and patrols.

use sim_ai::pirate::ground::pick_lanes;
use sim_ai::pirate::stop::catch_pct;

use super::{Pack, Pirates};
use crate::economy::Economy;
use crate::event::EventKind;

/// A ship crossing a lane at one end: (trader, the system at that end,
/// the neighbour the lane leads to).
type Crossing = (usize, u16, u16);

impl Pirates {
    /// Spreads clan `c`'s ships over the lanes out of its system; a pack
    /// kept on the same lane stays busy.
    pub(super) fn deploy(&mut self, c: usize, economy: &Economy) {
        let most = self.tuning.packs.pack_ships.max(1);
        let cell = &self.cells[c];
        let lanes: Vec<u16> = economy.lanes_out(cell.system).iter().map(|l| l.0).collect();
        let size = cell.size();
        let wanted = usize::try_from(size.div_ceil(most)).unwrap_or(0);
        let picked = pick_lanes(&lanes, &cell.seen, wanted, &mut self.rng);
        let cell = &mut self.cells[c];
        let n = u32::try_from(picked.len()).unwrap_or(1).max(1);
        let packs = picked
            .iter()
            .enumerate()
            .map(|(k, &lane)| {
                let extra = u32::from(u32::try_from(k).unwrap_or(u32::MAX) < size % n);
                let busy = cell.packs.iter().find(|p| p.lane == lane);
                Pack {
                    lane,
                    ships: size / n + extra,
                    busy_until: busy.map_or(0, |p| p.busy_until),
                }
            })
            .collect();
        cell.packs = packs;
    }

    /// Ships arriving down a lane this hour, before they dock or pass on.
    /// A demand still unanswered from an earlier hour is refused first.
    pub fn intercept(
        &mut self,
        economy: &mut Economy,
        (hour, patrolled): (u64, &[bool]),
        events: &mut Vec<EventKind>,
    ) {
        self.refuse_unanswered(economy, hour, events);
        for (i, from, to) in economy.arriving(hour) {
            self.cross((i, to, from), (hour, patrolled), economy, events);
        }
    }

    /// Ships that set out along a lane since the last call.
    pub fn raid_hour(
        &mut self,
        economy: &mut Economy,
        (hour, patrolled): (u64, &[bool]),
        events: &mut Vec<EventKind>,
    ) {
        let departures = std::mem::take(&mut economy.departures);
        for &(i, from, to) in &departures {
            self.cross((i, from, to), (hour, patrolled), economy, events);
        }
    }

    /// A ship crosses a lane at `system`: a clan working there sees it, and
    /// its pack on that lane may stop it.
    fn cross(
        &mut self,
        (i, system, lane): Crossing,
        (hour, patrolled): (u64, &[bool]),
        economy: &mut Economy,
        events: &mut Vec<EventKind>,
    ) {
        let working = |c: &super::Cell| c.system == system && hour >= c.hunting_from;
        let Some(c) = self.cells.iter().position(working) else {
            return;
        };
        see(&mut self.cells[c].seen, lane);
        let Some(k) = self.cells[c].packs.iter().position(|p| p.lane == lane) else {
            return;
        };
        let trader = u32::try_from(i).unwrap_or(u32::MAX);
        let cell = &self.cells[c];
        let passed = cell.passes.iter().any(|p| p.0 == trader && p.1 > hour);
        if passed || cell.packs[k].busy_until > hour {
            return;
        }
        let ships = cell.packs[k].ships;
        let watched = patrolled.get(usize::from(system)).copied().unwrap_or(false);
        let chance = catch_pct(&self.tuning.packs, ships, economy.fill_pct(i), watched);
        if chance == 0 || self.rng.below(100) >= u64::from(chance) {
            return;
        }
        let busy = u64::from(self.tuning.packs.busy_hours);
        self.cells[c].packs[k].busy_until = hour + busy;
        self.stop(c, ships, (i, hour), economy, events);
    }
}

/// Counts one more ship seen on `lane`.
fn see(seen: &mut Vec<(u16, u32)>, lane: u16) {
    match seen.iter_mut().find(|s| s.0 == lane) {
        Some(s) => s.1 += 1,
        None => seen.push((lane, 1)),
    }
}
