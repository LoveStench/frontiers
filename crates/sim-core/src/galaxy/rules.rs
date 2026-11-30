//! The §14b checks every generated galaxy must pass, each with a line a
//! person can read ("7 chokepoints (want 6–8)").

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::economy::EconomyContent;
use sim_data::galaxy::{Generation, WATER_TYPE};

use super::routes;
use super::{Galaxy, RegionRole};
use crate::config::GenConfig;

/// One rule's result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleCheck {
    /// Stable id (`size`, `connected`, `borders`, `starter`, `chokepoints`,
    /// `water`, `gaps`, `supply`, `food`, `near_water`, `lanes`, `trips`).
    pub id: String,
    pub pass: bool,
    pub detail: String,
}

fn rule(id: &str, pass: bool, detail: String) -> RuleCheck {
    RuleCheck {
        id: id.to_owned(),
        pass,
        detail,
    }
}

/// Runs every rule, in a fixed order.
#[must_use]
pub fn check(galaxy: &Galaxy, config: &GenConfig, content: &Content) -> Vec<RuleCheck> {
    let tuning = &content.galaxy.generation;
    vec![
        size(galaxy, config, tuning),
        connected(galaxy),
        borders(galaxy),
        starter(galaxy),
        chokepoints(galaxy, tuning),
        water(galaxy, tuning),
        gaps(galaxy, &content.economy),
        supply(galaxy, &content.economy),
        food(galaxy, content),
        near_water(galaxy, content),
        lanes(galaxy, tuning),
        trips(galaxy, tuning),
    ]
}

fn size(galaxy: &Galaxy, config: &GenConfig, tuning: &Generation) -> RuleCheck {
    let [min, max] = tuning.worlds.per_system;
    let mut per_system = vec![0u32; galaxy.systems.len()];
    for w in &galaxy.worlds {
        per_system[usize::from(w.system)] += 1;
    }
    let pass = galaxy.systems.len() == usize::from(config.systems)
        && galaxy.regions.len() == usize::from(config.regions)
        && per_system.iter().all(|n| (min..=max).contains(n));
    let detail = format!(
        "{} systems in {} regions, {} worlds",
        galaxy.systems.len(),
        galaxy.regions.len(),
        galaxy.worlds.len()
    );
    rule("size", pass, detail)
}

fn connected(galaxy: &Galaxy) -> RuleCheck {
    let cut = galaxy.systems.len() - routes::reachable_count(galaxy);
    let detail = if cut == 0 {
        "Every system reachable".to_owned()
    } else {
        format!("{cut} systems cut off")
    };
    rule("connected", cut == 0, detail)
}

/// No lane joins two regions directly, and each region holds together.
fn borders(galaxy: &Galaxy) -> RuleCheck {
    let region = |s: u16| galaxy.systems[usize::from(s)].region;
    let direct = galaxy
        .lanes
        .iter()
        .filter(|l| matches!((region(l.a), region(l.b)), (Some(a), Some(b)) if a != b))
        .count();
    let broken = (0..galaxy.regions.len())
        .filter_map(|r| u16::try_from(r).ok())
        .filter(|&r| !routes::region_is_contiguous(galaxy, r))
        .count();
    let detail = match (direct, broken) {
        (0, 0) => "Regions meet only through no-man's-land".to_owned(),
        (0, n) => format!("{n} regions split in two"),
        (n, _) => format!("{n} lanes join two regions directly"),
    };
    rule("borders", direct == 0 && broken == 0, detail)
}

fn starter(galaxy: &Galaxy) -> RuleCheck {
    let role = |r: u16| galaxy.regions[usize::from(r)].role;
    let Some(s) = galaxy
        .regions
        .iter()
        .position(|r| r.role == RegionRole::Starter)
        .and_then(|s| u16::try_from(s).ok())
    else {
        return rule("starter", false, "No starter region".to_owned());
    };
    let homes = galaxy
        .borders
        .iter()
        .filter_map(|&(a, b)| match (a == s, b == s) {
            (true, _) => Some(b),
            (_, true) => Some(a),
            _ => None,
        })
        .filter(|&r| role(r).is_home())
        .count();
    rule(
        "starter",
        homes >= 2,
        format!("Starter borders {homes} home regions (want 2+)"),
    )
}

fn chokepoints(galaxy: &Galaxy, tuning: &Generation) -> RuleCheck {
    let n = galaxy.systems.iter().filter(|s| s.chokepoint).count();
    let [min, max] = tuning.rules.chokepoints;
    let pass = u32::try_from(n).is_ok_and(|n| (min..=max).contains(&n));
    rule(
        "chokepoints",
        pass,
        format!("{n} chokepoints (want {min}–{max})"),
    )
}

