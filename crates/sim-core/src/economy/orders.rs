//! Orders for a command-piloted trader (the player's input source, §16
//! item 4). Each is checked against the same market rules the planner
//! obeys, then carried out by the shared functions in `trading`.

use super::Economy;
use super::trader::{Pilot, Place};
use crate::event::EventKind;

/// Marks a lot bought by order: it has no planned buyer.
pub const NO_WORLD: u16 = u16::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Buy `qty` of `good` at `world` (in the system you are docked at).
    Buy { world: u16, good: u8, qty: u32 },
    /// Sell `qty` of `good` from the hold to `world`.
    Sell { world: u16, good: u8, qty: u32 },
    /// Set off for `system` (or re-route there if already under way).
    TravelTo { system: u16 },
    /// Stop at the next system on the route.
    Stop,
}

/// Why an order was refused. The text is shown to the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderError {
    NotCommanded,
    NotDocked,
    NotTravelling,
    WorldNotHere,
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
}

impl std::fmt::Display for OrderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotCommanded => f.write_str("That ship isn't yours to command."),
            Self::NotDocked => f.write_str("You can only trade while docked."),
            Self::NotTravelling => f.write_str("You aren't under way."),
            Self::WorldNotHere => f.write_str("That world isn't in this system."),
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
        }
    }
}

impl std::error::Error for OrderError {}

impl Economy {
    /// Carries out `order` for trader `i` at game hour `hour`.
    pub fn order(&mut self, i: usize, order: Order, hour: u64) -> Result<(), OrderError> {
        if self.traders.get(i).map(|t| t.pilot) != Some(Pilot::Commands) {
            return Err(OrderError::NotCommanded);
        }
        match order {
            Order::Buy { world, good, qty } => self.order_buy(i, (world, good, qty), hour),
            Order::Sell { world, good, qty } => self.order_sell(i, (world, good, qty), hour),
            Order::TravelTo { system } => self.order_travel(i, system, hour),
            Order::Stop => self.order_stop(i),
        }
    }

    /// The system trader `i` is docked at.
    fn docked_at(&self, i: usize) -> Result<u16, OrderError> {
        match self.traders[i].place {
            Place::Docked { system, .. } => Ok(system),
            Place::Travelling { .. } => Err(OrderError::NotDocked),
        }
    }

    /// Checks `world` is here and `good` exists; returns the good's index.
    fn check_market(&self, i: usize, world: u16, good: u8, qty: u32) -> Result<usize, OrderError> {
        let here = self.docked_at(i)?;
        let w = usize::from(world);
        if self.world_system.get(w) != Some(&here) {
            return Err(OrderError::WorldNotHere);
        }
        let g = usize::from(good);
        if g >= self.bases.len() {
            return Err(OrderError::NoSuchGood);
        }
        if qty == 0 {
            return Err(OrderError::ZeroQuantity);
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
        let cost = self.buy_cost(world, good, qty);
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

    fn order_travel(&mut self, i: usize, system: u16, hour: u64) -> Result<(), OrderError> {
        if usize::from(system) >= self.lanes.len() {
            return Err(OrderError::NoSuchSystem);
        }
        match self.traders[i].place.clone() {
            Place::Docked { system: here, .. } => {
                if here == system {
                    return Err(OrderError::AlreadyThere);
                }
                let path = self.route(i, here, system).ok_or(OrderError::NoRoute)?;
                self.depart(i, here, &path, hour);
                self.events.push(EventKind::Departed {
                    trader: u32::try_from(i).unwrap_or(u32::MAX),
                    from: here,
                    to: system,
                });
            }
            Place::Travelling { to, .. } => {
                let rest = if to == system {
                    Vec::new()
                } else {
                    self.route(i, to, system).ok_or(OrderError::NoRoute)?
                };
                if let Place::Travelling { rest: r, .. } = &mut self.traders[i].place {
                    *r = rest;
                }
            }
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
            Place::Travelling { rest, .. } => {
                rest.clear();
                Ok(())
            }
            Place::Docked { .. } => Err(OrderError::NotTravelling),
        }
    }
}

#[cfg(test)]
mod tests;
