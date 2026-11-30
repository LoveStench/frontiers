//! Faction tuning (`factions/tuning.toml`, DESIGN.md §7b, §8): influence,
//! treasuries, the costs of actions, pacts, leaders and desperation.

use serde::{Deserialize, Serialize};

use crate::error::Errors;

pub const FACTION_TUNING_FILE: &str = "factions/tuning.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FactionTuning {
    pub decide_every_days: u32,
    pub actions_per_decision: u32,
    pub influence: InfluenceTuning,
    pub treasury: TreasuryTuning,
    pub expand: ExpandTuning,
    pub consolidate: ConsolidateTuning,
    pub pacts: PactTuning,
    pub leaders: LeaderTuning,
    pub desperation: DesperationTuning,
    pub war: WarTuning,
    pub hegemony: HegemonyTuning,
    pub favours: FavourTuning,
    pub fates: FateTuning,
    pub coalitions: CoalitionTuning,
    pub provocation: super::ProvocationTuning,
    pub conquest: super::ConquestTuning,
    pub challenge: super::ChallengeTuning,
}

/// When factions join and leave coalitions against a rising power
/// (DESIGN.md §8.1); scores are believed hegemony scores, %.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CoalitionTuning {
    /// Willingness starts at this believed score and rises `per_point`
    /// for each point above it.
    pub rise_from_pct: u32,
    pub per_point: i32,
    /// Added when the power holds worlds within its reach.
    pub proximity: i32,
    /// A faction joins at this willingness or more.
    pub join_at: i32,
    /// A member leaves only after `min_days`, once the believed score is
    /// below `leave_pct`.
    pub leave_pct: u32,
    pub min_days: u32,
    /// After leaving, no rejoining against the same power for this long.
    pub rejoin_days: u32,
}

/// The hegemony score and who counts as the hegemon (DESIGN.md §8.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HegemonyTuning {
    /// Weights of each measure in the score.
    pub people: u32,
    pub strength: u32,
    pub levy: u32,
    pub chokepoints: u32,
    /// A faction becomes the hegemon after `hold_days` in a row at
    /// `threshold_pct` or more, and stays one until below `end_pct`.
    pub threshold_pct: u32,
    pub end_pct: u32,
    pub hold_days: u32,
    /// Internal strife (slow decay): each week, every world the hegemon
    /// holds outside its home region and hub system loses
    /// `strife_per_point` influence for each point of score above
    /// `end_pct`, plus `strife_per_year` for each full year as hegemon.
    pub strife_per_point: u32,
    pub strife_per_year: u32,
    /// Strife outlasts the hegemony: it ends only once the score falls
    /// below this, so a fallen hegemon does not bounce straight back.
    pub strife_until_pct: u32,
    /// A world strife breaks away (its influence falls below `keep`)
    /// secedes: the faction's influence there goes to 0 and it does not
    /// expand into it again for this many days.
    pub secession_days: u32,
}

impl HegemonyTuning {
    /// The influence each far world of the hegemon loses this week, at
    /// hegemony `score` after `years` full years as the hegemon.
    #[must_use]
    pub fn strife(&self, score: u32, years: u32) -> u32 {
        let over = score.saturating_sub(self.end_pct);
        over.saturating_mul(self.strife_per_point)
            .saturating_add(years.saturating_mul(self.strife_per_year))
    }

    /// The weights in measure order: people, strength, levy, chokepoints.
    #[must_use]
    pub fn weights(&self) -> [u32; 4] {
        [self.people, self.strength, self.levy, self.chokepoints]
    }
}

/// When a faction is beaten, and when its remnants can bring it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FateTuning {
    /// Days without a world before it is beaten.
    pub landless_days: u32,
    /// Days after its fall, and the clan strength, for a return.
    pub return_days: u32,
    pub return_ships: u32,
    pub return_credits: u64,
}

