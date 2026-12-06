//! A stopped crew's answer carried out (DESIGN.md §7b physical pirates,
//! Draft 70): paying buys a few days' passage; surrendering gives up a share
//! of each lot; running (after dumping cargo, or not) gets away at odds from
//! the pack, the hold and what was dumped, and otherwise loses more and now
//! and then the ship. Paying and surrendering are always safe. A crew
//! attacked remembers where, and reports it at hubs (a toll paid is the
//! cost of the run, not news to steer clear of). Paying is a `pay_tribute`
//! deed and refusing a `defy` one, told at the next world the crew docks at
//! if it lives (DESIGN.md §5c).

use sim_ai::pirate::stop::{Choice, escape_pct};

use super::{Pirates, fence};
use crate::crews::Count;
use crate::economy::Economy;
use crate::economy::trader::Pilot;
use crate::event::EventKind;

/// The stop being answered: (pack ships, whether a toll was asked, toll).
type Stopped = (u32, bool, u64);

impl Pirates {
    /// Carries out `choice` for trader `i`, stopped by clan `c`.
    pub(super) fn settle_stop(
        &mut self,
        c: usize,
        (i, hour): (usize, u64),
        (ships, asked, toll): Stopped,
        choice: Choice,
        economy: &mut Economy,
        events: &mut Vec<EventKind>,
    ) {
        let trader = u32::try_from(i).unwrap_or(u32::MAX);
        let cell = self.cells[c].id;
        match choice {
            Choice::Pay => {
                self.take_toll(c, i, toll, economy);
                let days = u64::from(self.tuning.packs.pass_days);
                self.cells[c].passes.retain(|p| p.0 != trader);
                self.cells[c].passes.push((trader, hour + days * 24));
                events.push(EventKind::TollPaid { cell, trader, toll });
                economy
                    .crews
                    .count(economy.traders[i].crew, Count::TollsPaid);
                economy.tell(i, economy.reputation.known.pay_tribute);
            }
            Choice::Surrender => {
                let take = self.tuning.raid_take_pct;
                self.loot(c, (i, hour), take, economy, events);
            }
            Choice::Run | Choice::DumpAndRun => {
                if asked {
                    self.remember_refusal(c, trader, economy.day);
                    events.push(EventKind::TollRefused { cell, trader });
                    economy
                        .crews
                        .count(economy.traders[i].crew, Count::TollsRefused);
                    economy.tell(i, economy.reputation.known.defy);
                }
                let dump = choice == Choice::DumpAndRun;
                self.run(c, (i, hour), (ships, dump), economy, events);
            }
        }
    }

    /// Trader `i` runs from `ships` pirates, dumping cargo first if `dump`
    /// (the pirates scoop it up).
    fn run(
        &mut self,
        c: usize,
        (i, hour): (usize, u64),
        (ships, dump): (u32, bool),
        economy: &mut Economy,
        events: &mut Vec<EventKind>,
    ) {
        let e = self.tuning.escape;
        let fill = economy.fill_pct(i);
        let dumped = if dump { e.dump_share_pct } else { 0 };
        if dumped > 0 {
            let taken = economy.traders[i].lose_share(dumped);
            self.fence_share(c, &taken, economy);
        }
        let escaped = self.rng.below(100) < u64::from(escape_pct(&e, ships, fill, dumped));
        let (cell, system) = (self.cells[c].id, self.cells[c].system);
        let trader = u32::try_from(i).unwrap_or(u32::MAX);
        events.push(EventKind::EscapeTried {
            cell,
            trader,
            system,
            dumped: dump,
            escaped,
        });
        if escaped {
            economy.crews.count(economy.traders[i].crew, Count::Escapes);
            self.report(c, i, economy);
            return;
        }
        self.loot(c, (i, hour), e.fail_take_pct, economy, events);
        if self.rng.below(100) < u64::from(e.destroy_pct) {
            let until = match economy.traders[i].pilot {
                Pilot::Planner => hour + u64::from(e.replace_days) * 24,
                Pilot::Commands => hour,
            };
            economy.lose(i, system, until);
            events.push(EventKind::TraderLost {
                cell,
                trader,
                system,
            });
        }
    }

    /// Clan `c` takes `pct` % of each of trader `i`'s lots: the loot goes on
    /// the haven's market and the clan is paid its fence share.
    fn loot(
        &mut self,
        c: usize,
        (i, hour): (usize, u64),
        pct: u32,
        economy: &mut Economy,
        events: &mut Vec<EventKind>,
    ) {
        let (today, avoid) = (economy.day, self.tuning.avoid_days);
        let system = self.cells[c].system;
        let taken = economy.traders[i].raided(pct, (system, hour), (today, today + avoid));
        let value = self.fence_share(c, &taken, economy);
        events.push(EventKind::TraderRaided {
            cell: self.cells[c].id,
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            system,
            value,
        });
    }

    /// Fences `taken` at clan `c`'s haven for its share; returns the loot's
    /// value there.
    fn fence_share(&mut self, c: usize, taken: &[(u8, u32)], economy: &mut Economy) -> u64 {
        let value = fence(self.cells[c].haven, taken, economy);
        self.cells[c].take(value * u64::from(self.tuning.fence_pct) / 100);
        value
    }

    /// Trader `i` remembers being attacked where clan `c` works (and tells
    /// the next hub it docks at).
    fn report(&self, c: usize, i: usize, economy: &mut Economy) {
        let today = economy.day;
        let until = today + self.tuning.avoid_days;
        economy.traders[i].avoid_until(self.cells[c].system, today, until);
    }
}
