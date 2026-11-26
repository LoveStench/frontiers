//! Commands that change a ship: damage levers (breach, fire, cut conduit),
//! doors and breakers, and crew orders. The player and debug tools use the
//! same commands; nothing here knows who sent them.

use super::crew::{self, Order};
use super::{DoorState, Ship, fire, idx};
use crate::event::EventKind;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShipCommand {
    /// Opens (or widens to) a hull breach of `area_m2` in a zone.
    Breach {
        zone: usize,
        area_m2: f64,
    },
    StartFire {
        zone: usize,
    },
    CutConduit {
        conduit: usize,
    },
    RepairConduit {
        conduit: usize,
    },
    SetBreaker {
        conduit: usize,
        closed: bool,
    },
    SetDoor {
        door: usize,
        state: DoorState,
    },
    Order {
        crew: usize,
        order: Order,
    },
}

/// Why a ship command was refused. The message is shown in the debug view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShipCommandError {
    NoSuch { what: &'static str, index: usize },
    BadValue(&'static str),
    Unreachable { crew: String },
    Dead { crew: String },
}

impl std::fmt::Display for ShipCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShipCommandError::NoSuch { what, index } => write!(f, "There is no {what} {index}."),
            ShipCommandError::BadValue(why) => write!(f, "{why}"),
            ShipCommandError::Unreachable { crew } => write!(f, "{crew} cannot reach that place."),
            ShipCommandError::Dead { crew } => write!(f, "{crew} is dead."),
        }
    }
}

impl std::error::Error for ShipCommandError {}

fn check(len: usize, index: usize, what: &'static str) -> Result<(), ShipCommandError> {
    if index < len {
        Ok(())
    } else {
        Err(ShipCommandError::NoSuch { what, index })
    }
}

/// Applies one command.
pub fn apply(
    ship: &mut Ship,
    command: &ShipCommand,
    events: &mut Vec<EventKind>,
) -> Result<(), ShipCommandError> {
    match *command {
        ShipCommand::Breach { zone, area_m2 } => breach(ship, zone, area_m2, events),
        ShipCommand::StartFire { zone } => {
            check(ship.zones.len(), zone, "zone")?;
            fire::ignite(ship, zone, events);
            Ok(())
        }
        ShipCommand::CutConduit { conduit } => set_conduit(ship, conduit, false, events),
        ShipCommand::RepairConduit { conduit } => set_conduit(ship, conduit, true, events),
        ShipCommand::SetBreaker { conduit, closed } => {
            check(ship.conduits.len(), conduit, "conduit")?;
            ship.conduits[conduit].breaker_closed = closed;
            Ok(())
        }
        ShipCommand::SetDoor { door, state } => {
            check(ship.doors.len(), door, "door")?;
            if ship.doors[door] != state {
                ship.doors[door] = state;
                events.push(EventKind::DoorChanged {
                    ship: ship.tag,
                    door: idx(door),
                    state: state as u8,
                });
            }
            Ok(())
        }
        ShipCommand::Order { crew, order } => order_crew(ship, crew, order),
    }
}

fn breach(
    ship: &mut Ship,
    zone: usize,
    area_m2: f64,
    events: &mut Vec<EventKind>,
) -> Result<(), ShipCommandError> {
    check(ship.zones.len(), zone, "zone")?;
    if !(area_m2.is_finite() && area_m2 > 0.0 && area_m2 <= 10.0) {
        return Err(ShipCommandError::BadValue(
            "A breach must be between 0 and 10 m².",
        ));
    }
    let z = &mut ship.zones[zone];
    z.breach_m2 = z.breach_m2.max(area_m2);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let area_cm2 = libm::round(area_m2 * 10_000.0) as u32;
    events.push(EventKind::Breached {
        ship: ship.tag,
        zone: idx(zone),
        area_cm2,
    });
    Ok(())
}

fn set_conduit(
    ship: &mut Ship,
    conduit: usize,
    intact: bool,
    events: &mut Vec<EventKind>,
) -> Result<(), ShipCommandError> {
    check(ship.conduits.len(), conduit, "conduit")?;
    if ship.conduits[conduit].intact != intact {
        ship.conduits[conduit].intact = intact;
        events.push(EventKind::ConduitChanged {
            ship: ship.tag,
            conduit: idx(conduit),
            intact,
        });
    }
    Ok(())
}

fn order_crew(ship: &mut Ship, c: usize, order: Order) -> Result<(), ShipCommandError> {
    check(ship.crew.len(), c, "crew member")?;
    let target_ok = match order {
        Order::Idle => true,
        Order::GoTo(z) | Order::FightFire(z) | Order::PatchBreach(z) => z < ship.zones.len(),
        Order::ManPost(s) | Order::Repair(s) => s < ship.systems.len(),
    };
    if !target_ok {
        return Err(ShipCommandError::BadValue(
            "That order's target does not exist.",
        ));
    }
    if !ship.crew[c].alive {
        return Err(ShipCommandError::Dead {
            crew: ship.crew[c].name.clone(),
        });
    }
    if crew::give_order(ship, c, order) {
        Ok(())
    } else {
        Err(ShipCommandError::Unreachable {
            crew: ship.crew[c].name.clone(),
        })
    }
}
