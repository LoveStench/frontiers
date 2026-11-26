//! Converts a `ShipView` into Godot dictionaries for the deck-plan view.
//! Positions are in tiles; the UI scales them. Holds no game rules.

use godot::prelude::*;
use sim_core::ship::layout::{Layout, WeaponArc};
use sim_core::ship::view::{CrewView, ShipView, ZoneView};
use sim_core::ship::{DoorState, Order};
use sim_data::systems::{Category, Role};

fn v2(p: (f64, f64)) -> Vector2 {
    // Display only: f32 precision is plenty for drawing.
    #[allow(clippy::cast_possible_truncation)]
    Vector2::new(p.0 as f32, p.1 as f32)
}

fn rect(r: [f64; 4]) -> Rect2 {
    #[allow(clippy::cast_possible_truncation)]
    Rect2::new(
        Vector2::new(r[0] as f32, r[1] as f32),
        Vector2::new(r[2] as f32, r[3] as f32),
    )
}

fn int(i: usize) -> i64 {
    i64::try_from(i).unwrap_or(i64::MAX)
}

/// Arrays go into dictionaries as variants (`vdict!` takes values by value).
fn list<T>(items: &[T], f: impl Fn(&T) -> VarDictionary) -> Variant {
    items
        .iter()
        .map(|item| f(item).to_variant())
        .collect::<VarArray>()
        .to_variant()
}

/// The fixed structure: rooms, zones, doors, conduits, systems.
#[must_use]
pub fn layout(layout: &Layout) -> VarDictionary {
    vdict! {
        "id" => layout.id.as_str(),
        "label" => layout.label.as_str(),
        "width" => i64::from(layout.width),
        "height" => i64::from(layout.height),
        "rooms" => &list(&layout.rooms, |r| vdict! {
            "id" => r.id.as_str(), "label" => r.label.as_str(), "kind" => r.kind.as_str(),
            "rect" => rect(r.rect), "zones" => &r.zones.iter().map(|z| int(*z)).collect::<PackedInt64Array>().to_variant(),
            "hp_max" => r.hp_max,
        }),
        "zones" => &list(&layout.zones, |z| vdict! { "room" => int(z.room), "rect" => rect(z.rect) }),
        "doors" => &list(&layout.doors, |d| vdict! {
            "id" => d.id.as_str(), "a" => int(d.a), "b" => d.b.map_or(-1, int),
            "airlock" => d.airlock, "pos" => v2(d.pos),
        }),
        "conduits" => &list(&layout.conduits, |c| vdict! {
            "id" => c.id.as_str(), "from" => int(c.from), "to" => int(c.to),
            "points" => &c.points.iter().map(|p| v2(*p)).collect::<PackedVector2Array>().to_variant(),
        }),
        "systems" => &list(&layout.systems, |s| vdict! {
            "id" => s.id.as_str(), "kind" => s.kind.as_str(), "category" => category_name(s.def.category),
            "room" => int(s.room), "zone" => int(s.zone), "pos" => v2(s.pos),
            "priority" => i64::from(s.def.priority), "post" => s.def.post.map_or("", role_name),
            "health" => s.def.health, "arc" => s.arc.map_or("", arc_name),
        }),
    }
}

/// The changing state: readings per zone, doors, conduits, systems, crew.
#[must_use]
pub fn state(view: &ShipView) -> VarDictionary {
    vdict! {
        "zones" => &list(&view.zones, zone),
        "doors" => &view.doors.iter().map(|d| door_code(*d)).collect::<PackedInt64Array>().to_variant(),
        "conduits" => &list(&view.conduits, |c| vdict! { "intact" => c.intact, "breaker" => c.breaker_closed }),
        "systems" => &list(&view.systems, |s| vdict! {
            "powered" => s.powered, "tripped" => s.tripped, "manned" => s.manned, "health" => s.health,
        }),
        "crew" => &list(&view.crew, crew),
        "room_hp" => &view.room_hp.iter().copied().collect::<PackedFloat64Array>().to_variant(),
        "hull" => view.hull,
        "battery_j" => view.battery_j,
        "battery_capacity_j" => view.battery_capacity_j,
    }
}