fn water(galaxy: &Galaxy, tuning: &Generation) -> RuleCheck {
    let kind = galaxy.world_types.iter().position(|t| t == WATER_TYPE);
    let systems: Vec<u16> = galaxy
        .worlds
        .iter()
        .filter(|w| kind == Some(usize::from(w.kind)))
        .map(|w| w.system)
        .collect();
    let regions: BTreeSet<Option<u16>> = systems
        .iter()
        .map(|&s| galaxy.systems[usize::from(s)].region)
        .collect();
    let [min, max] = tuning.worlds.water;
    let count = u32::try_from(systems.len()).unwrap_or(u32::MAX);
    let spread = u32::try_from(regions.len()).unwrap_or(0);
    let pass = (min..=max).contains(&count) && spread >= min;
    let detail = format!("{count} water worlds in {spread} regions (want {min}–{max}, apart)");
    rule("water", pass, detail)
}

/// Every region lacks at least one important good (§5b-2).
fn gaps(galaxy: &Galaxy, economy: &EconomyContent) -> RuleCheck {
    let full = super::gaps::region_gaps(galaxy, economy)
        .iter()
        .filter(|g| **g == 0)
        .count();
    let detail = if full == 0 {
        "Every region lacks an important good".to_owned()
    } else {
        format!("{full} regions make every important good")
    };
    rule("gaps", full == 0, detail)
}

/// The galaxy makes enough of every needed good (at mid-range
/// populations) for trade to cover the gaps.
fn supply(galaxy: &Galaxy, economy: &EconomyContent) -> RuleCheck {
    let rates = crate::economy::world::Rates::for_types(&galaxy.world_types, economy);
    let goods = economy.goods.len();
    let (mut make, mut need) = (vec![0u64; goods], vec![0u64; goods]);
    for w in &galaxy.worlds {
        let r = &rates[usize::from(w.kind)];
        let people = u64::from(r.population[0] + r.population[1]) * 500;
        for g in 0..goods {
            make[g] += crate::economy::world::daily(r.makes[g], people);
            need[g] += crate::economy::world::daily(r.needs[g], people);
        }
    }
    let pct = u64::from(economy.tuning.gaps.supply_pct);
    let names: Vec<&String> = economy.goods.keys().collect();
    let short: Vec<&str> = (0..goods)
        .filter(|&g| need[g] > 0 && make[g] * 100 < need[g] * pct)
        .map(|g| names[g].as_str())
        .collect();
    let detail = if short.is_empty() {
        format!("Galaxy makes {pct}%+ of every need")
    } else {
        format!("Galaxy makes too little {}", short.join(", "))
    };
    rule("supply", short.is_empty(), detail)
}

/// Every world is within `rules.food_hours` of a world that makes food.
fn food(galaxy: &Galaxy, content: &Content) -> RuleCheck {
    let limit = content.galaxy.generation.rules.food_hours;
    let far = super::food::worlds_beyond(galaxy, content, limit);
    let detail = if far == 0 {
        format!("Every world within {limit} h of food")
    } else {
        format!("{far} worlds more than {limit} h from food")
    };
    rule("food", far == 0, detail)
}

/// The worlds within `rules.water_hours` of every system make enough water.
fn near_water(galaxy: &Galaxy, content: &Content) -> RuleCheck {
    let rules = &content.galaxy.generation.rules;
    let (hours, pct) = (rules.water_hours, rules.water_near_pct);
    let dry = super::water::dry_systems(galaxy, content);
    let detail = if dry == 0 {
        format!("{pct}%+ of water within {hours} h everywhere")
    } else {
        format!("{dry} systems with under {pct}% of water within {hours} h")
    };
    rule("near_water", dry == 0, detail)
}

fn lanes(galaxy: &Galaxy, tuning: &Generation) -> RuleCheck {
    let lo = galaxy.lanes.iter().map(|l| l.hours).min().unwrap_or(0);
    let hi = galaxy.lanes.iter().map(|l| l.hours).max().unwrap_or(0);
    let [min, max] = tuning.rules.lane_hours;
    let pass = !galaxy.lanes.is_empty() && lo >= min && hi <= max;
    rule(
        "lanes",
        pass,
        format!("Lanes {lo}–{hi} h (want {min}–{max})"),
    )
}

/// The average trip between region capitals, in tenths of a day.
fn trips(galaxy: &Galaxy, tuning: &Generation) -> RuleCheck {
    let all = routes::capital_trips(galaxy);
    let known: Vec<u32> = all.iter().flatten().copied().collect();
    let [min, max] = tuning.rules.cross_region_days;
    if known.is_empty() || known.len() < all.len() {
        return rule(
            "trips",
            false,
            "Some capitals cannot reach each other".to_owned(),
        );
    }
    let total: u64 = known.iter().map(|h| u64::from(*h)).sum();
    let tenths = total * 10 / (24 * known.len() as u64);
    let pass = (u64::from(min) * 10..=u64::from(max) * 10).contains(&tenths);
    let detail = format!(
        "Capital trips average {}.{} days (want {min}–{max})",
        tenths / 10,
        tenths % 10
    );
    rule("trips", pass, detail)
}
