//! Converts the combat view into a Godot dictionary, and order names from
//! the UI into combat commands. Holds no game rules.

use godot::prelude::*;
use sim_core::CombatView;
use sim_core::combat::{CombatSide, FacingOrder, Outcome, RangeOrder};
use sim_core::ship::view::ShipView;
use sim_data::scenario::Controller;

fn int(i: usize) -> i64 {
    i64::try_from(i).unwrap_or(i64::MAX)
}

/// `{range_m, elapsed_s, outcome, abstract, sides: [..]}`. `outcome` is -1
/// while fighting, the winning side, or 2 for a draw.
#[must_use]
pub fn combat(view: &CombatView, ships: &[ShipView], abstract_mode: bool) -> VarDictionary {
    let c = &view.combat;
    let outcome: i64 = match c.outcome {
        None => -1,
        Some(Outcome::Won(s)) => i64::from(s),
        Some(Outcome::Draw) => 2,
    };
    let sides: VarArray = (0..2)
        .map(|s| side(view, &c.sides[s], ships.get(s), s).to_variant())
        .collect();
    vdict! {
        "range_m" => c.range_m,
        "elapsed_s" => c.elapsed_s,
        "outcome" => outcome,
        "abstract" => abstract_mode,
        "sides" => &sides.to_variant(),
    }
}

fn side(view: &CombatView, side: &CombatSide, ship: Option<&ShipView>, s: usize) -> VarDictionary {
    let o = side.orders;
    let weapons: VarArray = side
        .weapons
        .iter()
        .map(|w| {
            let full = ship
                .and_then(|v| v.layout.systems.get(w.system))
                .and_then(|sys| sys.def.weapon.as_ref())
                .map_or(1.0, |d| d.charge_s);
            let ammo = w.ammo.map_or(-1, i64::from);
            vdict! { "system" => int(w.system), "charge" => (w.charge_s / full).min(1.0), "ammo" => ammo }.to_variant()
        })
        .collect();
    let split = PackedInt64Array::from(&o.split.map(i64::from)[..]);
    vdict! {
        "controller" => controller_name(side.controller),
        "split" => &split.to_variant(),
        "range" => range_name(o.range),
        "facing" => facing_name(o.facing),
        "fire" => o.fire,
        "bearing_deg" => side.bearing_deg,
        "shield_hp" => side.shield_hp,
        "shield_max" => view.shield_max[s],
        "hull" => view.hull[s],
        "crew_alive" => int(view.crew_alive[s]),
        "weapons" => &weapons.to_variant(),
    }
}

#[must_use]
pub fn controller_name(c: Controller) -> &'static str {
    match c {
        Controller::Orders => "orders",
        Controller::BotAggressive => "bot_aggressive",
        Controller::BotBalanced => "bot_balanced",
    }
}

#[must_use]
pub fn range_name(r: RangeOrder) -> &'static str {
    match r {
        RangeOrder::Close => "close",
        RangeOrder::Hold => "hold",
        RangeOrder::Open => "open",
    }
}

#[must_use]
pub fn range_from_name(name: &str) -> Option<RangeOrder> {
    [RangeOrder::Close, RangeOrder::Hold, RangeOrder::Open]
        .into_iter()
        .find(|r| range_name(*r) == name)
}

#[must_use]
pub fn facing_name(f: FacingOrder) -> &'static str {
    match f {
        FacingOrder::Bow => "bow",
        FacingOrder::Port => "port",
        FacingOrder::Starboard => "starboard",
        FacingOrder::Stern => "stern",
    }
}

#[must_use]
pub fn facing_from_name(name: &str) -> Option<FacingOrder> {
    [
        FacingOrder::Bow,
        FacingOrder::Port,
        FacingOrder::Starboard,
        FacingOrder::Stern,
    ]
    .into_iter()
    .find(|f| facing_name(*f) == name)
}

/// A split from three percentages; refuses negatives and values above 100.
#[must_use]
pub fn split_from(guns: i64, thrusters: i64, shields: i64) -> Option<[u8; 3]> {
    let pct = |v: i64| u8::try_from(v).ok().filter(|p| *p <= 100);
    Some([pct(guns)?, pct(thrusters)?, pct(shields)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_names_round_trip() {
        for r in [RangeOrder::Close, RangeOrder::Hold, RangeOrder::Open] {
            assert_eq!(range_from_name(range_name(r)), Some(r));
        }
    }

    #[test]
    fn facing_names_round_trip() {
        for f in [
            FacingOrder::Bow,
            FacingOrder::Port,
            FacingOrder::Starboard,
            FacingOrder::Stern,
        ] {
            assert_eq!(facing_from_name(facing_name(f)), Some(f));
        }
    }

    #[test]
    fn unknown_names_are_none() {
        assert_eq!(range_from_name("sideways"), None);
        assert_eq!(facing_from_name("up"), None);
    }

    #[test]
    fn split_from_accepts_percentages() {
        assert_eq!(split_from(40, 20, 40), Some([40, 20, 40]));
    }

    #[test]
    fn split_from_refuses_out_of_range() {
        assert_eq!(split_from(-1, 50, 50), None);
        assert_eq!(split_from(101, 0, 0), None);
    }
}
