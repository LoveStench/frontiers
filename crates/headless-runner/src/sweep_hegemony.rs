//! Hegemony over one seed's run, for the sweep (Stage 8d, DESIGN.md §4
//! criterion 3): where a faction becomes the hegemon, its hegemony should
//! end within about 20-40 years. A hegemony is judged once it ends or has
//! run `OVERDUE_YEARS`; one still running and younger than that at the end
//! of the run is left undecided.

use sim_core::Sim;

/// A hegemony lasting this many years or more is overdue.
pub const OVERDUE_YEARS: u32 = 40;
/// Across seeds, at least this % of judged hegemonies must end in time.
pub const ON_TIME_MIN_PCT: u64 = 80;

const DAYS_PER_YEAR: u32 = 365;

/// Watches the hegemon day by day.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HegemonyTally {
    pub began: u64,
    pub on_time: u64,
    pub overdue: u64,
    pub longest_days: u32,
    /// The highest true score any faction reached, %.
    pub top_score: u32,
    /// Credits all factions spent on favours over the run (`with_money`).
    pub favours: u64,
    /// Factions absorbed, collapsed or returned (`with_money`).
    pub fates: u64,
    /// The richest faction's treasury at the end (`with_money`).
    pub richest: u64,
    current: Option<(u8, u32)>,
    today: u32,
}

impl HegemonyTally {
    /// Records today's hegemon and top score.
    pub fn daily(&mut self, sim: &Sim) {
        let w = sim.hegemony();
        self.top_score = self
            .top_score
            .max(w.scores.iter().copied().max().unwrap_or(0));
        self.observe(w.hegemon, sim.economy().day);
    }

    /// Records the hegemon (and the day it began) as of `today`.
    pub fn observe(&mut self, now: Option<(u8, u32)>, today: u32) {
        self.today = today;
        if now == self.current {
            return;
        }
        if let Some((_, since)) = self.current {
            self.judge(today.saturating_sub(since));
        }
        if now.is_some() {
            self.began += 1;
        }
        self.current = now;
    }

    /// Hegemonies judged so far, counting one still running past overdue.
    #[must_use]
    pub fn finished(mut self) -> Self {
        if let Some((_, since)) = self.current.take() {
            let days = self.today.saturating_sub(since);
            self.longest_days = self.longest_days.max(days);
            if days >= OVERDUE_YEARS * DAYS_PER_YEAR {
                self.overdue += 1;
            }
        }
        self
    }

    /// Adds the run's favours, its fates and the richest treasury at its end.
    #[must_use]
    pub fn with_money(mut self, sim: &Sim) -> Self {
        let factions = sim.factions();
        self.favours = factions.iter().map(|f| f.loyalty.total).sum();
        self.fates = crate::sweep_factions::count_all(sim, &[70, 71, 72]);
        self.richest = factions.iter().map(|f| f.treasury).max().unwrap_or(0);
        self
    }

    /// The tally for the seeds table, in the order of its header
    /// (hegemonies to fates).
    #[must_use]
    pub fn csv_fields(&self) -> String {
        format!(
            "{},{},{},{},{},{},{},{}",
            self.began,
            self.on_time,
            self.overdue,
            self.longest_days,
            self.top_score,
            self.favours,
            self.richest,
            self.fates
        )
    }

    fn judge(&mut self, days: u32) {
        self.longest_days = self.longest_days.max(days);
        if days >= OVERDUE_YEARS * DAYS_PER_YEAR {
            self.overdue += 1;
        } else {
            self.on_time += 1;
        }
    }
}

/// Hegemony across seeds, as one line.
#[must_use]
pub fn line(tallies: &[HegemonyTally]) -> String {
    let sum = |f: fn(&HegemonyTally) -> u64| tallies.iter().map(f).sum::<u64>();
    let seeds = tallies.iter().filter(|t| t.began > 0).count();
    let longest = tallies.iter().map(|t| t.longest_days).max().unwrap_or(0);
    let mut top: Vec<u32> = tallies.iter().map(|t| t.top_score).collect();
    top.sort_unstable();
    format!(
        "hegemony {} began in {seeds} seeds: {} ended within {OVERDUE_YEARS} years, {} overdue; longest {:.1} years; top score (median/max) {}%/{}%",
        sum(|t| t.began),
        sum(|t| t.on_time),
        sum(|t| t.overdue),
        f64::from(longest) / f64::from(DAYS_PER_YEAR),
        top.get(top.len() / 2).copied().unwrap_or(0),
        top.last().copied().unwrap_or(0),
    )
}

/// Favours and hoards across seeds, as one line.
#[must_use]
pub fn money_line(tallies: &[HegemonyTally]) -> String {
    let spent: Vec<u64> = tallies.iter().map(|t| t.favours).collect();
    let mut rich: Vec<u64> = tallies.iter().map(|t| t.richest).collect();
    rich.sort_unstable();
    let fates: u64 = tallies.iter().map(|t| t.fates).sum();
    let fell = tallies.iter().filter(|t| t.fates > 0).count();
    let buyers = spent.iter().filter(|&&s| s > 0).count();
    format!(
        "money    favours bought in {buyers} seeds, most in one {}k credits; richest treasury at the end (median/max) {}k/{}k\nfates    {fates} in {fell} seeds",
        spent.iter().max().unwrap_or(&0) / 1000,
        rich.get(rich.len() / 2).unwrap_or(&0) / 1000,
        rich.last().unwrap_or(&0) / 1000,
    )
}