fn zone(z: &ZoneView) -> VarDictionary {
    vdict! {
        "o2_kpa" => z.o2_kpa, "co2_kpa" => z.co2_kpa, "pressure_kpa" => z.pressure_kpa,
        "temp_c" => z.temp_c, "fire" => z.fire, "breach_m2" => z.breach_m2, "powered" => z.powered,
    }
}

fn crew(c: &CrewView) -> VarDictionary {
    let (order, target) = order_parts(c.order);
    vdict! {
        "name" => c.name.as_str(), "role" => role_name(c.role), "zone" => int(c.zone),
        "pos" => v2(c.pos), "health" => c.health, "alive" => c.alive,
        "order" => order, "target" => target, "moving" => c.moving,
    }
}

/// Door states as the UI numbers them: 0 open, 1 closed, 2 sealed.
#[must_use]
pub fn door_code(state: DoorState) -> i64 {
    match state {
        DoorState::Open => 0,
        DoorState::Closed => 1,
        DoorState::Sealed => 2,
    }
}

#[must_use]
pub fn door_from_code(code: i64) -> Option<DoorState> {
    match code {
        0 => Some(DoorState::Open),
        1 => Some(DoorState::Closed),
        2 => Some(DoorState::Sealed),
        _ => None,
    }
}

/// `(name, target index)`; target is -1 for idle.
#[must_use]
pub fn order_parts(order: Order) -> (&'static str, i64) {
    match order {
        Order::Idle => ("idle", -1),
        Order::GoTo(z) => ("go_to", int(z)),
        Order::ManPost(s) => ("man_post", int(s)),
        Order::FightFire(z) => ("fight_fire", int(z)),
        Order::PatchBreach(z) => ("patch_breach", int(z)),
        Order::Repair(s) => ("repair", int(s)),
    }
}

/// The inverse of `order_parts`, for orders coming from the UI.
#[must_use]
pub fn order_from_parts(name: &str, target: i64) -> Option<Order> {
    let t = usize::try_from(target).ok();
    match name {
        "idle" => Some(Order::Idle),
        "go_to" => t.map(Order::GoTo),
        "man_post" => t.map(Order::ManPost),
        "fight_fire" => t.map(Order::FightFire),
        "patch_breach" => t.map(Order::PatchBreach),
        "repair" => t.map(Order::Repair),
        _ => None,
    }
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Helm => "helm",
        Role::Gunnery => "gunnery",
        Role::Engineering => "engineering",
        Role::DamageControl => "damage_control",
        Role::Medical => "medical",
        Role::Security => "security",
    }
}

fn arc_name(arc: WeaponArc) -> &'static str {
    match arc {
        WeaponArc::Forward => "forward",
        WeaponArc::Port => "port",
        WeaponArc::Starboard => "starboard",
        WeaponArc::Aft => "aft",
        WeaponArc::Turret => "turret",
    }
}

fn category_name(category: Category) -> &'static str {
    match category {
        Category::Reactor => "reactor",
        Category::Battery => "battery",
        Category::Radiator => "radiator",
        Category::Electrolyser => "electrolyser",
        Category::Scrubber => "scrubber",
        Category::Vents => "vents",
        Category::Consumer => "consumer",
        Category::Weapon => "weapon",
        Category::Shield => "shield",
        Category::Engine => "engine",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_code_round_trips() {
        for state in [DoorState::Open, DoorState::Closed, DoorState::Sealed] {
            assert_eq!(door_from_code(door_code(state)), Some(state));
        }
    }

    #[test]
    fn door_from_code_unknown_is_none() {
        assert_eq!(door_from_code(7), None);
    }

    #[test]
    fn order_parts_round_trip() {
        for order in [
            Order::Idle,
            Order::GoTo(2),
            Order::ManPost(1),
            Order::FightFire(3),
            Order::PatchBreach(0),
            Order::Repair(2),
        ] {
            let (name, target) = order_parts(order);
            assert_eq!(order_from_parts(name, target), Some(order));
        }
    }

    #[test]
    fn order_from_parts_negative_target_is_none() {
        assert_eq!(order_from_parts("go_to", -1), None);
    }

    #[test]
    fn order_from_parts_unknown_name_is_none() {
        assert_eq!(order_from_parts("dance", 1), None);
    }
}
