//! Buying loyalty (DESIGN.md §8.1 favours): a faction in internal strife
//! spends part of its spare money to soften what strife costs its far
//! worlds. A pure function over the faction's own records and beliefs.

use sim_data::factions::FavourTuning;

/// A world strife is wearing down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FarWorld {
    pub world: u16,
    /// The faction's own influence there (its governors report it).
    pub influence: u16,
    /// People living there, as last sighted (0 if never).
    pub people: u64,
}

/// What a faction weighs each week of strife.
#[derive(Debug, Clone, Copy)]
pub struct FavourOutlook<'a> {
    pub far: &'a [FarWorld],
    /// Influence strife takes from each far world this week.
    pub loss: u32,
    /// Full years of strife so far.
    pub years: u32,
    /// What it may spend (its treasury above its reserve).
    pub spendable: u64,
    /// How keen it is on buying loyalty (0-100).
    pub keenness: u32,
    pub tuning: &'a FavourTuning,
}

/// What it buys this week.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Favours {
    /// Influence kept at each world that gets any.
    pub eased: Vec<(u16, u32)>,
    pub cost: u64,
    /// Points bought, and points the cap allows over every far world.
    pub points: u64,
    pub wanted: u64,
}

impl Favours {
    /// Whether it buys at least half of what the cap allows.
    #[must_use]
    pub fn holding(&self) -> bool {
        self.wanted > 0 && self.points.saturating_mul(2) >= self.wanted
    }
}

/// The favours it buys: worlds nearest to breaking away first (then the
/// most populous, then the lowest index), each up to the cap, until the
/// week's budget runs out.
#[must_use]
pub fn buy(o: &FavourOutlook) -> Favours {
    let cap = o.tuning.relief(o.loss);
    let price = o.tuning.price(o.years);
    let mut left = budget(o) / price;
    let mut order = o.far.to_vec();
    order.sort_unstable_by_key(|w| (w.influence, std::cmp::Reverse(w.people), w.world));
    let mut out = Favours {
        wanted: u64::from(cap) * order.len() as u64,
        ..Favours::default()
    };
    for w in order {
        let points = u64::from(cap).min(left);
        if points == 0 {
            break;
        }
        left -= points;
        out.points += points;
        out.eased
            .push((w.world, u32::try_from(points).unwrap_or(cap)));
    }
    out.cost = out.points.saturating_mul(price);
    out
}

/// The most it spends this week.
fn budget(o: &FavourOutlook) -> u64 {
    let pct = u64::from(o.tuning.spend_pct) * u64::from(o.keenness.min(100));
    o.spendable.saturating_mul(pct) / 10_000
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: FavourTuning = FavourTuning {
        cost: 80,
        relief_pct: 60,
        spend_pct: 5,
    };

    fn far(world: u16, influence: u16, people: u64) -> FarWorld {
        FarWorld {
            world,
            influence,
            people,
        }
    }

    fn many() -> Vec<FarWorld> {
        (0..50).map(|i| far(i, 600, 1)).collect()
    }

    fn outlook(far: &[FarWorld]) -> FavourOutlook<'_> {
        FavourOutlook {
            far,
            loss: 10,
            years: 0,
            spendable: 1_000_000,
            keenness: 100,
            tuning: &TUNING,
        }
    }

    #[test]
    fn buy_rich_faction_covers_the_cap_and_no_more() {
        let w = [far(3, 700, 5), far(4, 600, 5)];
        let f = buy(&outlook(&w));
        assert_eq!(f.eased, vec![(4, 6), (3, 6)]);
        assert_eq!(f.cost, 12 * 80);
        assert!(f.holding());
    }

    #[test]
    fn buy_price_doubles_each_year_of_strife() {
        let w = [far(3, 700, 5)];
        let mut o = outlook(&w);
        let first = buy(&o).cost;
        o.years = 2;
        assert_eq!(buy(&o).cost, first * 4);
    }

    #[test]
    fn buy_poor_faction_shores_up_the_weakest_world_first() {
        let w = [far(1, 700, 9), far(2, 510, 1), far(3, 600, 9)];
        let mut o = outlook(&w);
        // 5% of 12,800 is 640: eight points.
        o.spendable = 12_800;
        let f = buy(&o);
        assert_eq!(f.eased, vec![(2, 6), (3, 2)]);
        assert_eq!(f.cost, 640);
        assert!(!f.holding(), "8 of 18 points");
    }

    #[test]
    fn buy_equal_influence_goes_to_the_most_populous_then_lowest_index() {
        let w = [far(1, 600, 1), far(3, 600, 9), far(2, 600, 9)];
        let order: Vec<u16> = buy(&outlook(&w)).eased.iter().map(|e| e.0).collect();
        assert_eq!(order, vec![2, 3, 1]);
    }

    #[test]
    fn buy_never_spends_over_the_weeks_budget() {
        let w = many();
        let mut o = outlook(&w);
        for spendable in [0, 1, 79, 1600, 12_345, 400_000] {
            o.spendable = spendable;
            assert!(buy(&o).cost <= spendable * 5 / 100, "{spendable}");
        }
    }

    #[test]
    fn buy_empty_treasury_buys_nothing() {
        let w = [far(1, 600, 1)];
        let mut o = outlook(&w);
        o.spendable = 0;
        let f = buy(&o);
        assert_eq!((f.points, f.cost, f.holding()), (0, 0, false));
    }

    #[test]
    fn buy_keenness_scales_the_budget() {
        let w = many();
        let mut o = outlook(&w);
        // Full budget: 5% of 160,000 is 8,000, a hundred points.
        o.spendable = 160_000;
        assert_eq!(buy(&o).points, 100);
        o.keenness = 50;
        assert_eq!(buy(&o).points, 50);
        o.keenness = 0;
        assert_eq!(buy(&o).points, 0);
    }

    #[test]
    fn buy_without_far_worlds_or_loss_buys_nothing() {
        assert_eq!(buy(&outlook(&[])), Favours::default());
        let w = [far(1, 600, 1)];
        let mut o = outlook(&w);
        o.loss = 0;
        assert_eq!(buy(&o), Favours::default());
    }

    #[test]
    fn buy_huge_values_do_not_overflow() {
        let w = [far(1, 600, 1)];
        let mut o = outlook(&w);
        (o.spendable, o.years, o.loss) = (u64::MAX, u32::MAX, u32::MAX);
        assert!(buy(&o).cost <= o.spendable);
    }
}
