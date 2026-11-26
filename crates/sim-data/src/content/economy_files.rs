//! Routing and cross-checks for the economy files (`economy/*.toml`).

use std::collections::BTreeMap;

use crate::economy::{self, EconomyContent, EconomyTuning, GoodDef, IndustryDef};
use crate::error::Errors;
use crate::galaxy::GalaxyContent;

pub const GOODS_FILE: &str = "economy/goods.toml";
pub const INDUSTRIES_FILE: &str = "economy/industries.toml";
pub const TUNING_FILE: &str = "economy/economy.toml";

/// The economy files seen so far.
#[derive(Default)]
pub struct EconomyParts {
    goods: Option<BTreeMap<String, GoodDef>>,
    industries: Option<BTreeMap<String, IndustryDef>>,
    tuning: Option<EconomyTuning>,
}

impl EconomyParts {
    /// Takes `path` if it is an economy file; returns whether it was.
    pub fn route(&mut self, path: &str, text: &str, errors: &mut Errors) -> bool {
        match path {
            GOODS_FILE => self.goods = Some(economy::parse_goods(path, text, errors)),
            INDUSTRIES_FILE => {
                self.industries = Some(economy::parse_industries(path, text, errors));
            }
            TUNING_FILE => self.tuning = economy::parse_tuning(path, text, errors),
            _ => return false,
        }
        true
    }

    /// The economy content, or an error for each missing file.
    pub fn finish(self, errors: &mut Errors) -> Option<EconomyContent> {
        for (file, missing) in [
            (GOODS_FILE, self.goods.is_none()),
            (INDUSTRIES_FILE, self.industries.is_none()),
            (TUNING_FILE, self.tuning.is_none()),
        ] {
            if missing {
                errors.push(file, "missing (the economy needs it)");
            }
        }
        Some(EconomyContent {
            goods: self.goods?,
            industries: self.industries?,
            tuning: self.tuning?,
        })
    }
}

/// Every world type has an industry, every industry is a world type, and
/// every good named anywhere exists.
pub fn check(economy: &EconomyContent, galaxy: &GalaxyContent, errors: &mut Errors) {
    for kind in galaxy.world_types.keys() {
        if !economy.industries.contains_key(kind) {
            errors.push(
                INDUSTRIES_FILE,
                format!("[types.{kind}] is missing (a world type)"),
            );
        }
    }
    for (kind, industry) in &economy.industries {
        if !galaxy.world_types.contains_key(kind) {
            errors.push(
                INDUSTRIES_FILE,
                format!("[types.{kind}] is not a world type"),
            );
        }
        for (list, goods) in [
            ("makes", &industry.makes),
            ("needs", &industry.needs),
            ("wants", &industry.wants),
        ] {
            for good in goods.keys() {
                check_good(
                    economy,
                    INDUSTRIES_FILE,
                    &format!("[types.{kind}] {list}"),
                    good,
                    errors,
                );
            }
        }
    }
    for good in economy.tuning.population.needs.keys() {
        check_good(economy, TUNING_FILE, "[population] needs", good, errors);
    }
    for good in &economy.tuning.gaps.important {
        check_good(economy, TUNING_FILE, "[gaps] important", good, errors);
    }
}

fn check_good(economy: &EconomyContent, file: &str, place: &str, good: &str, errors: &mut Errors) {
    if !economy.goods.contains_key(good) {
        errors.push(file, format!("{place} names unknown good `{good}`"));
    }
}
