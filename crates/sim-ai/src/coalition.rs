//! Coalitions against a rising power (DESIGN.md §8.1), decided on beliefs:
//! a faction judges every faction's hegemony score from its own sightings
//! (the public rule in `sim_beliefs::hegemony`), joins a coalition against
//! one when willing enough, and leaves only after a while, once that
//! power's score has fallen well below where it joined (stickiness).

use sim_beliefs::hegemony::{self, Measures};

use crate::faction::Outlook;

/// What a faction's coalition looks like from inside, besides the rest of
/// its outlook.
#[derive(Debug, Clone, Copy, Default)]
pub struct CoalitionView<'a> {
    /// The faction it is pledged against, and the day it joined.
    pub pledge: Option<(u8, u32)>,
    /// The power of the last coalition it left, and the day it left.
    pub left: Option<(u8, u32)>,
    /// Its fellow members (pledged against the same power).
    pub allies: &'a [u8],
    /// Factions its allies are at war with (calls to arms).
    pub allied_wars: &'a [u8],
    /// Which systems are chokepoints (public geography).
    pub chokepoints: &'a [bool],
}

/// A change to a faction's coalition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Join { against: u8 },
    Leave,
}

/// Its move this decision, if any: leave when it may and the power has
/// fallen, else join against the power it is most willing to stand
/// against, if willing enough.
#[must_use]
pub fn stance(o: &Outlook) -> Option<Move> {
    let scores = believed_scores(o);
    let c = &o.tuning.coalitions;
    if let Some((against, since)) = o.coalition.pledge {
        let score = scores.get(usize::from(against)).copied().unwrap_or(0);
        let served = o.day.saturating_sub(since) >= c.min_days;
        return (served && score < c.leave_pct).then_some(Move::Leave);
    }
    (0..o.affinity.len())
        .filter_map(|f| u8::try_from(f).ok())
        .filter_map(|f| willingness(o, &scores, f).map(|w| (w, f)))
        .filter(|&(w, _)| w >= c.join_at)
        .max_by_key(|&(w, f)| (w, std::cmp::Reverse(f)))
        .map(|(_, against)| Move::Join { against })
}

/// How willing it is to stand against `f` (`None` for itself, a pact
/// partner, a power below `rise_from_pct`, or one whose coalition it left
/// less than `rejoin_days` ago).
fn willingness(o: &Outlook, scores: &[u32], f: u8) -> Option<i32> {
    let c = &o.tuning.coalitions;
    let score = scores.get(usize::from(f)).copied().unwrap_or(0);
    let cooling = o
        .coalition
        .left
        .is_some_and(|(g, day)| g == f && o.day.saturating_sub(day) < c.rejoin_days);
    if f == o.me || cooling || o.pacts.iter().any(|p| p.with == f) || score < c.rise_from_pct {
        return None;
    }
    let above = i32::try_from(score - c.rise_from_pct).unwrap_or(0);
    let near = if crate::war::prizes(o, f).is_empty() {
        0
    } else {
        c.proximity
    };
    let dislike = (-o.affinity.get(usize::from(f)).copied().unwrap_or(0)).max(0) / 2;
    let desperate = i32::try_from(o.desperation.min(100)).unwrap_or(0) / 4;
    Some(above * c.per_point + near + dislike + desperate)
}

/// Every faction's hegemony score as it believes it, %: people and levy on
/// worlds it believes each holds, believed fleet strength (its own known
/// exactly), and chokepoint systems where each is believed to hold the
/// most worlds; independent worlds count in the totals.
#[must_use]
pub fn believed_scores(o: &Outlook) -> Vec<u32> {
    let n = o.affinity.len();
    let mut all = vec![Measures::default(); n + 1];
    let forces = crate::war::believed_forces(o);
    for (f, m) in all.iter_mut().enumerate().take(n) {
        m.strength = u64::from(forces.get(f).copied().unwrap_or(0));
    }
    all[usize::from(o.me)].strength = u64::from(o.strength);
    let systems = o.coalition.chokepoints.len();
    let mut held = vec![vec![0u32; n + 1]; systems];
    for s in o.known.iter().flatten() {
        let ruler = believed_ruler(o, &s.influence).unwrap_or(n);
        all[ruler].people += s.people;
        all[ruler].levy += o.tuning.levy(s.people, s.met_pct);
        if let Some(counts) = held.get_mut(usize::from(s.system)) {
            counts[ruler] += 1;
        }
    }
    for (sys, counts) in held.iter().enumerate() {
        if o.coalition.chokepoints[sys] {
            all[top(counts).unwrap_or(n)].chokepoints += 1;
        }
    }
    let mut scores = hegemony::scores(&all, &o.tuning.hegemony);
    scores.truncate(n);
    scores
}

/// The faction a sighting shows in control (at the control line or more).
fn believed_ruler(o: &Outlook, influence: &[u16]) -> Option<usize> {
    influence
        .iter()
        .position(|&i| u32::from(i) >= o.tuning.influence.control)
}

/// The index with the most worlds, if above 0 and not tied.
fn top(counts: &[u32]) -> Option<usize> {
    let best = counts.iter().copied().max().filter(|&m| m > 0)?;
    let mut at = counts
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c == best)
        .map(|(i, _)| i);
    let first = at.next()?;
    at.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests;
