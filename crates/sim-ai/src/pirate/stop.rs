//! A pack stopping a ship (DESIGN.md §7b physical pirates, Draft 70): the
//! chance it catches one, the odds of escaping it, and what a crew does.
//! Everything here is public rules and what the crew sees of the pack.

use sim_data::fleets::{EscapeTuning, PackTuning};

/// The chance (%) a pack of `ships` stops a ship whose hold is `fill_pct`
/// full; `patrolled` when a faction fleet is in the system. An empty hold
/// is never stopped.
#[must_use]
pub fn catch_pct(t: &PackTuning, ships: u32, fill_pct: u32, patrolled: bool) -> u32 {
    if fill_pct == 0 || ships == 0 {
        return 0;
    }
    let full = ships
        .saturating_mul(t.catch_per_ship_pct)
        .min(t.catch_max_pct);
    let fill = fill_pct.min(100);
    let share = t.light_hold_pct + (100 - t.light_hold_pct.min(100)) * fill / 100;
    let chance = full * share.min(100) / 100;
    if patrolled {
        chance * t.patrol_pct / 100
    } else {
        chance
    }
}

/// The odds (%) of escaping `ships` pirates with a hold `fill_pct` full,
/// having dumped `dumped_pct` of it.
#[must_use]
pub fn escape_pct(t: &EscapeTuning, ships: u32, fill_pct: u32, dumped_pct: u32) -> u32 {
    let extra = ships.saturating_sub(1).saturating_mul(t.per_ship_pct);
    let left = fill_pct.min(100) * (100 - dumped_pct.min(100)) / 100;
    let full = t.full_hold_pct * left / 100;
    let bonus = t.dump_bonus_pct * dumped_pct.min(100) / 100;
    let odds = i64::from(t.base_pct) - i64::from(extra) - i64::from(full) + i64::from(bonus);
    let odds = u32::try_from(odds.max(0)).unwrap_or(0);
    odds.clamp(t.min_pct, t.max_pct)
}

/// What a stopped crew does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Pays the toll (only when one was asked).
    Pay,
    Surrender,
    Run,
    DumpAndRun,
}

/// What a stopped crew weighs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop {
    /// Whether a toll was asked (else only the escape choices are open).
    pub asked: bool,
    /// Its cargo's value at base prices.
    pub value: u64,
    pub ships: u32,
    pub fill_pct: u32,
    /// Toll and surrender shares (%) of each lot.
    pub toll_pct: u32,
    pub surrender_pct: u32,
}

/// The choice with the least expected loss, counting the ship and lives as
/// `ship_worth`; on a tie the safer one (pay, surrender, run, dump).
#[must_use]
pub fn choose(t: &EscapeTuning, s: &Stop) -> Choice {
    let safe = if s.asked {
        (
            Choice::Pay,
            u128::from(s.value) * u128::from(s.toll_pct) * 100,
        )
    } else {
        (
            Choice::Surrender,
            u128::from(s.value) * u128::from(s.surrender_pct) * 100,
        )
    };
    let mut options = vec![safe];
    if s.asked {
        let cost = u128::from(s.value) * u128::from(s.surrender_pct) * 100;
        options.push((Choice::Surrender, cost));
    }
    options.push((Choice::Run, run_cost(t, s, 0)));
    options.push((Choice::DumpAndRun, run_cost(t, s, t.dump_share_pct)));
    let best = options.iter().min_by_key(|o| o.1).copied();
    best.map_or(safe.0, |o| o.0)
}

/// Expected loss of running after dumping `dump_pct` of each lot, in
/// credits x 10,000.
fn run_cost(t: &EscapeTuning, s: &Stop, dump_pct: u32) -> u128 {
    let dump = u128::from(dump_pct.min(100));
    let value = u128::from(s.value);
    let dumped = value * dump * 100;
    let left = value * (100 - dump) / 100;
    let fail = u128::from(100 - escape_pct(t, s.ships, s.fill_pct, dump_pct).min(100));
    let take = u128::from(t.fail_take_pct.min(100));
    let wreck = left * (100 - take) / 100 + u128::from(t.ship_worth);
    let failed = left * take + u128::from(t.destroy_pct) * wreck;
    dumped + fail * failed
}

#[cfg(test)]
mod tests;
