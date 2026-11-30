//! Shipbuilding: a faction orders a ship at its shipyard world; the yard
//! buys the class's goods from that world's surplus a little each day (so
//! war demand shows in prices and draws traders), then takes `build_days`;
//! the finished ship joins a fleet at the yard or forms a new one.

use serde::{Deserialize, Serialize};

use super::{Fleet, FleetPlace, Military};
use crate::economy::Economy;
use crate::event::EventKind;
use crate::factions::Faction;
use crate::hash::StateHasher;

/// A ship being built.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yard {
    pub owner: u8,
    /// The shipyard world.
    pub world: u16,
    pub class: u16,
    /// % of the class's build goods this yard needs (manpower: conscripts
    /// stand in for some of them).
    pub goods_pct: u32,
    /// Units of each build good bought so far (in `Military::builds` order).
    pub bought: Vec<u32>,
    /// The day the ship is finished, once every good is in.
    pub ready_day: Option<u32>,
}

impl Yard {
    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(
            u64::from(self.owner) << 32 | u64::from(self.world) << 16 | u64::from(self.class),
        );
        h.write_u64(u64::from(self.ready_day.unwrap_or(u32::MAX)));
        h.write_u64(u64::from(self.goods_pct));
        for b in &self.bought {
            h.write_u64(u64::from(*b));
        }
    }
}

impl Military {
    /// Faction `owner` lays down a ship of `class` at `world`, needing
    /// `goods_pct` % of the class's build goods.
    pub fn order(&mut self, owner: u8, world: u16, (class, goods_pct): (u16, u32)) {
        let goods = self.builds.get(usize::from(class)).map_or(0, Vec::len);
        self.yards.push(Yard {
            owner,
            world,
            class,
            goods_pct,
            bought: vec![0; goods],
            ready_day: None,
        });
    }

    /// Every good ships are built from, in good order.
    #[must_use]
    pub fn war_goods(&self) -> Vec<u8> {
        let mut goods: Vec<u8> = self.builds.iter().flatten().map(|b| b.0).collect();
        goods.sort_unstable();
        goods.dedup();
        goods
    }

    /// What yard `yard` needs of each build good: (good, units).
    #[must_use]
    pub fn yard_needs(&self, yard: &Yard) -> Vec<(u8, u32)> {
        self.builds[usize::from(yard.class)]
            .iter()
            .map(|&(g, want)| {
                let units = (u64::from(want) * u64::from(yard.goods_pct)).div_ceil(100);
                (g, u32::try_from(units).unwrap_or(want))
            })
            .collect()
    }

    /// One day of shipbuilding: yards buy what they still need (paid from
    /// their owner's treasury) and finished ships join a fleet.
    pub fn build_day(
        &mut self,
        economy: &mut Economy,
        factions: &mut [Faction],
        events: &mut Vec<EventKind>,
    ) {
        for y in 0..self.yards.len() {
            if self.yards[y].ready_day.is_none() {
                self.buy_for(y, economy, factions);
            }
        }
        self.place_orders(economy);
        let today = economy.day;
        let mut y = 0;
        while y < self.yards.len() {
            let done = self.yards[y].ready_day.is_some_and(|d| d <= today);
            let extra = factions
                .get(usize::from(self.yards[y].owner))
                .and_then(|f| f.traits.manpower)
                .map_or(0, |m| m.extra_ships);
            if done && self.launch(y, economy, extra) {
                let yard = self.yards.remove(y);
                events.push(EventKind::ShipCommissioned {
                    owner: yard.owner,
                    class: yard.class,
                });
            } else {
                y += 1;
            }
        }
    }

    /// Puts what the yards still need on order at their worlds (war demand:
    /// the price there rises and traders bring the goods), and clears
    /// orders no yard needs any more.
    fn place_orders(&self, economy: &mut Economy) {
        let mut wanted: Vec<(u16, u8, u64)> = Vec::new();
        for yard in self.yards.iter().filter(|y| y.ready_day.is_none()) {
            for (k, &(g, want)) in self.yard_needs(yard).iter().enumerate() {
                let missing = u64::from(want.saturating_sub(yard.bought[k]));
                match wanted
                    .iter_mut()
                    .find(|(w, x, _)| *w == yard.world && *x == g)
                {
                    Some((_, _, units)) => *units += missing,
                    None => wanted.push((yard.world, g, missing)),
                }
            }
        }
        for w in 0..economy.worlds.len() {
            for g in 0..economy.worlds[w].orders.len() {
                let now = economy.worlds[w].orders[g];
                let next = wanted
                    .iter()
                    .find(|&&(x, k, _)| usize::from(x) == w && usize::from(k) == g)
                    .map_or(0, |e| e.2);
                if now != next {
                    economy.set_order(w, g, next);
                }
            }
        }
        for (w, g, units) in wanted {
            let (w, g) = (usize::from(w), usize::from(g));
            if economy.worlds[w].orders.get(g).copied().unwrap_or(0) != units {
                economy.set_order(w, g, units);
            }
        }
    }

    /// Buys what yard `y` still needs from its world's surplus.
    fn buy_for(&mut self, y: usize, economy: &mut Economy, factions: &mut [Faction]) {
        let needs = self.yard_needs(&self.yards[y]);
        let yard = &mut self.yards[y];
        let Some(owner) = factions.get_mut(usize::from(yard.owner)) else {
            return;
        };
        for (k, &(g, want)) in needs.iter().enumerate() {
            let missing = u64::from(want.saturating_sub(yard.bought[k]));
            if missing == 0 {
                continue;
            }
            let world = usize::from(yard.world);
            let (units, paid) =
                economy.sell_surplus(world, usize::from(g), missing, owner.spendable());
            owner.treasury -= paid;
            yard.bought[k] += u32::try_from(units).unwrap_or(0);
        }
        if needs
            .iter()
            .zip(&yard.bought)
            .all(|(&(_, want), &got)| got >= want)
        {
            let days = self.classes[usize::from(yard.class)].build_days;
            yard.ready_day = Some(economy.day + days);
        }
    }