/// What a faction in strife pays to keep its far worlds (§8.1 favours).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FavourTuning {
    /// Credits a point of influence kept, in the first year of strife.
    pub cost: u64,
    /// The most of a week's loss favours may keep, % (under 100).
    pub relief_pct: u32,
    /// The most of its spare treasury a faction spends a week, %.
    pub spend_pct: u32,
}

impl FavourTuning {
    /// The influence favours may keep at a world that would lose `loss`.
    #[must_use]
    pub fn relief(&self, loss: u32) -> u32 {
        let kept = u64::from(loss) * u64::from(self.relief_pct) / 100;
        u32::try_from(kept).unwrap_or(loss)
    }

    /// Credits a point after `years` full years of strife (doubling each
    /// year; never 0).
    #[must_use]
    pub fn price(&self, years: u32) -> u64 {
        self.cost.saturating_mul(2u64.saturating_pow(years)).max(1)
    }
}

/// When factions go to war and make peace, and what holding orbit does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WarTuning {
    pub hate: i32,
    pub will: i32,
    pub edge_pct: u32,
    pub loss_weariness: u32,
    pub peace_weariness: u32,
    pub truce_days: u32,
    pub occupy_gain: u32,
    pub occupy_core_pct: u32,
    pub occupy_munitions: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InfluenceTuning {
    pub max: u32,
    pub control: u32,
    /// A ruler keeps control while at this or more and no one reaches
    /// `control`.
    pub keep: u32,
    pub home_start: u32,
    pub fade_per_week: u32,
    pub settle_to: u32,
    pub settle_per_week: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TreasuryTuning {
    pub start: u64,
    /// Credits a day per million people at full welfare.
    pub levy: u64,
    /// Per controlled world per day.
    pub upkeep: u64,
    /// Per controlled world per day, for each hour of travel from the hub.
    pub upkeep_per_hour: u64,
    /// Influence lost a week on each held world while upkeep goes unpaid.
    pub unrest_per_week: u32,
    /// Millions of people a realm governs before administration costs it.
    pub admin_free_millions: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExpandTuning {
    pub gain: u32,
    pub cost: u64,
    pub cost_per_hour: u64,
    pub reach_hours: u32,
    /// % of the gain into a world another faction controls.
    pub contest_gain_pct: u32,
    /// % of the gain into a world in its controller's home region.
    pub core_gain_pct: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConsolidateTuning {
    pub gain: u32,
    pub cost: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PactTuning {
    pub years: [u32; 2],
    pub accept: i32,
    pub break_cost: i32,
    pub grudge: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LeaderTuning {
    pub lifespan_years: [u32; 2],
    pub candidates: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DesperationTuning {
    pub reserve_days: u64,
    pub reckless: u32,
}

impl FactionTuning {
    /// Daily upkeep of a world `hours` of travel from the hub.
    #[must_use]
    pub fn world_upkeep(&self, hours: u32) -> u64 {
        let t = &self.treasury;
        t.upkeep
            .saturating_add(t.upkeep_per_hour.saturating_mul(u64::from(hours)))
    }

    /// What a realm of `people` spends a day on running itself, out of a
    /// `levy` and an `upkeep`: the share of its people above the free
    /// allowance, of what upkeep leaves of the levy.
    #[must_use]
    pub fn admin(&self, people: u64, levy: u64, upkeep: u64) -> u64 {
        let free = self.treasury.admin_free_millions.saturating_mul(1_000_000);
        let over = u128::from(people.saturating_sub(free));
        let surplus = u128::from(levy.saturating_sub(upkeep));
        let cost = (surplus * over)
            .checked_div(u128::from(people))
            .unwrap_or(0);
        u64::try_from(cost).unwrap_or(u64::MAX)
    }

    /// Daily levy from a world of `people` whose needs are met `met_pct`.
    #[must_use]
    pub fn levy(&self, people: u64, met_pct: u32) -> u64 {
        people * self.treasury.levy * u64::from(met_pct.min(100)) / 100_000_000
    }
}

/// Parses and checks `factions/tuning.toml`.
pub fn parse_tuning(file: &str, text: &str, errors: &mut Errors) -> Option<FactionTuning> {
    let t: FactionTuning = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            errors.push(file, e.to_string());
            return None;
        }
    };
    check(file, &t, errors);
    Some(t)
}

fn check(file: &str, t: &FactionTuning, errors: &mut Errors) {
    let i = &t.influence;
    let positive = [
        ("decide_every_days", u64::from(t.decide_every_days)),
        ("actions_per_decision", u64::from(t.actions_per_decision)),
        ("influence.max", u64::from(i.max)),
        ("expand.gain", u64::from(t.expand.gain)),
        ("consolidate.gain", u64::from(t.consolidate.gain)),
        ("leaders.candidates", u64::from(t.leaders.candidates)),
    ];
    for (name, value) in positive {
        if value == 0 {
            errors.push(file, format!("{name} must be above 0"));
        }
    }
    check_influence(file, t, errors);
    for (name, [lo, hi]) in [
        ("pacts.years", t.pacts.years),
        ("leaders.lifespan_years", t.leaders.lifespan_years),
    ] {
        if lo == 0 || lo > hi {
            errors.push(file, format!("{name} = [{lo}, {hi}]: needs 0 < min <= max"));
        }
    }
    if t.desperation.reckless > 100 {
        errors.push(file, "desperation.reckless runs 0-100");
    }
    check_hegemony(file, &t.hegemony, errors);
    check_favours(file, &t.favours, errors);
    if t.fates.landless_days == 0 || t.fates.return_ships == 0 {
        errors.push(file, "fates.landless_days and return_ships must be above 0");
    }
    super::traits::check_trait_tuning(file, (&t.conquest, &t.challenge), errors);
    let c = &t.coalitions;
    if c.leave_pct > 100 || c.rise_from_pct > 100 {
        errors.push(file, "coalitions.leave_pct and rise_from_pct run 0-100");
    }
    if c.per_point <= 0 || c.join_at <= 0 {
        errors.push(file, "coalitions.per_point and join_at must be above 0");
    }
}

/// The weights add up to something and the thresholds are ordered %.
fn check_hegemony(file: &str, h: &HegemonyTuning, errors: &mut Errors) {
    if h.weights().iter().all(|&w| w == 0) {
        errors.push(file, "hegemony weights must not all be 0");
    }
    if h.end_pct > h.threshold_pct || h.threshold_pct > 100 {
        errors.push(file, "hegemony needs end_pct <= threshold_pct <= 100");
    }
    if h.hold_days == 0 {
        errors.push(file, "hegemony.hold_days must be above 0");
    }
    if h.strife_until_pct > h.end_pct {
        errors.push(file, "hegemony needs strife_until_pct <= end_pct");
    }
}

/// Favours cost something, never cancel strife, and the rest are %.
fn check_favours(file: &str, f: &FavourTuning, errors: &mut Errors) {
    if f.cost == 0 {
        errors.push(file, "favours.cost must be above 0");
    }
    if f.relief_pct >= 100 {
        errors.push(file, "favours.relief_pct must be under 100");
    }
    if f.spend_pct > 100 {
        errors.push(file, "favours.spend_pct runs 0-100");
    }
}

/// Influence thresholds fit inside `max`, and the gain percentages are %.
fn check_influence(file: &str, t: &FactionTuning, errors: &mut Errors) {
    let i = &t.influence;
    if i.control > i.max || i.home_start > i.max || i.settle_to > i.max {
        errors.push(
            file,
            "influence.control, home_start and settle_to must be at most max",
        );
    }
    if i.keep > i.control {
        errors.push(file, "influence.keep must be at most control");
    }
    if t.expand.contest_gain_pct > 100 || t.expand.core_gain_pct > 100 {
        errors.push(file, "expand.contest_gain_pct and core_gain_pct run 0-100");
    }
    if i.control * 2 <= i.max {
        errors.push(
            file,
            "influence.control must be over half of max (one controller at a time)",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: &str = include_str!("../../../../data/factions/tuning.toml");

    fn messages(text: &str) -> Vec<String> {
        let mut errors = Errors::default();
        parse_tuning(FACTION_TUNING_FILE, text, &mut errors);
        errors.into_vec().into_iter().map(|e| e.message).collect()
    }

    fn real() -> FactionTuning {
        let mut errors = Errors::default();
        parse_tuning(FACTION_TUNING_FILE, TUNING, &mut errors).expect("tuning")
    }

    #[test]
    fn world_upkeep_grows_with_distance_from_the_hub() {
        let t = real();
        assert_eq!(t.world_upkeep(0), t.treasury.upkeep);
        assert_eq!(
            t.world_upkeep(10),
            t.treasury.upkeep + 10 * t.treasury.upkeep_per_hour
        );
        assert_eq!(
            t.world_upkeep(u32::MAX),
            t.world_upkeep(u32::MAX - 1).max(t.world_upkeep(u32::MAX))
        );
    }

    /// Real tuning with a 100 million free allowance.
    fn admin_at_100() -> FactionTuning {
        let mut t = real();
        t.treasury.admin_free_millions = 100;
        t
    }

    #[test]
    fn admin_takes_the_share_of_people_above_the_allowance() {
        let t = admin_at_100();
        assert_eq!(t.admin(200_000_000, 1500, 500), 500);
        assert_eq!(t.admin(400_000_000, 1500, 500), 750);
    }

    #[test]
    fn admin_small_realms_pay_nothing() {
        let t = admin_at_100();
        assert_eq!(t.admin(100_000_000, 1500, 500), 0);
        assert_eq!(t.admin(1, 1500, 500), 0);
        assert_eq!(t.admin(0, 0, 0), 0);
    }

    #[test]
    fn admin_never_exceeds_the_surplus() {
        let t = admin_at_100();
        assert_eq!(t.admin(400_000_000, 500, 500), 0);
        assert_eq!(t.admin(400_000_000, 100, 500), 0);
        assert!(t.admin(u64::MAX, u64::MAX, 0) < u64::MAX);
    }

    #[test]
    fn admin_rises_with_people_for_the_same_surplus() {
        let t = admin_at_100();
        let mut last = 0;
        for m in [50, 100, 150, 200, 400, 800] {
            let cost = t.admin(m * 1_000_000, 2000, 500);
            assert!(cost >= last);
            last = cost;
        }
    }

    #[test]
    fn levy_scales_with_people_and_welfare() {
        let t = real();
        assert_eq!(t.levy(1_000_000, 100), t.treasury.levy);
        assert_eq!(t.levy(1_000_000, 50), t.treasury.levy / 2);
        assert_eq!(t.levy(1_000_000, 150), t.treasury.levy);
    }

    #[test]
    fn tuning_real_file_parses_cleanly() {
        let mut errors = Errors::default();
        let t = parse_tuning(FACTION_TUNING_FILE, TUNING, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(t.map(|t| t.decide_every_days), Some(7));
    }

    #[test]
    fn strife_at_end_pct_in_the_first_year_is_zero() {
        let h = real().hegemony;
        assert_eq!(h.strife(h.end_pct, 0), 0);
        assert_eq!(h.strife(0, 0), 0);
    }

    #[test]
    fn strife_rises_with_score_and_years() {
        let h = real().hegemony;
        assert_eq!(
            h.strife(h.end_pct + 10, 7),
            10 * h.strife_per_point + 7 * h.strife_per_year
        );
    }

    #[test]
    fn tuning_strife_until_above_end_is_error() {
        let text = TUNING.replace("strife_until_pct = 50", "strife_until_pct = 61");
        assert!(
            messages(&text)
                .iter()
                .any(|m| m.contains("strife_until_pct"))
        );
    }

    #[test]
    fn strife_does_not_overflow() {
        let h = real().hegemony;
        assert_eq!(h.strife(u32::MAX, u32::MAX), u32::MAX);
    }

    #[test]
    fn favour_relief_is_a_share_of_the_loss_rounded_down() {
        let f = FavourTuning {
            cost: 80,
            relief_pct: 60,
            spend_pct: 5,
        };
        assert_eq!((f.relief(10), f.relief(1), f.relief(0)), (6, 0, 0));
        assert!(f.relief(u32::MAX) < u32::MAX);
    }

    #[test]
    fn favour_price_doubles_each_year_without_overflow() {
        let f = real().favours;
        assert_eq!(f.price(0), f.cost);
        assert_eq!(f.price(3), f.cost * 8);
        assert_eq!(f.price(u32::MAX), u64::MAX);
    }

    #[test]
    fn tuning_zero_landless_days_is_error() {
        let text = TUNING.replace("landless_days = 90", "landless_days = 0");
        assert!(messages(&text).iter().any(|m| m.contains("landless_days")));
    }

    #[test]
    fn tuning_favours_out_of_range_are_errors() {
        for (from, to) in [
            ("relief_pct = 60", "relief_pct = 100"),
            ("spend_pct = 5\n", "spend_pct = 101\n"),
            ("\ncost = 80\n", "\ncost = 0\n"),
        ] {
            let text = TUNING.replace("\r\n", "\n").replace(from, to);
            let found = messages(&text);
            assert!(
                found.iter().any(|m| m.contains("favours.")),
                "{to}: {found:?}"
            );
        }
    }

    #[test]
    fn tuning_coalition_leave_over_100_is_error() {
        let text = TUNING.replace("leave_pct = 45", "leave_pct = 145");
        assert!(messages(&text).iter().any(|m| m.contains("leave_pct")));
    }

    #[test]
    fn tuning_coalition_zero_join_is_error() {
        let text = TUNING.replace("join_at = 100", "join_at = 0");
        assert!(messages(&text).iter().any(|m| m.contains("join_at")));
    }

    #[test]
    fn tuning_hegemony_with_all_weights_zero_is_error() {
        let text = TUNING
            .replace("people = 30", "people = 0")
            .replace("strength = 30", "strength = 0")
            .replace("levy = 25", "levy = 0")
            .replace("chokepoints = 15", "chokepoints = 0");
        assert!(messages(&text).iter().any(|m| m.contains("weights")));
    }

    #[test]
    fn tuning_hegemony_end_above_threshold_is_error() {
        let text = TUNING.replace("end_pct = 60", "end_pct = 70");
        assert!(messages(&text).iter().any(|m| m.contains("end_pct")));
    }

    #[test]
    fn tuning_hegemony_zero_hold_days_is_error() {
        let text = TUNING.replace("hold_days = 365", "hold_days = 0");
        assert!(messages(&text).iter().any(|m| m.contains("hold_days")));
    }

    #[test]
    fn tuning_control_at_half_or_less_is_error() {
        let text = TUNING.replace("control = 600", "control = 500");
        assert!(
            messages(&text)
                .iter()
                .any(|m| m.contains("over half of max"))
        );
    }

    #[test]
    fn tuning_control_above_max_is_error() {
        let text = TUNING.replace("control = 600", "control = 1200");
        assert!(messages(&text).iter().any(|m| m.contains("at most max")));
    }

    #[test]
    fn tuning_keep_above_control_is_error() {
        let text = TUNING.replace("keep = 500", "keep = 700");
        assert!(
            messages(&text)
                .iter()
                .any(|m| m.contains("keep must be at most control"))
        );
    }

    #[test]
    fn tuning_zero_gain_is_error() {
        let text = TUNING.replace("gain = 120", "gain = 0");
        assert!(messages(&text).iter().any(|m| m.contains("expand.gain")));
    }

    #[test]
    fn tuning_backwards_range_is_error() {
        let text = TUNING.replace("years = [5, 12]", "years = [12, 5]");
        assert!(messages(&text).iter().any(|m| m.contains("pacts.years")));
    }

    #[test]
    fn tuning_unknown_field_is_error() {
        let text = TUNING.replace("[treasury]", "[treasury]\ngold = 1");
        assert!(!messages(&text).is_empty());
    }
}
