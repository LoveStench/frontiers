//! A world's economy (DESIGN.md §5b): people, industries from its type, and
//! a stock of every good. Each day its people and industries use what they
//! need, industries make their outputs (less when needs run short), and the
//! population slowly grows or shrinks. Integers only.

use serde::{Deserialize, Serialize};
use sim_data::economy::{EconomyContent, MarketTuning, ProductionTuning};

use super::market;
use crate::hash::StateHasher;

/// Per-good daily rates for one world type, per million people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rates {
    pub makes: Vec<u32>,
    /// Industry inputs plus what the people eat and drink.
    pub needs: Vec<u32>,
    /// Industry inputs only (these set output efficiency).
    pub inputs: Vec<u32>,
    pub wants: Vec<u32>,
    /// Population range, thousands.
    pub population: [u32; 2],
}

impl Rates {
    /// Rates for every world type, in `world_types` order.
    #[must_use]
    pub fn for_types(world_types: &[String], economy: &EconomyContent) -> Vec<Self> {
        let goods: Vec<&String> = economy.goods.keys().collect();
        let row = |map: &std::collections::BTreeMap<String, u32>| -> Vec<u32> {
            goods
                .iter()
                .map(|g| map.get(*g).copied().unwrap_or(0))
                .collect()
        };
        let people = row(&economy.tuning.population.needs);
        world_types
            .iter()
            .map(|t| {
                let Some(industry) = economy.industries.get(t) else {
                    return Self::empty(goods.len());
                };
                let inputs = row(&industry.needs);
                let needs = inputs.iter().zip(&people).map(|(a, b)| a + b).collect();
                Self {
                    makes: row(&industry.makes),
                    needs,
                    inputs,
                    wants: row(&industry.wants),
                    population: industry.population,
                }
            })
            .collect()
    }

    fn empty(n: usize) -> Self {
        Self {
            makes: vec![0; n],
            needs: vec![0; n],
            inputs: vec![0; n],
            wants: vec![0; n],
            population: [1, 1],
        }
    }
}

