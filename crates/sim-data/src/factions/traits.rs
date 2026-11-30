//! Faction traits (Stage 8d, DESIGN.md §7b Federation and Cromdar
//! mechanics): generic behaviours any faction may carry, so no faction is
//! special-cased in code. The Federation's restraint and deterrence,
//! Cromdar's war need, manpower and succession by challenge are values in
//! `factions/factions.toml`; the shared numbers are in `tuning.toml`.

use serde::{Deserialize, Serialize};

use crate::error::Errors;

/// A faction's traits; each is absent (off) unless given.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Traits {
    #[serde(default)]
    pub restraint: Option<Restraint>,
    #[serde(default)]
    pub war_need: Option<WarNeed>,
    #[serde(default)]
    pub manpower: Option<Manpower>,
    /// Leaders who lose a war or look weak are overthrown by the fiercest
    /// rival.
    #[serde(default)]
    pub challenge: bool,
    #[serde(default)]
    pub supplier: Option<Supplier>,
    #[serde(default)]
    pub growth: Option<Growth>,
}

/// Restraint and deterrence (the Federation): it goes to war only once
/// provoked, mobilises before its fleets move, and others believe it
/// stronger than they have seen (its reserve).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Restraint {
    /// Provocation from a faction at which it may declare war on it.
    pub provocation: u32,
    /// Days of mobilisation, drawn, before its fleets move in a war.
    pub mobilise_days: [u32; 2],
    /// Others believe its forces this % of what they have sighted.
    pub deterrence_pct: u32,
}

/// War need (Cromdar): an economy geared to war; peace builds the need,
/// which feeds desperation and lets it go to war without hatred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WarNeed {
    /// Need (0-100) gained per year of peace.
    pub per_year: u32,
    /// Each day at war wears this many days of peace off the need.
    pub war_drain: u32,
    /// At this need or more it declares war on any rival it can beat.
    pub urgent: u32,
    /// Weight of plunder (people on prize worlds) and weakness in choosing
    /// its target.
    pub plunder: i32,
}

/// Manpower (Cromdar): quantity over quality. It builds its cheapest
/// warships, its yards need only part of the goods (conscripts), and its
/// fleets take extra ships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manpower {
    /// % of a class's build goods its yards need.
    pub goods_pct: u32,
    /// Extra ships each of its fleets can hold.
    pub extra_ships: u32,
}

/// War supply (the Merchants): it hires freighters to take war goods to
/// both sides of other factions' wars, and takes most of the profit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Supplier {
    /// Freighters on hire at once for each side.
    pub freighters: u32,
    /// % of a run's profit it takes (the freighter keeps the rest).
    pub share_pct: u32,
    /// A hire that has not delivered by then is over.
    pub hire_days: u32,
}

/// Growth compulsion (the Merchants): after `stall_days` without gaining a
/// world it expands harder and signs pacts it would not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Growth {
    pub stall_days: u32,
    /// Added to its expand drive while stalled.
    pub expand: i32,
    /// Added to how it values any pact while stalled.
    pub pact: i32,
}

/// What provokes a restrained faction (DESIGN.md §7b Federation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProvocationTuning {
    /// Added toward a faction for each of its ships that faction sinks,
    /// each of its worlds that faction takes, a war that faction declares
    /// on it, and one declared on a pact partner.
    pub per_ship: u32,
    pub per_world: u32,
    pub war_on_it: u32,
    pub war_on_partner: u32,
    /// Provocation fades this much a week.
    pub fade_per_week: u32,
}

/// What a world taken in war costs (DESIGN.md §7b Cromdar: occupation has
/// real costs). Applies to every conqueror.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConquestTuning {
    /// % of the world's market stock stripped; the conqueror is paid its
    /// value at the world's prices.
    pub strip_pct: u32,
    /// The conqueror's influence there falls this much a week while the
    /// world resists, for `resist_days`.
    pub resist_per_week: u32,
    pub resist_days: u32,
}

/// When a leader is overthrown, for factions with `challenge`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeTuning {
    /// Desperate (at `desperation.reckless` or more) this many days in a
    /// row is a weak spell that brings a challenge.
    pub weak_days: u32,
    /// A new leader is safe from challenge for this many days.
    pub grace_days: u32,
}

impl Restraint {
    /// `forces` as others believe them: raised by deterrence.
    #[must_use]
    pub fn deterred(&self, forces: u32) -> u32 {
        let raised = u64::from(forces) * u64::from(self.deterrence_pct) / 100;
        u32::try_from(raised).unwrap_or(u32::MAX)
    }
}

impl WarNeed {
    /// The need (0-100) after `peace_days` of accumulated peace.
    #[must_use]
    pub fn need(&self, peace_days: u32) -> u32 {
        let need = u64::from(peace_days) * u64::from(self.per_year) / 365;
        u32::try_from(need.min(100)).unwrap_or(100)
    }
}

impl Manpower {
    /// `amount` of a build good its yards need.
    #[must_use]
    pub fn goods(&self, amount: u64) -> u64 {
        (amount * u64::from(self.goods_pct)).div_ceil(100)
    }
}

/// Faction `id`'s traits are in range.
pub fn check_traits(file: &str, id: &str, t: &Traits, errors: &mut Errors) {
    if let Some(r) = t.restraint {
        let [lo, hi] = r.mobilise_days;
        if r.provocation == 0 || lo > hi || r.deterrence_pct < 100 {
            errors.push(
                file,
                format!(
                    "[factions.{id}.traits] restraint needs provocation above 0, \
                     mobilise_days min <= max and deterrence_pct at least 100"
                ),
            );
        }
    }
    if let Some(n) = t.war_need
        && (n.per_year == 0 || n.urgent > 100 || n.plunder < 0)
    {
        errors.push(
            file,
            format!(
                "[factions.{id}.traits] war_need needs per_year above 0, \
                 urgent 0-100 and plunder at least 0"
            ),
        );
    }
    check_supply(file, id, t, errors);
    if let Some(m) = t.manpower
        && !(1..=100).contains(&m.goods_pct)
    {
        errors.push(
            file,
            format!("[factions.{id}.traits] manpower.goods_pct runs 1-100"),
        );
    }
}

