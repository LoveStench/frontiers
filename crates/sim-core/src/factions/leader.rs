//! Leaders (DESIGN.md §7b leaders, §14c): drawn per seed from a faction's
//! archetypes, they tilt its drives while they rule. Each rules for a drawn
//! lifespan and is then succeeded (death by age always brings a successor):
//! the strongest of a few candidates, unless the faction is desperate, when
//! any of them may take over.

use serde::{Deserialize, Serialize};
use sim_beliefs::rng::RngStream;
use sim_data::factions::{FactionTuning, LeaderDef};

use crate::hash::StateHasher;

/// Days in a year, for lifespans.
const YEAR_DAYS: u32 = 365;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leader {
    /// Index into the faction's archetypes, and into that archetype's names.
    pub archetype: u16,
    pub name: u16,
    /// Added to the drives (expand, consolidate, pact) while they rule.
    pub tilt: [i32; 3],
    /// 0-100; scales how much each action achieves (50% to 150%).
    pub strength: u32,
    pub since_day: u32,
    /// The day they die of age.
    pub until_day: u32,
}

impl Leader {
    /// A new leader from `defs`, taking over on `today`.
    #[must_use]
    pub fn draw(rng: &mut RngStream, defs: &[LeaderDef], today: u32, t: &FactionTuning) -> Self {
        let archetype = rng.below(defs.len().max(1) as u64);
        let def = defs.get(usize::try_from(archetype).unwrap_or(0));
        let names = def.map_or(1, |d| d.names.len().max(1));
        let name = rng.below(names as u64);
        let mut tilt = [0; 3];
        for (out, t) in tilt.iter_mut().zip(def.map_or([0; 3], |d| d.tilt.all())) {
            let size = i32::try_from(rng.below(u64::from(t.unsigned_abs()) + 1)).unwrap_or(0);
            *out = size * t.signum();
        }
        let strength = u32::try_from(rng.below(101)).unwrap_or(50);
        let years = crate::galaxy::range(rng, t.leaders.lifespan_years);
        let extra = u32::try_from(rng.below(u64::from(YEAR_DAYS))).unwrap_or(0);
        Self {
            archetype: u16::try_from(archetype).unwrap_or(0),
            name: u16::try_from(name).unwrap_or(0),
            tilt,
            strength,
            since_day: today,
            until_day: today + years * YEAR_DAYS + extra,
        }
    }

    /// The successor: the strongest of `candidates` drawn (the first on a
    /// tie), or the first drawn if the faction is `desperate`.
    #[must_use]
    pub fn succeed(
        rng: &mut RngStream,
        defs: &[LeaderDef],
        today: u32,
        t: &FactionTuning,
        desperate: bool,
    ) -> Self {
        let n = t.leaders.candidates.max(1);
        let pool: Vec<Self> = (0..n).map(|_| Self::draw(rng, defs, today, t)).collect();
        if desperate {
            return pool[0];
        }
        let best = pool.iter().map(|l| l.strength).max().unwrap_or(0);
        pool.into_iter()
            .find(|l| l.strength == best)
            .unwrap_or_else(|| Self::draw(rng, defs, today, t))
    }

    /// A challenger who overthrows the leader: the fiercest of the drawn
    /// candidates (most expand tilt less pact tilt; the first on a tie).
    /// Tilts stay inside the archetypes' bounds, so challenges never
    /// ratchet a faction to extremes.
    #[must_use]
    pub fn challenger(
        rng: &mut RngStream,
        defs: &[LeaderDef],
        today: u32,
        t: &FactionTuning,
    ) -> Self {
        let n = t.leaders.candidates.max(1);
        let pool: Vec<Self> = (0..n).map(|_| Self::draw(rng, defs, today, t)).collect();
        let fierce = |l: &Self| l.tilt[0] - l.tilt[2];
        let best = pool.iter().map(fierce).max().unwrap_or(0);
        pool.into_iter()
            .find(|l| fierce(l) == best)
            .unwrap_or_else(|| Self::draw(rng, defs, today, t))
    }

    /// `amount` scaled by strength: 50% for the weakest, 150% the strongest.
    #[must_use]
    pub fn scale(&self, amount: u32) -> u32 {
        amount * (50 + self.strength.min(100)) / 100
    }

