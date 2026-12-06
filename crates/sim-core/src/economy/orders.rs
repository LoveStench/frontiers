//! Orders for a command-piloted trader (the player's input source, §16
//! item 4). Each is checked against the same market rules the planner
//! obeys, then carried out by the shared functions in `trading`.

use super::Economy;
pub use super::jobs::TakeError;
use super::trader::{Pilot, Place};
use crate::event::EventKind;

/// Marks a lot bought by order: it has no planned buyer.
pub const NO_WORLD: u16 = u16::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Buy `qty` of `good` at `world` (the planet you are docked at).
    Buy { world: u16, good: u8, qty: u32 },
    /// Sell `qty` of `good` from the hold to `world`.
    Sell { world: u16, good: u8, qty: u32 },
    /// Set off for `system` (or re-route there if already under way), to
    /// arrive at planet `world` of it (its port if none). In the system you
    /// are docked in, fly to that planet.
    TravelTo { system: u16, world: Option<u16> },
    /// Stop at the next system on the route.
    Stop,
    /// Take contract `contract` from the board of the planet you are at.
    Take { contract: u32 },
    /// Give up the contract you have (a `break_contract` deed; the bond
    /// is lost).
    Abandon,
}

/// Why an order was refused. The text is shown to the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderError {
    NotCommanded,
    NotDocked,
    NotTravelling,
    WorldNotHere,
    /// The planet is in this system, but you are at another.
    AtAnotherPlanet,
    NoSuchGood,
    NoSuchSystem,
    ZeroQuantity,
    NotCarried,
    /// The world has no stock above what it keeps (`keeps_days` of use).
    NoneForSale {
        keeps_days: u32,
    },
    OnlySpare {
        spare: u64,
    },
    HoldFull {
        room: u32,
    },
    CannotAfford {
        cost: u64,
        credits: u64,
    },
    DoesNotBuy,
    NotHeld {
        held: u32,
    },
    AlreadyThere,
    NoRoute,
    /// The planet turns your crew away (Anathema with it or its holder).
    Refused,
    /// A contract order could not be carried out.
    Contract(TakeError),
    /// You have no contract to give up.
    NoContract,
}

impl std::fmt::Display for OrderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotCommanded => f.write_str("That ship isn't yours to command."),
            Self::NotDocked => f.write_str("You can only trade while docked."),
            Self::NotTravelling => f.write_str("You aren't under way."),
            Self::WorldNotHere => f.write_str("That world isn't in this system."),
            Self::AtAnotherPlanet => {
                f.write_str("You trade only at the planet you are at. Fly there first.")
            }
            Self::NoSuchGood => f.write_str("Unknown good."),
            Self::NoSuchSystem => f.write_str("Unknown system."),
            Self::ZeroQuantity => f.write_str("Choose at least one unit."),
            Self::NotCarried => f.write_str("This ship can't carry that good."),
            Self::NoneForSale { keeps_days } => write!(
                f,
                "They aren't selling: they keep {keeps_days} days of their own use and have none spare."
            ),
            Self::OnlySpare { spare } => write!(f, "They only have {spare} spare to sell."),
            Self::HoldFull { room } => write!(f, "Your hold only has room for {room} more."),
            Self::CannotAfford { cost, credits } => {
                write!(f, "That costs {cost} cr and you have {credits} cr.")
            }
            Self::DoesNotBuy => f.write_str("They don't buy that good."),
            Self::NotHeld { held } => write!(f, "You only have {held} in the hold."),
            Self::AlreadyThere => f.write_str("You're already there."),
            Self::NoRoute => f.write_str("No route there on your charts."),
            Self::Refused => f.write_str("They won't deal with your crew here."),
            Self::Contract(e) => f.write_str(contract_text(*e)),
            Self::NoContract => f.write_str("You have no contract to give up."),
        }
    }
}

impl std::error::Error for OrderError {}

/// What the player is told when a contract cannot be taken.
fn contract_text(e: TakeError) -> &'static str {
    match e {
        TakeError::NotDocked => "You can only take a contract while docked.",
        TakeError::Gone => "That contract is gone: someone else took it, or it lapsed.",
        TakeError::NotHere => "You take a contract only at the planet that posted it.",
        TakeError::Busy => "You already have a contract or a hire.",
        TakeError::Refused => "They won't give your crew contracts here.",
        TakeError::Bond => "You can't put up the bond.",
    }
}

impl Economy {
    /// Carries out `order` for trader `i` at game hour `hour`.
    pub fn order(&mut self, i: usize, order: Order, hour: u64) -> Result<(), OrderError> {
        if self.traders.get(i).map(|t| t.pilot) != Some(Pilot::Commands) {
            return Err(OrderError::NotCommanded);
        }
        match order {
            Order::Buy { world, good, qty } => self.order_buy(i, (world, good, qty), hour),
            Order::Sell { world, good, qty } => self.order_sell(i, (world, good, qty), hour),
            Order::TravelTo { system, world } => self.order_travel(i, (system, world), hour),
            Order::Stop => self.order_stop(i),
            Order::Take { contract } => self.take(i, contract, hour).map_err(OrderError::Contract),
            Order::Abandon => {
                let id = self.traders[i].job.ok_or(OrderError::NoContract)?;
                self.fail(id, true, false);
                Ok(())
            }
        }
    }

    /// The system and planet trader `i` is docked at.
    fn docked_at(&self, i: usize) -> Result<(u16, u16), OrderError> {
        match self.traders[i].place {
            Place::Docked { system, world, .. } => Ok((system, world)),
            Place::Travelling { .. } | Place::Lost { .. } => Err(OrderError::NotDocked),
        }
    }