/// `rate` per million people for `people`, per day.
#[must_use]
pub fn daily(rate: u32, people: u64) -> u64 {
    u64::from(rate) * people / 1_000_000
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldEconomy {
    /// Index into the economy's rate table (the world's type).
    pub kind: u8,
    pub people: u64,
    pub stock: Vec<u64>,
    /// Prices a week ago, for the trend.
    pub last_week: Vec<u32>,
    /// How well yesterday's needs were met, % (the worse of the people's
    /// needs and the industry inputs).
    pub met_pct: u32,
    /// How well yesterday's food and water were met, %.
    pub fed_pct: u32,
    /// Stock wanted of each good (cover days of daily use); refreshed daily.
    pub target: Vec<u64>,
    /// Daily use of each good (needs plus wants); refreshed daily.
    pub use_per_day: Vec<u64>,
    /// Today's price of each good, kept current as stock changes.
    pub price: Vec<u32>,
    /// Goods this world needs (rather than merely wants), as a bitset.
    pub needed: u32,
    /// Each faction's influence here, by faction index (set and changed by
    /// the factions; public: anyone visiting sees it).
    pub influence: Vec<u16>,
    /// Each faction's fleet strength in this world's system, by faction
    /// index (set daily from the fleets; public).
    pub forces: Vec<u16>,
    /// Units of each good outside buyers (shipyards) have on order here:
    /// they count towards the stock the world wants (so its price rises and
    /// traders bring them), but it sells only stock above its own needs.
    pub orders: Vec<u64>,
    /// Credits an independent world has put by from its trade, to pay
    /// for contracts (§6b).
    #[serde(default)]
    pub purse: u64,
}

impl WorldEconomy {
    /// A world of `people` with every used good at its wanted stock and
    /// half a cover's worth of each good it makes.
    #[must_use]
    pub fn new(kind: u8, people: u64, rates: &Rates, m: &MarketTuning) -> Self {
        let stock = (0..rates.makes.len())
            .map(|g| {
                let use_target = target_for(rates, g, people, m);
                let made = daily(rates.makes[g], people) * u64::from(m.cover_days) / 2;
                use_target.max(made)
            })
            .collect();
        let mut w = Self {
            kind,
            people,
            stock,
            last_week: Vec::new(),
            met_pct: 100,
            fed_pct: 100,
            target: Vec::new(),
            use_per_day: Vec::new(),
            price: Vec::new(),
            needed: 0,
            influence: Vec::new(),
            forces: Vec::new(),
            orders: Vec::new(),
            purse: 0,
        };
        w.refresh(rates, m);
        w
    }

    /// Works out daily use and wanted stock for the current population.
    pub fn refresh(&mut self, rates: &Rates, m: &MarketTuning) {
        self.needed = (0..rates.needs.len())
            .filter(|&g| rates.needs[g] > 0)
            .fold(0, |bits, g| bits | 1 << g);
        self.use_per_day = (0..rates.makes.len())
            .map(|g| daily(rates.needs[g] + rates.wants[g], self.people))
            .collect();
        self.target = self
            .use_per_day
            .iter()
            .enumerate()
            .map(|(g, u)| u * u64::from(m.cover_days) + self.orders.get(g).copied().unwrap_or(0))
            .collect();
    }

    /// Stock this world wants of good `g` for itself (its target less any
    /// outside orders): what it keeps back when selling.
    #[must_use]
    pub fn own_target(&self, g: usize) -> u64 {
        self.target(g)
            .saturating_sub(self.orders.get(g).copied().unwrap_or(0))
    }

    /// Sets the outside order for good `g` (its target moves with it).
    pub fn set_order(&mut self, g: usize, units: u64) {
        if self.orders.len() <= g {
            self.orders.resize(g + 1, 0);
        }
        let own = self.own_target(g);
        self.orders[g] = units;
        if let Some(t) = self.target.get_mut(g) {
            *t = own + units;
        }
    }

    /// Stock this world wants of good `g` (cover days of its own daily use).
    #[must_use]
    pub fn target(&self, g: usize) -> u64 {
        self.target.get(g).copied().unwrap_or(0)
    }

    /// Whether this world is short of good `g` (a need under shortage days).
    #[must_use]
    pub fn short_of(&self, rates: &Rates, g: usize, m: &MarketTuning) -> bool {
        let need = daily(rates.needs[g], self.people);
        need > 0 && self.stock[g] < need * u64::from(m.shortage_days)
    }

    /// One day: use needs, take wants, make outputs, grow or shrink.
    pub fn step_day(&mut self, rates: &Rates, m: &MarketTuning, p: &ProductionTuning) {
        let (input_met, people_met) = self.consume(rates);
        let factor = p.min_output_pct + (100 - p.min_output_pct.min(100)) * input_met / 100;
        for g in 0..self.stock.len() {
            let made = daily(rates.makes[g], self.people) * u64::from(factor) / 100;
            let cap = self
                .target(g)
                .max(daily(rates.makes[g], self.people) * u64::from(m.storage_days));
            self.stock[g] = (self.stock[g] + made).min(cap.max(self.stock[g]));
        }
        self.met_pct = input_met.min(people_met);
        self.fed_pct = people_met;
        self.grow(rates, p);
        self.refresh(rates, m);
    }

    /// Uses needs and wants; returns (% of industry inputs met, % of the
    /// people's needs met), each the worst single good.
    fn consume(&mut self, rates: &Rates) -> (u32, u32) {
        let (mut inputs, mut people) = (100, 100);
        for g in 0..self.stock.len() {
            let need = daily(rates.needs[g], self.people);
            let taken = need.min(self.stock[g]);
            self.stock[g] -= taken;
            if let Some(ratio) = (taken * 100).checked_div(need) {
                let pct = u32::try_from(ratio).unwrap_or(100);
                if rates.inputs[g] > 0 {
                    inputs = inputs.min(pct);
                }
                if rates.needs[g] > rates.inputs[g] {
                    people = people.min(pct);
                }
            }
            let want = daily(rates.wants[g], self.people);
            self.stock[g] -= want.min(self.stock[g]);
        }
        (inputs, people)
    }

    fn grow(&mut self, rates: &Rates, p: &ProductionTuning) {
        let change = |ppm: u32| self.people * u64::from(ppm) / 1_000_000;
        if self.fed_pct >= p.met_for_growth_pct && self.stocked_for_growth(rates, p) {
            self.people += change(p.growth_ppm_per_day);
        } else if self.fed_pct < p.met_for_decline_pct {
            self.people = self
                .people
                .saturating_sub(change(p.decline_ppm_per_day))
                .max(1000);
        }
    }

    /// Whether every one of the people's own needs is stocked at or above
    /// `grow_with_cover_pct` of the wanted stock.
    fn stocked_for_growth(&self, rates: &Rates, p: &ProductionTuning) -> bool {
        (0..self.stock.len())
            .filter(|&g| rates.needs[g] > rates.inputs[g])
            .all(|g| self.stock[g] * 100 >= self.target(g) * u64::from(p.grow_with_cover_pct))
    }

    /// How this world wants good `g`.
    #[must_use]
    pub fn demand(&self, g: usize, bases: &[u32]) -> market::Demand {
        market::Demand {
            base: bases[g],
            target: self.target(g),
            need: self.needed & 1 << g != 0,
        }
    }

    /// Reworks every price (after a day's production and consumption).
    pub fn reprice_all(&mut self, bases: &[u32], m: &MarketTuning) {
        self.price = (0..self.stock.len())
            .map(|g| market::price(self.demand(g, bases), self.stock[g], m))
            .collect();
    }

    /// Reworks good `g`'s price (after a trade).
    pub fn reprice(&mut self, g: usize, bases: &[u32], m: &MarketTuning) {
        let price = market::price(self.demand(g, bases), self.stock[g], m);
        if let Some(p) = self.price.get_mut(g) {
            *p = price;
        }
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(u64::from(self.kind));
        h.write_u64(self.people);
        h.write_u64(u64::from(self.met_pct));
        h.write_u64(u64::from(self.fed_pct));
        for s in &self.stock {
            h.write_u64(*s);
        }
        for p in &self.last_week {
            h.write_u64(u64::from(*p));
        }
        for i in &self.influence {
            h.write_u64(u64::from(*i));
        }
        for f in &self.forces {
            h.write_u64(u64::from(*f));
        }
        for o in &self.orders {
            h.write_u64(*o);
        }
        h.write_u64(self.purse);
    }
}

fn target_for(rates: &Rates, g: usize, people: u64, m: &MarketTuning) -> u64 {
    daily(rates.needs[g] + rates.wants[g], people) * u64::from(m.cover_days)
}
