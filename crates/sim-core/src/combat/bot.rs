//! Combat bots: an input source like the player, sending the same orders.
//! They read only their own ship and what any captain can see from the
//! bridge (range, bearing), never the enemy's internals.

use sim_data::scenario::Controller;
use sim_data::systems::Category;

use super::{Combat, CombatOrders, FacingOrder, RangeOrder};
use crate::ship::layout::WeaponArc;
use crate::ship::{Order, Ship, ShipCommand};

/// Sets orders for side `s` if a bot controls it, and puts idle crew to work.
pub fn act(combat: &mut Combat, s: usize, ship: &mut Ship) {
    let (split, close_at, open_at) = match combat.sides[s].controller {
        Controller::Orders => return,
        Controller::BotAggressive => ([50, 20, 30], 0.6, 0.0),
        Controller::BotBalanced => ([35, 25, 40], 0.85, 0.6),
    };
    let (reach, facing) = main_weapon(ship);
    let range = combat.range_m;
    let range_order = if range > reach * close_at {
        RangeOrder::Close
    } else if range < reach * open_at {
        RangeOrder::Open
    } else {
        RangeOrder::Hold
    };
    combat.sides[s].orders = CombatOrders {
        split,
        range: range_order,
        facing,
        fire: true,
    };
    crew_work(ship);
}

/// Range and facing of the ship's longest-reaching weapon.
fn main_weapon(ship: &Ship) -> (f64, FacingOrder) {
    let best = ship
        .layout()
        .systems
        .iter()
        .filter_map(|s| Some((s.def.weapon.as_ref()?.range_m, s.arc)))
        .fold(
            (0.0, None),
            |acc, (r, arc)| if r > acc.0 { (r, arc) } else { acc },
        );
    let facing = match best.1 {
        Some(WeaponArc::Port) => FacingOrder::Port,
        Some(WeaponArc::Starboard) => FacingOrder::Starboard,
        Some(WeaponArc::Aft) => FacingOrder::Stern,
        _ => FacingOrder::Bow,
    };
    (best.0, facing)
}

/// Crew with no post: fight the worst fire, else repair a broken system.
/// An order is only re-sent when it would change, so walks are not reset.
fn crew_work(ship: &mut Ship) {
    let task = fire_task(ship).or_else(|| repair_task(ship));
    let Some(order) = task else { return };
    let free: Vec<usize> = ship
        .crew()
        .iter()
        .enumerate()
        .filter(|(_, c)| c.alive && !matches!(c.order, Order::ManPost(_)) && c.order != order)
        .map(|(i, _)| i)
        .collect();
    for crew in free {
        let mut events = Vec::new();
        let _ = ship.apply(&ShipCommand::Order { crew, order }, &mut events);
    }
}

fn fire_task(ship: &Ship) -> Option<Order> {
    let zones = ship.zones();
    let worst = (0..zones.len())
        .filter(|&z| zones[z].fire > 0.0)
        .max_by(|&a, &b| zones[a].fire.total_cmp(&zones[b].fire))?;
    Some(Order::FightFire(worst))
}

fn repair_task(ship: &Ship) -> Option<Order> {
    let systems = ship.systems();
    let first = (0..systems.len()).find(|&s| {
        systems[s].broken() && !matches!(ship.layout().systems[s].def.category, Category::Consumer)
    })?;
    Some(Order::Repair(first))
}