    /// Puts yard `y`'s finished ship into a fleet at the yard's system with
    /// room (`extra` more ships than usual for manpower), or a new fleet if
    /// the owner has fewer than allowed. Returns false (the ship waits) if
    /// neither is possible.
    fn launch(&mut self, y: usize, economy: &Economy, extra: u32) -> bool {
        let (owner, class, world) = (
            self.yards[y].owner,
            self.yards[y].class,
            self.yards[y].world,
        );
        let system = economy.world_systems()[usize::from(world)];
        let max = usize::try_from(self.tuning.ships_max + extra).unwrap_or(usize::MAX);
        let room = self
            .fleets
            .iter()
            .position(|f| f.owner == owner && f.system() == Some(system) && f.ships.len() < max);
        let count = self.fleets_of(owner).count();
        let new_fleet =
            room.is_none() && count < usize::try_from(self.tuning.fleets_max).unwrap_or(0);
        if room.is_none() && !new_fleet {
            return false;
        }
        let Some(ship) = self.new_ship(class) else {
            return false;
        };
        let at = room.unwrap_or_else(|| self.new_fleet(owner, system));
        self.fleets[at].ships.push(ship);
        self.top_up(at, class);
        true
    }

    /// Gives `owner` `fleets` full fleets of its strongest class at
    /// `system`, supplied (a dev-only test lever's strong start).
    pub fn grant_fleets(&mut self, owner: u8, system: u16, fleets: u32) {
        let strongest = (0..self.classes.len())
            .max_by_key(|&c| (self.classes[c].strength, std::cmp::Reverse(c)))
            .and_then(|c| u16::try_from(c).ok());
        let Some(class) = strongest else {
            return;
        };
        for _ in 0..fleets {
            let at = self.new_fleet(owner, system);
            for _ in 0..self.tuning.ships_max {
                if let Some(ship) = self.new_ship(class) {
                    self.fleets[at].ships.push(ship);
                    self.top_up(at, class);
                }
            }
        }
    }

    /// A new, empty fleet of `owner` at `system`; returns its index.
    pub(crate) fn new_fleet(&mut self, owner: u8, system: u16) -> usize {
        self.fleets.push(Fleet {
            id: self.next_fleet,
            owner,
            ships: Vec::new(),
            place: FleetPlace::At { system },
            station: system,
            stores: Vec::new(),
            hungry_days: 0,
        });
        self.next_fleet += 1;
        self.fleets.len() - 1
    }

    /// Faction `owner`'s fleets and yards are no more; returns its ships.
    pub fn disband(&mut self, owner: u8) -> Vec<super::FleetShip> {
        self.yards.retain(|y| y.owner != owner);
        let mut ships = Vec::new();
        for f in self.fleets.iter_mut().filter(|f| f.owner == owner) {
            ships.append(&mut f.ships);
        }
        self.fleets.retain(|f| f.owner != owner);
        ships
    }

    /// `ships` join `owner` at `system`, in new supplied fleets of up to
    /// `ships_max`; those over `fleets_max` fleets are paid off.
    pub fn muster(&mut self, owner: u8, system: u16, ships: Vec<super::FleetShip>) {
        let max = usize::try_from(self.tuning.ships_max).unwrap_or(usize::MAX);
        let fleets_max = usize::try_from(self.tuning.fleets_max).unwrap_or(0);
        let mut at = None;
        for ship in ships {
            let full = at.is_none_or(|i: usize| self.fleets[i].ships.len() >= max);
            if full {
                if self.fleets_of(owner).count() >= fleets_max {
                    return;
                }
                at = Some(self.new_fleet(owner, system));
            }
            if let Some(i) = at {
                let class = ship.class;
                self.fleets[i].ships.push(ship);
                self.top_up(i, class);
            }
        }
    }

    /// A new ship of `class` comes with a full load of supplies for itself.
    pub(crate) fn top_up(&mut self, at: usize, class: u16) {
        let days = self.tuning.supply_days;
        for &(g, per_day) in &self.supplies[usize::from(class)] {
            let stores = &mut self.fleets[at].stores;
            match stores.iter_mut().find(|(k, _)| *k == g) {
                Some((_, units)) => *units += per_day * days,
                None => stores.push((g, per_day * days)),
            }
            stores.sort_unstable();
        }
    }

    /// Goods (index, units) faction fleets need a day for fleet `f`.
    #[must_use]
    pub fn daily_need(&self, f: usize) -> Vec<(u8, u32)> {
        let mut need: Vec<(u8, u32)> = Vec::new();
        for ship in &self.fleets[f].ships {
            for &(g, per_day) in &self.supplies[usize::from(ship.class)] {
                match need.iter_mut().find(|(k, _)| *k == g) {
                    Some((_, units)) => *units += per_day,
                    None => need.push((g, per_day)),
                }
            }
        }
        need.sort_unstable();
        need
    }

    /// Rough credits to build a ship of `class` at base prices (public
    /// knowledge; what a faction budgets with).
    #[must_use]
    pub fn base_cost(&self, class: u16, bases: &[u32]) -> u64 {
        self.builds.get(usize::from(class)).map_or(0, |b| {
            b.iter()
                .map(|&(g, n)| u64::from(n) * u64::from(bases[usize::from(g)]))
                .sum()
        })
    }
}