/// Criterion 3 across seeds: of the judged hegemonies, at least
/// `ON_TIME_MIN_PCT` % ended in time (passes when none were judged).
#[must_use]
pub fn failures(tallies: &[HegemonyTally]) -> Vec<String> {
    let on_time: u64 = tallies.iter().map(|t| t.on_time).sum();
    let judged = on_time + tallies.iter().map(|t| t.overdue).sum::<u64>();
    match (on_time * 100).checked_div(judged) {
        Some(pct) if pct < ON_TIME_MIN_PCT => vec![format!(
            "{pct}% of {judged} hegemonies ended within {OVERDUE_YEARS} years (least {ON_TIME_MIN_PCT}%)"
        )],
        _ => Vec::new(),
    }
}

/// A levered sweep must make a hegemon in at least this % of seeds, or
/// it tests nothing.
pub const LEVER_HEGEMONY_MIN_PCT: u64 = 80;

/// The lever made a hegemon in enough seeds to test criterion 3.
#[must_use]
pub fn lever_failures(tallies: &[HegemonyTally]) -> Vec<String> {
    let with = tallies.iter().filter(|t| t.began > 0).count() as u64;
    match (with * 100).checked_div(tallies.len() as u64) {
        Some(pct) if pct < LEVER_HEGEMONY_MIN_PCT => vec![format!(
            "the lever made a hegemon in {pct}% of seeds (least {LEVER_HEGEMONY_MIN_PCT}%)"
        )],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lever_failures_need_a_hegemon_in_most_seeds() {
        let made = HegemonyTally {
            began: 1,
            ..HegemonyTally::default()
        };
        let none = HegemonyTally::default();
        let mut tallies = vec![made; 8];
        tallies.extend([none; 2]);
        assert!(lever_failures(&tallies).is_empty());
        tallies.push(none);
        assert_eq!(lever_failures(&tallies).len(), 1, "8 of 11 is under 80%");
    }

    use super::*;

    const YEAR: u32 = DAYS_PER_YEAR;

    #[test]
    fn observe_judges_an_ended_hegemony_on_time() {
        let mut t = HegemonyTally::default();
        t.observe(Some((0, 10)), 10);
        t.observe(None, 10 + 5 * YEAR);
        let t = t.finished();
        assert_eq!((t.began, t.on_time, t.overdue), (1, 1, 0));
        assert_eq!(t.longest_days, 5 * YEAR);
    }

    #[test]
    fn observe_judges_a_long_hegemony_overdue() {
        let mut t = HegemonyTally::default();
        t.observe(Some((1, 0)), 0);
        t.observe(None, OVERDUE_YEARS * YEAR);
        assert_eq!((t.on_time, t.overdue), (0, 1));
    }

    #[test]
    fn finished_leaves_a_young_running_hegemony_undecided() {
        let mut t = HegemonyTally::default();
        t.observe(Some((0, 0)), 0);
        t.observe(Some((0, 0)), 3 * YEAR);
        let t = t.finished();
        assert_eq!((t.began, t.on_time, t.overdue), (1, 0, 0));
    }

    #[test]
    fn finished_counts_a_running_hegemony_past_overdue() {
        let mut t = HegemonyTally::default();
        t.observe(Some((0, 0)), 0);
        t.observe(Some((0, 0)), OVERDUE_YEARS * YEAR + 1);
        assert_eq!(t.finished().overdue, 1);
    }

    #[test]
    fn observe_a_handover_ends_one_and_begins_another() {
        let mut t = HegemonyTally::default();
        t.observe(Some((0, 0)), 0);
        t.observe(Some((1, 700)), 700);
        assert_eq!((t.began, t.on_time), (2, 1));
    }

    #[test]
    fn money_line_counts_buyers_and_the_richest() {
        let row = |favours, richest| HegemonyTally {
            favours,
            richest,
            ..HegemonyTally::default()
        };
        let line = money_line(&[row(0, 1000), row(9000, 5000), row(2000, 7000)]);
        assert!(line.contains("in 2 seeds, most in one 9k"), "{line}");
        assert!(line.contains("5k/7k"), "{line}");
        assert!(money_line(&[]).contains("in 0 seeds"));
    }

    #[test]
    fn failures_pass_with_nothing_judged() {
        assert!(failures(&[HegemonyTally::default()]).is_empty());
    }

    #[test]
    fn failures_need_most_hegemonies_on_time() {
        let late = HegemonyTally {
            overdue: 1,
            ..HegemonyTally::default()
        };
        let good = HegemonyTally {
            on_time: 4,
            ..HegemonyTally::default()
        };
        assert!(failures(&[late, good]).is_empty());
        let msgs = failures(&[late, late, good]);
        assert!(msgs[0].contains("66% of 6 hegemonies"), "{msgs:?}");
    }
}
