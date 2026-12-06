//! Ships lost to pirates and the crews that replace them (DESIGN.md §7b
//! physical pirates, §10b). A lost trader keeps its slot (so indices stay
//! put) until a crew restarts in it at a hub: a planner's slot gets a new
//! crew; a commanded trader's captain wakes there with a new ship, keeping
//! credits, charts and memory (§10b, no insurance yet).

use super::Economy;
use super::trader::{Pilot, Place};

impl Economy {
    /// The lanes out of `system` as (neighbour, hours) (public geography).
    #[must_use]
    pub fn lanes_out(&self, system: u16) -> &[(u16, u32)] {
        self.lanes
            .get(usize::from(system))
            .map_or(&[][..], Vec::as_slice)
    }

    /// How full trader `i`'s hold is, %.
    #[must_use]
    pub fn fill_pct(&self, i: usize) -> u32 {
        let cap = u64::from(self.capacity(i).max(1));
        let held = u64::from(self.traders[i].held());
        u32::try_from(held * 100 / cap).unwrap_or(u32::MAX)
    }

    /// Traders arriving down a lane this hour, before they dock or pass on:
    /// (trader, from, to). Flights between planets of a system are no lane.
    #[must_use]
    pub fn arriving(&self, hour: u64) -> Vec<(usize, u16, u16)> {
        let mut out = Vec::new();
        for (i, t) in self.traders.iter().enumerate() {
            if let Place::Travelling {
                from, to, arrive, ..
            } = t.place
                && hour >= arrive
                && from != to
            {
                out.push((i, from, to));
            }
        }
        out
    }

    /// Trader `i`'s ship is destroyed at `system`: cargo and hire are gone
    /// and its slot waits for a crew from hour `until`. A planner's crew
    /// dies with it, and what it had to tell with them (§5c: no witness, no
    /// news); a commanded trader's captain lives to tell it. A planner's
    /// crew may instead be stranded in the wreck, alive, for a rescue
    /// (§6b); its contract fails.
    pub fn lose(&mut self, i: usize, system: u16, until: u64) {
        let stranded = self.wreck(i, system);
        let t = &mut self.traders[i];
        t.hold.clear();
        t.hire = None;
        t.job = None;
        t.place = Place::Lost { system, until };
        if t.pilot == Pilot::Planner && !stranded {
            t.told.clear();
        }
        let crew = t.crew;
        self.crews.lost(crew, system, self.day);
    }

    /// Lost traders whose replacement is due by `hour`, as (trader, the
    /// system it was lost at).
    #[must_use]
    pub fn due_crews(&self, hour: u64) -> Vec<(usize, u16)> {
        let mut out = Vec::new();
        for (i, t) in self.traders.iter().enumerate() {
            if let Place::Lost { system, until } = t.place
                && hour >= until
            {
                out.push((i, system));
            }
        }
        out
    }

    /// A crew starts over in lost trader `i`'s slot, docked at the port of
    /// `system`. A planner's is a new crew with fresh credits that knows
    /// only that port's markets and has no standing anywhere; a commanded
    /// trader keeps its captain's credits, charts, memory and standing.
    pub fn restart(&mut self, i: usize, system: u16, hour: u64) {
        let world = self.port(system);
        let day = self.day;
        let local = self.local(system);
        let mut fresh = Vec::new();
        sim_beliefs::observe::remember(&mut fresh, system, day, &local, self.trading.memory);
        let start = u64::from(self.trading.start_credits);
        let dock = u64::from(self.trading.dock_hours);
        let crew = self.crew_after_loss(i, system);
        let t = &mut self.traders[i];
        t.crew = crew;
        t.hold.clear();
        t.hire = None;
        t.chart.add(system);
        let until = match t.pilot {
            Pilot::Planner => {
                t.credits = start;
                t.memory = fresh;
                t.avoid.clear();
                t.last_raid = None;
                t.alignment = [0, 0];
                t.refused.clear();
                hour + dock
            }
            Pilot::Commands => u64::MAX,
        };
        t.place = Place::Docked {
            system,
            world,
            until,
        };
        self.note_docked(i, world);
    }
}

impl Economy {
    /// Who crews lost trader `i`'s slot as it starts over at `system`: a
    /// planner's crew is dead and a new one is founded; a commanded
    /// trader's captain lives on in a new ship.
    fn crew_after_loss(&mut self, i: usize, system: u16) -> u32 {
        let old = self.traders[i].crew;
        match self.traders[i].pilot {
            Pilot::Planner => {
                self.crews.died(old, self.day);
                self.new_crew(i, system)
            }
            Pilot::Commands => {
                self.crews.new_ship(old);
                old
            }
        }
    }
}

#[cfg(test)]
mod tests;
