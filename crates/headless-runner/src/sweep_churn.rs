//! Churn over one seed's run, for the sweep (Stage 8d, DESIGN.md §4
//! criterion 4: churn without chaos): a steady flow of wars, broken pacts
//! and coalitions joined, counted per full decade. Fates (collapse,
//! absorption, remnants) join the count in Stage 8e.

use sim_core::Sim;
use sim_core::event::EventId;
use sim_core::history::TICKS_PER_DECADE;

/// Event codes counted as churn (`EventKind::code`): wars declared, pacts
/// broken, coalitions joined.
const CHURN: [u64; 3] = [52, 48, 60];

/// Churn per full decade of one run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChurnRow {
    /// Events per decade, oldest first (full decades only).
    pub decades: Vec<u64>,
}

impl ChurnRow {
    /// The churn of `sim`'s first `years` years, per full decade.
    #[must_use]
    pub fn of(sim: &Sim, years: u64) -> Self {
        let full = usize::try_from(years / 10).unwrap_or(0);
        let mut decades = vec![0u64; full];
        for d in &sim.history().decades {
            let n: u64 = d
                .counts
                .iter()
                .filter(|(c, _)| CHURN.contains(c))
                .map(|(_, n)| n)
                .sum();
            if let Some(slot) = decades.get_mut(usize::try_from(d.decade).unwrap_or(usize::MAX)) {
                *slot += n;
            }
        }
        for e in sim.log().since(EventId(0)) {
            if CHURN.contains(&e.kind.code()) {
                let d = usize::try_from(e.tick.0 / TICKS_PER_DECADE).unwrap_or(usize::MAX);
                if let Some(slot) = decades.get_mut(d) {
                    *slot += 1;
                }
            }
        }
        Self { decades }
    }

    /// Mean events per decade, in tenths.
    #[must_use]
    pub fn mean_x10(&self) -> u64 {
        let total: u64 = self.decades.iter().sum();
        (total * 10)
            .checked_div(self.decades.len() as u64)
            .unwrap_or(0)
    }

    /// The quietest and busiest decades.
    #[must_use]
    pub fn range(&self) -> (u64, u64) {
        let lo = self.decades.iter().min().copied().unwrap_or(0);
        let hi = self.decades.iter().max().copied().unwrap_or(0);
        (lo, hi)
    }

    /// For the seeds table: mean per decade (tenths), quietest, busiest.
    #[must_use]
    pub fn csv_fields(&self) -> String {
        let (lo, hi) = self.range();
        format!("{},{lo},{hi}", self.mean_x10())
    }
}

/// Churn across seeds, as one line: each seed's mean per decade, its
/// quietest and its busiest decade (min/median/max over seeds).
#[must_use]
pub fn line(rows: &[ChurnRow]) -> String {
    let stats = |f: &dyn Fn(&ChurnRow) -> u64| {
        let mut v: Vec<u64> = rows.iter().map(f).collect();
        v.sort_unstable();
        let mid = v.get(v.len() / 2).copied().unwrap_or(0);
        format!(
            "{}/{mid}/{}",
            v.first().copied().unwrap_or(0),
            v.last().copied().unwrap_or(0)
        )
    };
    format!(
        "churn    wars + broken pacts + coalitions per decade (min/median/max over seeds): mean x10 {}, quietest decade {}, busiest decade {}",
        stats(&|r| r.mean_x10()),
        stats(&|r| r.range().0),
        stats(&|r| r.range().1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(decades: &[u64]) -> ChurnRow {
        ChurnRow {
            decades: decades.to_vec(),
        }
    }

    #[test]
    fn mean_x10_averages_the_decades() {
        assert_eq!(row(&[2, 3, 4]).mean_x10(), 30);
        assert_eq!(row(&[1, 2]).mean_x10(), 15);
    }

    #[test]
    fn mean_x10_with_no_decades_is_zero() {
        assert_eq!(row(&[]).mean_x10(), 0);
    }

    #[test]
    fn range_finds_quietest_and_busiest() {
        assert_eq!(row(&[5, 1, 9]).range(), (1, 9));
        assert_eq!(row(&[]).range(), (0, 0));
    }

    #[test]
    fn csv_fields_in_header_order() {
        assert_eq!(row(&[2, 4]).csv_fields(), "30,2,4");
    }

    #[test]
    fn line_shows_min_median_max() {
        let l = line(&[row(&[1]), row(&[3]), row(&[5])]);
        assert!(l.contains("mean x10 10/30/50"), "{l}");
    }

    #[test]
    fn of_a_short_run_has_no_full_decade() {
        let c = sim_data::Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(sim_core::GenConfig::with_seed(1), &c).unwrap_or_else(|e| panic!("{e}"));
        assert!(ChurnRow::of(&sim, 5).decades.is_empty());
        assert_eq!(ChurnRow::of(&sim, 20).decades, vec![0, 0]);
    }
}
