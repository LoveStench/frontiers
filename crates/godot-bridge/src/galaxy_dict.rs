//! Converts the galaxy and its rule checks into Godot values for the galaxy
//! god view. Positions are map units. Holds no game rules.

use godot::prelude::*;
use sim_core::galaxy::{Galaxy, Point, RuleCheck};

fn v2(p: Point) -> Vector2 {
    #[allow(clippy::cast_precision_loss)]
    Vector2::new(p.x as f32, p.y as f32)
}

/// `{regions, systems, lanes, worlds, attempts}`.
/// - region: `{name, role, centre, capital}`; role is `home_central`,
///   `home_edge`, `starter` or `independent`.
/// - system: `{name, pos, region, chokepoint}`; region is -1 when unclaimed.
/// - lane: `{a, b, hours}`.
/// - world: `{system, name, kind}`; kind is the world type id.
#[must_use]
pub fn galaxy(g: &Galaxy) -> VarDictionary {
    let regions: VarArray = g
        .regions
        .iter()
        .map(|r| {
            vdict! { "name" => r.name.as_str(), "role" => r.role.name(),
            "centre" => v2(r.centre), "capital" => i64::from(r.capital) }
            .to_variant()
        })
        .collect();
    let systems: VarArray = g
        .systems
        .iter()
        .map(|s| {
            vdict! { "name" => s.name.as_str(), "pos" => v2(s.pos),
            "region" => s.region.map_or(-1, i64::from), "chokepoint" => s.chokepoint }
            .to_variant()
        })
        .collect();
    vdict! {
        "regions" => &regions.to_variant(),
        "systems" => &systems.to_variant(),
        "lanes" => &lanes(g).to_variant(),
        "worlds" => &worlds(g).to_variant(),
        "attempts" => i64::from(g.attempts),
    }
}

fn lanes(g: &Galaxy) -> VarArray {
    g.lanes
        .iter()
        .map(|l| {
            vdict! { "a" => i64::from(l.a), "b" => i64::from(l.b), "hours" => i64::from(l.hours) }
                .to_variant()
        })
        .collect()
}

fn worlds(g: &Galaxy) -> VarArray {
    g.worlds
        .iter()
        .map(|w| {
            let kind = g
                .world_types
                .get(usize::from(w.kind))
                .map_or("", String::as_str);
            vdict! { "system" => i64::from(w.system), "name" => w.name.as_str(), "kind" => kind }
                .to_variant()
        })
        .collect()
}

/// `[{id, pass, detail}]`, in rule order.
#[must_use]
pub fn rules(checks: &[RuleCheck]) -> VarArray {
    checks
        .iter()
        .map(|c| {
            vdict! { "id" => c.id.as_str(), "pass" => c.pass, "detail" => c.detail.as_str() }
                .to_variant()
        })
        .collect()
}
