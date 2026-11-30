//! Internal strife and the favours that soften it (DESIGN.md §8.1): strife
//! begins when a faction becomes the hegemon and lasts, through the end of
//! its hegemony, until its score falls below `strife_until_pct`; meanwhile
//! its far worlds lose influence weekly, less what it pays to keep.

use serde::{Deserialize, Serialize};
use sim_ai::favours::{self, FarWorld, FavourOutlook};

use super::day::Ground;
use super::{Faction, realm};
use crate::economy::Economy;
use crate::event::EventKind;
use crate::hash::StateHasher;

/// What a faction has spent on favours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loyalty {
    /// This strife, and ever.
    pub spent: u64,
    pub total: u64,
    stage: Stage,
}

/// Where a strife's favours stand, so each strife makes at most one
/// headline for beginning to hold its worlds and one for failing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Stage {
    #[default]
    NotYet,
    Holding,
    Failed,
}

impl Loyalty {
    /// Records a week's favours; returns a headline when they first hold
    /// its worlds, or first fail to after that.
    fn week(&mut self, me: u8, f: &favours::Favours) -> Option<EventKind> {
        self.spent = self.spent.saturating_add(f.cost);
        self.total = self.total.saturating_add(f.cost);
        match self.stage {
            Stage::NotYet if f.holding() => {
                self.stage = Stage::Holding;
                Some(EventKind::FavoursBegan { faction: me })
            }
            Stage::Holding if f.wanted > 0 && !f.holding() => {
                self.stage = Stage::Failed;
                Some(EventKind::FavoursFailed {
                    faction: me,
                    spent: self.spent,
                })
            }
            _ => None,
        }
    }

    /// Strife is over: the next one starts afresh.
    fn strife_over(&mut self) {
        self.spent = 0;
        self.stage = Stage::NotYet;
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(self.spent);
        h.write_u64(self.total);
        h.write_u64(self.stage as u64);
    }
}

/// A week of strife for every faction.
pub fn weekly(
    factions: &mut [Faction],
    economy: &mut Economy,
    control: &[u8],
    g: &Ground,
    events: &mut Vec<EventKind>,
) {
    let h = &g.tuning.hegemony;
    let today = economy.day;
    for (f, faction) in factions.iter_mut().enumerate() {
        let me = u8::try_from(f).unwrap_or(u8::MAX);
        let score = g.hegemony.get(f).copied().unwrap_or(0);
        if let Some(since) = in_strife(faction, me, score, g) {
            let years = today.saturating_sub(since) / 365;
            let loss = h.strife(score, years);
            events.extend(ease(faction, economy, (control, me), (loss, years), g));
            wear(faction, economy, (control, me), loss, g);
        }
        faction
            .seceded
            .retain(|&(_, day)| today.saturating_sub(day) < h.secession_days);
    }
}

/// Starts or ends faction `me`'s strife; the day it began, while it lasts.
fn in_strife(faction: &mut Faction, me: u8, score: u32, g: &Ground) -> Option<u32> {
    if let Some((_, since)) = g.hegemon.filter(|&(x, _)| x == me) {
        faction.strife_since.get_or_insert(since);
    }
    if score < g.tuning.hegemony.strife_until_pct {
        faction.strife_since = None;
        faction.loyalty.strife_over();
    }
    faction.strife_since
}

/// Pays for favours, shoring up far worlds before strife wears them down.
/// Favours never exceed the week's loss, so influence never ends up higher.
fn ease(
    faction: &mut Faction,
    economy: &mut Economy,
    (control, me): (&[u8], u8),
    (loss, years): (u32, u32),
    g: &Ground,
) -> Option<EventKind> {
    let far: Vec<FarWorld> = realm::far_worlds(economy, (control, g.cores), (me, faction.hub))
        .into_iter()
        .filter_map(|w| {
            Some(FarWorld {
                world: u16::try_from(w).ok()?,
                influence: economy.worlds[w].influence[usize::from(me)],
                people: faction.beliefs.worlds[w].as_ref().map_or(0, |s| s.people),
            })
        })
        .collect();
    let bought = favours::buy(&FavourOutlook {
        far: &far,
        loss,
        years,
        spendable: faction.spendable(),
        keenness: faction.favours,
        tuning: &g.tuning.favours,
    });
    faction.treasury = faction.treasury.saturating_sub(bought.cost);
    for &(w, points) in &bought.eased {
        let inf = &mut economy.worlds[usize::from(w)].influence[usize::from(me)];
        *inf = inf.saturating_add(u16::try_from(points).unwrap_or(u16::MAX));
    }
    faction.loyalty.week(me, &bought)
}

/// Strife takes `loss` from every far world; those it breaks away secede.
fn wear(
    faction: &mut Faction,
    economy: &mut Economy,
    (control, me): (&[u8], u8),
    loss: u32,
    g: &Ground,
) {
    let today = economy.day;
    let gone = realm::strife(
        economy,
        (control, g.cores),
        (me, faction.hub),
        (loss, g.tuning),
    );
    faction.seceded.extend(gone.into_iter().map(|w| (w, today)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bought(points: u64, wanted: u64, cost: u64) -> favours::Favours {
        favours::Favours {
            points,
            wanted,
            cost,
            ..favours::Favours::default()
        }
    }

    #[test]
    fn week_adds_up_spending_for_the_strife_and_ever() {
        let mut l = Loyalty::default();
        l.week(0, &bought(10, 10, 800));
        l.week(0, &bought(10, 10, 800));
        l.strife_over();
        l.week(0, &bought(10, 10, 50));
        assert_eq!((l.spent, l.total), (50, 1650));
    }

    #[test]
    fn week_headlines_once_for_holding_and_once_for_failing() {
        let mut l = Loyalty::default();
        let began = Some(EventKind::FavoursBegan { faction: 2 });
        let failed = Some(EventKind::FavoursFailed {
            faction: 2,
            spent: 900,
        });
        assert_eq!(l.week(2, &bought(5, 10, 800)), began);
        assert_eq!(l.week(2, &bought(5, 10, 0)), None);
        assert_eq!(l.week(2, &bought(4, 10, 100)), failed);
        assert_eq!(l.week(2, &bought(9, 10, 0)), None);
        assert_eq!(l.week(2, &bought(1, 10, 0)), None);
    }

    #[test]
    fn week_too_poor_to_hold_anything_makes_no_headline() {
        let mut l = Loyalty::default();
        assert_eq!(l.week(0, &bought(1, 10, 80)), None);
        assert_eq!(l.week(0, &bought(0, 10, 0)), None);
    }

    #[test]
    fn week_with_nothing_to_hold_is_not_failing() {
        let mut l = Loyalty::default();
        l.week(0, &bought(5, 10, 1));
        assert_eq!(l.week(0, &bought(0, 0, 0)), None);
        assert_eq!(l.stage, Stage::Holding);
    }

    #[test]
    fn strife_over_lets_the_next_strife_headline_again() {
        let mut l = Loyalty::default();
        l.week(0, &bought(5, 10, 1));
        l.strife_over();
        assert!(l.week(0, &bought(5, 10, 1)).is_some());
    }
}
