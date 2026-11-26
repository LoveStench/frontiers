//! Converts the boarding into a Godot dictionary for the boarding view.
//! Positions are in tiles. Holds no game rules.

use godot::prelude::*;
use sim_core::boarding::{Boarding, BoardingOutcome, EnemyState, Usable};

fn v2(p: (f64, f64)) -> Vector2 {
    #[allow(clippy::cast_possible_truncation)]
    Vector2::new(p.0 as f32, p.1 as f32)
}

/// `{officer, enemies, grenades, tracers, outcome, usable, elapsed_s}`.
/// `outcome`: "" while fighting, else surrendered, cleared or officer_down.
/// `usable`: "" or `door:<i>` / `breaker:<i>` (what E would use).
#[must_use]
pub fn boarding(b: &Boarding) -> VarDictionary {
    let o = &b.officer;
    let gun = &o.guns[usize::from(o.weapon)];
    let officer = vdict! {
        "pos" => v2(o.pos), "aim" => o.aim, "health" => o.health, "shield" => o.shield,
        "health_max" => b.tuning().officer.health, "shield_max" => b.tuning().officer.shield,
        "weapon" => i64::from(o.weapon), "magazine" => i64::from(gun.magazine),
        "spares" => gun.spares.map_or(-1, i64::from), "reloading" => gun.reload_s > 0.0,
        "grenades" => i64::from(o.grenades), "medkits" => i64::from(o.medkits),
    };
    let enemies: VarArray = b
        .enemies
        .iter()
        .map(|e| {
            vdict! { "kind" => e.kind.as_str(), "pos" => v2(e.pos), "aim" => e.aim,
            "health" => e.health, "state" => state_name(e.state) }
            .to_variant()
        })
        .collect();
    let grenades: VarArray = b.grenades.iter().map(|g| v2(g.pos).to_variant()).collect();
    let tracers: VarArray = b
        .tracers
        .iter()
        .map(|t| {
            vdict! { "from" => v2(t.from), "to" => v2(t.to), "unit" => i64::from(t.unit) }
                .to_variant()
        })
        .collect();
    vdict! {
        "officer" => &officer.to_variant(),
        "enemies" => &enemies.to_variant(),
        "grenades" => &grenades.to_variant(),
        "tracers" => &tracers.to_variant(),
        "outcome" => b.outcome.map_or("", outcome_name),
        "usable" => usable_name(b.usable).as_str(),
        "elapsed_s" => b.elapsed_s,
    }
}

#[must_use]
pub fn state_name(s: EnemyState) -> &'static str {
    match s {
        EnemyState::Guard => "guard",
        EnemyState::Engage => "engage",
        EnemyState::Repair => "repair",
        EnemyState::Flee => "flee",
        EnemyState::Surrendered => "surrendered",
        EnemyState::Dead => "dead",
    }
}

#[must_use]
pub fn outcome_name(o: BoardingOutcome) -> &'static str {
    match o {
        BoardingOutcome::Surrendered => "surrendered",
        BoardingOutcome::Cleared => "cleared",
        BoardingOutcome::OfficerDown => "officer_down",
    }
}

#[must_use]
pub fn usable_name(u: Option<Usable>) -> String {
    match u {
        None => String::new(),
        Some(Usable::Door(d)) => format!("door:{d}"),
        Some(Usable::Breaker(c)) => format!("breaker:{c}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usable_names() {
        assert_eq!(usable_name(None), "");
        assert_eq!(usable_name(Some(Usable::Door(3))), "door:3");
        assert_eq!(usable_name(Some(Usable::Breaker(1))), "breaker:1");
    }

    #[test]
    fn outcome_names_are_distinct() {
        let names = [
            BoardingOutcome::Surrendered,
            BoardingOutcome::Cleared,
            BoardingOutcome::OfficerDown,
        ]
        .map(outcome_name);
        assert_eq!(names, ["surrendered", "cleared", "officer_down"]);
    }
}