    /// Checks trader `i` is at `world` and `good` exists; returns the good's index.
    fn check_market(&self, i: usize, world: u16, good: u8, qty: u32) -> Result<usize, OrderError> {
        let (here, at) = self.docked_at(i)?;
        let w = usize::from(world);
        if self.world_system.get(w) != Some(&here) {
            return Err(OrderError::WorldNotHere);
        }
        if world != at {
            return Err(OrderError::AtAnotherPlanet);
        }
        let g = usize::from(good);
        if g >= self.bases.len() {
            return Err(OrderError::NoSuchGood);
        }
        if qty == 0 {
            return Err(OrderError::ZeroQuantity);
        }
        if self.refuses(i, world) {
            return Err(OrderError::Refused);
        }
        Ok(g)
    }

    fn order_buy(
        &mut self,
        i: usize,
        (world, good, qty): (u16, u8, u32),
        hour: u64,
    ) -> Result<(), OrderError> {
        let g = self.check_market(i, world, good, qty)?;
        if self.traders[i].bulk && self.bulk_goods & 1 << g == 0 {
            return Err(OrderError::NotCarried);
        }
        let w = &self.worlds[usize::from(world)];
        let spare = w.stock[g].saturating_sub(w.target(g));
        if spare == 0 {
            let keeps_days = self.market.cover_days;
            return Err(OrderError::NoneForSale { keeps_days });
        }
        if u64::from(qty) > spare {
            return Err(OrderError::OnlySpare { spare });
        }
        let room = self.capacity(i).saturating_sub(self.traders[i].held());
        if qty > room {
            return Err(OrderError::HoldFull { room });
        }
        let cost = self.buy_cost(i, world, good, qty);
        let credits = self.traders[i].credits;
        if cost > credits {
            return Err(OrderError::CannotAfford { cost, credits });
        }
        self.buy(i, (world, good, qty), NO_WORLD, hour);
        self.log_trade(i, (world, good, qty), false);
        Ok(())
    }

    fn order_sell(
        &mut self,
        i: usize,
        (world, good, qty): (u16, u8, u32),
        hour: u64,
    ) -> Result<(), OrderError> {
        let g = self.check_market(i, world, good, qty)?;
        if self.worlds[usize::from(world)].target(g) == 0 {
            return Err(OrderError::DoesNotBuy);
        }
        let held = self.traders[i]
            .hold
            .iter()
            .find(|c| c.good == good)
            .map_or(0, |c| c.qty);
        if qty > held {
            return Err(OrderError::NotHeld { held });
        }
        self.sell(i, world, good, qty, hour);
        self.log_trade(i, (world, good, qty), true);
        Ok(())
    }

    fn order_travel(
        &mut self,
        i: usize,
        (system, world): (u16, Option<u16>),
        hour: u64,
    ) -> Result<(), OrderError> {
        if usize::from(system) >= self.lanes.len() {
            return Err(OrderError::NoSuchSystem);
        }
        if world.is_some_and(|w| self.world_system.get(usize::from(w)) != Some(&system)) {
            return Err(OrderError::WorldNotHere);
        }
        let land = world.unwrap_or(NO_WORLD);
        match self.traders[i].place.clone() {
            Place::Docked {
                system: here,
                world: at,
                ..
            } => self.set_out(i, (here, at), (system, land), hour),
            Place::Travelling { to, .. } => self.reroute(i, to, (system, land)),
            Place::Lost { .. } => Err(OrderError::NotDocked),
        }
    }

    /// A docked trader leaves planet `at` of `here` for planet `land` of
    /// `system`.
    fn set_out(
        &mut self,
        i: usize,
        (here, at): (u16, u16),
        (system, land): (u16, u16),
        hour: u64,
    ) -> Result<(), OrderError> {
        if here != system {
            let path = self.route(i, here, system).ok_or(OrderError::NoRoute)?;
            self.depart(i, here, (&path, land), hour);
        } else if land == NO_WORLD || land == at {
            return Err(OrderError::AlreadyThere);
        } else {
            self.fly(i, here, land, hour);
        }
        self.events.push(EventKind::Departed {
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            from: here,
            to: system,
        });
        Ok(())
    }

    /// A trader under way to `to` goes on from there to planet `land` of
    /// `system`.
    fn reroute(&mut self, i: usize, to: u16, (system, land): (u16, u16)) -> Result<(), OrderError> {
        let path = if to == system {
            Vec::new()
        } else {
            self.route(i, to, system).ok_or(OrderError::NoRoute)?
        };
        if let Place::Travelling { rest, land: l, .. } = &mut self.traders[i].place {
            *rest = path;
            *l = land;
        }
        Ok(())
    }

    fn log_trade(&mut self, i: usize, (world, good, qty): (u16, u8, u32), sold: bool) {
        self.events.push(EventKind::Traded {
            trader: u32::try_from(i).unwrap_or(u32::MAX),
            world,
            good,
            qty,
            sold,
        });
    }

    fn order_stop(&mut self, i: usize) -> Result<(), OrderError> {
        match &mut self.traders[i].place {
            Place::Travelling { rest, land, .. } => {
                // Stopping short: the chosen planet is further on.
                if !rest.is_empty() {
                    *land = NO_WORLD;
                }
                rest.clear();
                Ok(())
            }
            Place::Docked { .. } | Place::Lost { .. } => Err(OrderError::NotTravelling),
        }
    }
}

#[cfg(test)]
mod tests;