/// Faction `id`'s supply and growth traits are in range.
fn check_supply(file: &str, id: &str, t: &Traits, errors: &mut Errors) {
    if let Some(s) = t.supplier
        && (s.share_pct > 100 || s.hire_days == 0)
    {
        errors.push(
            file,
            format!("[factions.{id}.traits] supplier needs share_pct 0-100 and hire_days above 0"),
        );
    }
    if let Some(g) = t.growth
        && (g.stall_days == 0 || g.expand < 0 || g.pact < 0)
    {
        errors.push(
            file,
            format!(
                "[factions.{id}.traits] growth needs stall_days above 0, \
                 expand and pact at least 0"
            ),
        );
    }
}

/// The shared trait numbers are in range.
pub fn check_trait_tuning(
    file: &str,
    (c, ch): (&ConquestTuning, &ChallengeTuning),
    errors: &mut Errors,
) {
    if c.strip_pct > 100 {
        errors.push(file, "conquest.strip_pct runs 0-100");
    }
    if ch.weak_days == 0 {
        errors.push(file, "challenge.weak_days must be above 0");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn restraint() -> Restraint {
        Restraint {
            provocation: 100,
            mobilise_days: [30, 60],
            deterrence_pct: 150,
        }
    }

    fn need() -> WarNeed {
        WarNeed {
            per_year: 30,
            war_drain: 3,
            urgent: 60,
            plunder: 30,
        }
    }

    fn supplier() -> Supplier {
        Supplier {
            freighters: 2,
            share_pct: 80,
            hire_days: 120,
        }
    }

    fn growth() -> Growth {
        Growth {
            stall_days: 730,
            expand: 20,
            pact: 20,
        }
    }

    #[test]
    fn check_traits_bad_supplier_is_error() {
        let t = Traits {
            supplier: Some(Supplier {
                share_pct: 101,
                ..supplier()
            }),
            ..Traits::default()
        };
        assert_eq!(errors_for(&t), 1);
    }

    #[test]
    fn check_traits_bad_growth_is_error() {
        let t = Traits {
            growth: Some(Growth {
                stall_days: 0,
                ..growth()
            }),
            ..Traits::default()
        };
        assert_eq!(errors_for(&t), 1);
    }

    fn errors_for(t: &Traits) -> usize {
        let mut e = Errors::default();
        check_traits("f", "x", t, &mut e);
        e.into_vec().len()
    }

    #[test]
    fn deterred_raises_by_the_pct() {
        assert_eq!(restraint().deterred(40), 60);
        assert_eq!(restraint().deterred(0), 0);
    }

    #[test]
    fn deterred_does_not_overflow() {
        assert_eq!(restraint().deterred(u32::MAX), u32::MAX);
    }

    #[test]
    fn need_grows_with_peace_and_stops_at_100() {
        assert_eq!(need().need(0), 0);
        assert_eq!(need().need(365), 30);
        assert_eq!(need().need(365 * 2), 60);
        assert_eq!(need().need(u32::MAX), 100);
    }

    #[test]
    fn manpower_goods_rounds_up() {
        let m = Manpower {
            goods_pct: 70,
            extra_ships: 2,
        };
        assert_eq!(m.goods(10), 7);
        assert_eq!(m.goods(1), 1);
        assert_eq!(m.goods(0), 0);
    }

    #[test]
    fn check_traits_none_passes() {
        assert_eq!(errors_for(&Traits::default()), 0);
    }

    #[test]
    fn check_traits_good_values_pass() {
        let t = Traits {
            restraint: Some(restraint()),
            war_need: Some(need()),
            manpower: Some(Manpower {
                goods_pct: 70,
                extra_ships: 2,
            }),
            challenge: true,
            supplier: Some(supplier()),
            growth: Some(growth()),
        };
        assert_eq!(errors_for(&t), 0);
    }

    #[test]
    fn check_traits_bad_restraint_is_error() {
        let mut r = restraint();
        r.mobilise_days = [60, 30];
        let t = Traits {
            restraint: Some(r),
            ..Traits::default()
        };
        assert_eq!(errors_for(&t), 1);
        let t = Traits {
            restraint: Some(Restraint {
                deterrence_pct: 90,
                ..restraint()
            }),
            ..Traits::default()
        };
        assert_eq!(errors_for(&t), 1);
    }

    #[test]
    fn check_traits_bad_war_need_is_error() {
        let t = Traits {
            war_need: Some(WarNeed {
                urgent: 101,
                ..need()
            }),
            ..Traits::default()
        };
        assert_eq!(errors_for(&t), 1);
    }

    #[test]
    fn check_traits_zero_manpower_goods_is_error() {
        let t = Traits {
            manpower: Some(Manpower {
                goods_pct: 0,
                extra_ships: 0,
            }),
            ..Traits::default()
        };
        assert_eq!(errors_for(&t), 1);
    }

    #[test]
    fn check_trait_tuning_out_of_range_is_error() {
        let mut e = Errors::default();
        let c = ConquestTuning {
            strip_pct: 101,
            resist_per_week: 10,
            resist_days: 100,
        };
        let ch = ChallengeTuning {
            weak_days: 0,
            grace_days: 0,
        };
        check_trait_tuning("f", (&c, &ch), &mut e);
        assert_eq!(e.into_vec().len(), 2);
    }
}