    /// The leader's display name, from the archetype's names.
    #[must_use]
    pub fn name<'a>(&self, defs: &'a [LeaderDef]) -> &'a str {
        defs.get(usize::from(self.archetype))
            .and_then(|d| d.names.get(usize::from(self.name)))
            .map_or("?", String::as_str)
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.archetype) << 16 | u64::from(self.name));
        h.write_u64(u64::from(self.strength));
        h.write_u64(u64::from(self.since_day) << 32 | u64::from(self.until_day));
        for t in self.tilt {
            h.write_u64(u64::from(t.unsigned_abs()) << 1 | u64::from(t < 0));
        }
    }
}

#[cfg(test)]
mod tests {
    use sim_beliefs::rng::StreamKey;
    use sim_data::Content;

    use super::*;

    fn content() -> Content {
        Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn rng(i: u64) -> RngStream {
        RngStream::derive(
            3,
            StreamKey {
                subsystem: 99,
                index: i,
            },
        )
    }

    #[test]
    fn draw_keeps_tilt_within_the_archetype_and_its_sign() {
        let c = content();
        let defs = &c.factions["federation"].leaders;
        for i in 0..50 {
            let l = Leader::draw(&mut rng(i), defs, 0, &c.faction_tuning);
            let def = &defs[usize::from(l.archetype)];
            for (t, max) in l.tilt.iter().zip(def.tilt.all()) {
                assert!(t.abs() <= max.abs() && (*t == 0 || t.signum() == max.signum()));
            }
        }
    }

    #[test]
    fn draw_lives_within_the_lifespan() {
        let c = content();
        let [lo, hi] = c.faction_tuning.leaders.lifespan_years;
        let l = Leader::draw(
            &mut rng(1),
            &c.factions["cromdar"].leaders,
            100,
            &c.faction_tuning,
        );
        assert!(l.until_day >= 100 + lo * YEAR_DAYS && l.until_day < 100 + (hi + 1) * YEAR_DAYS);
        assert_eq!(l.since_day, 100);
    }

    #[test]
    fn succeed_picks_the_strongest_candidate() {
        let c = content();
        let defs = &c.factions["merchants"].leaders;
        let t = &c.faction_tuning;
        let mut r = rng(4);
        let mut copy = r.clone();
        let chosen = Leader::succeed(&mut r, defs, 0, t, false);
        let pool: Vec<Leader> = (0..t.leaders.candidates)
            .map(|_| Leader::draw(&mut copy, defs, 0, t))
            .collect();
        assert_eq!(
            chosen.strength,
            pool.iter().map(|l| l.strength).max().unwrap_or(0)
        );
    }

    #[test]
    fn succeed_when_desperate_takes_the_first_candidate() {
        let c = content();
        let defs = &c.factions["merchants"].leaders;
        let t = &c.faction_tuning;
        let mut r = rng(4);
        let mut copy = r.clone();
        let chosen = Leader::succeed(&mut r, defs, 0, t, true);
        assert_eq!(chosen, Leader::draw(&mut copy, defs, 0, t));
    }

    #[test]
    fn challenger_is_the_fiercest_candidate() {
        let c = content();
        let defs = &c.factions["cromdar"].leaders;
        let t = &c.faction_tuning;
        for i in 0..20 {
            let mut r = rng(i);
            let mut copy = r.clone();
            let chosen = Leader::challenger(&mut r, defs, 5, t);
            let pool: Vec<Leader> = (0..t.leaders.candidates)
                .map(|_| Leader::draw(&mut copy, defs, 5, t))
                .collect();
            let fierce = |l: &Leader| l.tilt[0] - l.tilt[2];
            let best = pool.iter().map(fierce).max().unwrap_or(0);
            assert_eq!(fierce(&chosen), best);
            assert_eq!(
                chosen,
                *pool.iter().find(|l| fierce(l) == best).unwrap_or(&chosen)
            );
            assert_eq!(chosen.since_day, 5);
        }
    }

    #[test]
    fn scale_runs_from_half_to_one_and_a_half() {
        let mut l = Leader::draw(
            &mut rng(0),
            &content().factions["cromdar"].leaders,
            0,
            &content().faction_tuning,
        );
        l.strength = 0;
        assert_eq!(l.scale(100), 50);
        l.strength = 100;
        assert_eq!(l.scale(100), 150);
    }

    #[test]
    fn name_reads_from_the_archetype() {
        let c = content();
        let defs = &c.factions["federation"].leaders;
        let l = Leader::draw(&mut rng(2), defs, 0, &c.faction_tuning);
        assert!(
            defs[usize::from(l.archetype)]
                .names
                .iter()
                .any(|n| n == l.name(defs))
        );
    }
}
