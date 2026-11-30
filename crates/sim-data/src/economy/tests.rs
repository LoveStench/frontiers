use super::*;

const GOODS: &str = include_str!("../../../../data/economy/goods.toml");
const INDUSTRIES: &str = include_str!("../../../../data/economy/industries.toml");
const TUNING: &str = include_str!("../../../../data/economy/economy.toml");

fn messages(errors: Errors) -> Vec<String> {
    errors.into_vec().into_iter().map(|e| e.message).collect()
}

#[test]
fn goods_real_file_has_the_core_set() {
    let mut errors = Errors::default();
    let goods = parse_goods("economy/goods.toml", GOODS, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(goods.len(), 19);
    assert_eq!(goods["water"].name, "Water");
}

#[test]
fn goods_zero_price_is_error() {
    let text = GOODS.replacen("base_price = 8", "base_price = 0", 1);
    let mut errors = Errors::default();
    parse_goods("economy/goods.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("[goods.water] base_price"))
    );
}

#[test]
fn goods_unknown_tier_is_error() {
    let text = GOODS.replacen("tier = \"rare\"", "tier = \"legendary\"", 1);
    let mut errors = Errors::default();
    parse_goods("economy/goods.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("unknown tier `legendary`"))
    );
}

#[test]
fn goods_more_than_bitset_holds_is_error() {
    let mut text = GOODS.to_string();
    for i in 0..(MAX_GOODS + 1 - 19) {
        text.push_str(&format!(
            "
[goods.extra_{i}]
name = \"Extra\"
base_price = 5
tier = \"common\"
"
        ));
    }
    let mut errors = Errors::default();
    parse_goods("economy/goods.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("between 1 and 32 goods"))
    );
}

#[test]
fn goods_exactly_max_is_accepted() {
    let mut text = GOODS.to_string();
    for i in 0..(MAX_GOODS - 19) {
        text.push_str(&format!(
            "
[goods.extra_{i}]
name = \"Extra\"
base_price = 5
tier = \"common\"
"
        ));
    }
    let mut errors = Errors::default();
    let goods = parse_goods("economy/goods.toml", &text, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(goods.len(), MAX_GOODS);
}

#[test]
fn industries_real_file_has_every_world_type() {
    let mut errors = Errors::default();
    let types = parse_industries("economy/industries.toml", INDUSTRIES, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    let ids: Vec<&str> = types.keys().map(String::as_str).collect();
    assert_eq!(
        ids,
        [
            "agricultural",
            "hub",
            "industrial",
            "mining",
            "wasteland",
            "water"
        ]
    );
}

#[test]
fn industries_reversed_population_is_error() {
    let text = INDUSTRIES.replace("population = [2000, 6000]", "population = [6000, 2000]");
    let mut errors = Errors::default();
    parse_industries("economy/industries.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("[types.industrial] population"))
    );
}

#[test]
fn tuning_real_file_parses_cleanly() {
    let mut errors = Errors::default();
    let t = parse_tuning("economy/economy.toml", TUNING, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(t.map(|t| t.traders.capacity), Some(400));
}

#[test]
fn tuning_ceiling_below_base_is_error() {
    let text = TUNING.replace("price_ceiling_pct = 400", "price_ceiling_pct = 90");
    let mut errors = Errors::default();
    parse_tuning("economy/economy.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("floor <= 100% <= ceiling <= need ceiling"))
    );
}

#[test]
fn tuning_zero_capacity_is_error() {
    let text = TUNING.replace("capacity = 400", "capacity = 0");
    let mut errors = Errors::default();
    parse_tuning("economy/economy.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("traders.capacity"))
    );
}

#[test]
fn tuning_zero_player_memory_is_error() {
    let text = TUNING.replace("memory = 256", "memory = 0");
    let mut errors = Errors::default();
    parse_tuning("economy/economy.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("player.memory must be above 0"))
    );
}

#[test]
fn tuning_grow_cover_over_100_is_error() {
    let text = TUNING.replace("grow_with_cover_pct = 100", "grow_with_cover_pct = 150");
    let mut errors = Errors::default();
    parse_tuning("economy/economy.toml", &text, &mut errors);
    assert!(
        messages(errors)
            .iter()
            .any(|m| m.contains("percentages must be 100 or less"))
    );
}
