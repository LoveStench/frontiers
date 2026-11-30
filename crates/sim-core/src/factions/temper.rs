//! A faction's temper (Stage 8d, DESIGN.md §7b Federation and Cromdar):
//! what its traits keep track of. Provocation toward each faction and
//! mobilisation (restraint); peace counted toward war need; worlds taken in
//! war, which resist; how each war is going and weak spells (succession by
//! challenge). Events feed it (`react`); it moves daily and weekly.

use serde::{Deserialize, Serialize};
use sim_data::factions::{FactionTuning, Growth, Traits};

use crate::economy::Economy;
use crate::hash::StateHasher;

/// Provocation never grows past this (old wrongs still fade in time).
const PROVOCATION_MAX: u32 = 1000;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Temper {
    /// Provocation toward each faction, by index (restraint).
    pub provocation: Vec<u32>,
    /// Its fleets hold position until this day (mobilisation).
    pub mobilised_on: u32,
    /// Days of peace counted toward war need.
    pub peace_days: u32,
    /// Worlds it took in war, with the day taken; they resist a while.
    pub conquests: Vec<(u16, u32)>,
    /// In each of its wars: (enemy, worlds taken from it less worlds lost).
    pub war_gains: Vec<(u8, i32)>,
    /// Desperate days in a row.
    pub weak_days: u32,
    /// It lost a war; its leader faces a challenge.
    pub lost_war: bool,
    /// The day it last gained a world (growth).
    pub grown_on: u32,
}

impl Temper {
    #[must_use]
    pub fn new(factions: usize) -> Self {
        Self {
            provocation: vec![0; factions],
            ..Self::default()
        }
    }

    /// Its war need (0-100); 0 without the trait.
    #[must_use]
    pub fn war_need(&self, traits: &Traits) -> u32 {
        traits.war_need.map_or(0, |n| n.need(self.peace_days))
    }

    /// Whether it is still mobilising on `today` (fleets hold position).
    #[must_use]
    pub fn mobilising(&self, today: u32) -> bool {
        today < self.mobilised_on
    }

    /// Its growth compulsion, if it has stalled by `today`.
    #[must_use]
    pub fn stalled(&self, traits: &Traits, today: u32) -> Option<Growth> {
        let days = today.saturating_sub(self.grown_on);
        traits.growth.filter(|g| days >= g.stall_days)
    }

    /// Adds `amount` provocation toward faction `by`.
    pub fn provoke(&mut self, by: u8, amount: u32) {
        if let Some(p) = self.provocation.get_mut(usize::from(by)) {
            *p = p.saturating_add(amount).min(PROVOCATION_MAX);
        }
    }

    /// A day: peace builds war need, each day at war wears `war_drain` days
    /// off it; a desperate day lengthens a weak spell.
    pub fn daily(&mut self, traits: &Traits, at_war: bool, desperate: bool) {
        if let Some(n) = traits.war_need {
            self.peace_days = if at_war {
                self.peace_days.saturating_sub(n.war_drain)
            } else {
                self.peace_days.saturating_add(1)
            };
        }
        self.weak_days = if desperate {
            self.weak_days.saturating_add(1)
        } else {
            0
        };
    }

    /// Whether its leader (ruling since `since`) faces a challenge on
    /// `today`: it has the trait, the leader is past their grace, and the
    /// faction lost a war or is in a long weak spell.
    #[must_use]
    pub fn challenge_due(
        &self,
        traits: &Traits,
        since: u32,
        today: u32,
        t: &FactionTuning,
    ) -> bool {
        let c = &t.challenge;
        traits.challenge
            && today.saturating_sub(since) >= c.grace_days
            && (self.lost_war || self.weak_days >= c.weak_days)
    }

    /// After a challenge: the slate is clean for the new leader.
    pub fn challenged(&mut self) {
        self.lost_war = false;
        self.weak_days = 0;
    }

    /// A week: provocation fades; each conquest `me` still holds and that
    /// is still resisting costs it influence there; the rest are forgotten.
    pub fn weekly(&mut self, economy: &mut Economy, (control, me): (&[u8], u8), t: &FactionTuning) {
        let today = economy.day;
        for p in &mut self.provocation {
            *p = p.saturating_sub(t.provocation.fade_per_week);
        }
        let c = &t.conquest;
        self.conquests.retain(|&(w, day)| {
            control.get(usize::from(w)) == Some(&me) && today.saturating_sub(day) < c.resist_days
        });
        let fall = u16::try_from(c.resist_per_week).unwrap_or(u16::MAX);
        for &(w, _) in &self.conquests {
            if let Some(inf) = economy.worlds[usize::from(w)]
                .influence
                .get_mut(usize::from(me))
            {
                *inf = inf.saturating_sub(fall);
            }
        }
    }

    /// `amount` worlds taken from (positive) or lost to (negative) `enemy`
    /// in their war.
    pub fn war_swing(&mut self, enemy: u8, amount: i32) {
        match self.war_gains.iter_mut().find(|(e, _)| *e == enemy) {
            Some((_, n)) => *n += amount,
            None => self.war_gains.push((enemy, amount)),
        }
    }

    /// Its war with `enemy` ended: lost if it lost more worlds than it took.
    pub fn war_ended(&mut self, enemy: u8) {
        if let Some(i) = self.war_gains.iter().position(|(e, _)| *e == enemy) {
            let (_, net) = self.war_gains.remove(i);
            self.lost_war |= net < 0;
        }
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        for p in &self.provocation {
            h.write_u64(u64::from(*p));
        }
        h.write_u64(u64::from(self.mobilised_on) << 32 | u64::from(self.peace_days));
        for &(w, day) in &self.conquests {
            h.write_u64(u64::from(w) << 32 | u64::from(day));
        }
        for &(e, n) in &self.war_gains {
            h.write_u64(u64::from(e) << 32 | u64::from(n.unsigned_abs()) << 1 | u64::from(n < 0));
        }
        h.write_u64(u64::from(self.weak_days) << 1 | u64::from(self.lost_war));
        h.write_u64(u64::from(self.grown_on));
    }
}

#[cfg(test)]
mod tests;
