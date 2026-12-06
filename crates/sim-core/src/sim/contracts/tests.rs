//! Unit tests for the factions' contract posting.

use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::contracts::Wreck;

fn sim() -> Sim {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    Sim::new(GenConfig::with_seed(1), &c).unwrap_or_else(|e| panic!("{e}"))
}

/// A faction that values rescue.
fn carer(s: &Sim) -> usize {
    let tag = s.economy.contracts.tags.rescue;
    (0..s.factions.len())
        .find(|&f| s.economy.reputation.weight(f as u8, tag) > 0)
        .unwrap_or_else(|| panic!("no faction values rescue"))
}

/// A stranded crew in `system`, lasting until day 30.
fn wreck(system: u16) -> Wreck {
    Wreck {
        trader: 0,
        crew: 0,
        system,
        since: 0,
        until: 30,
        known: 0,
        contract: None,
        aboard: None,
    }
}

/// Every faction rich enough to post anything.
fn rich(s: &mut Sim) {
    for f in &mut s.factions {
        f.treasury = f.reserve + 1_000_000;
    }
    s.economy.contracts.funds.fill(1_000_000);
}

#[test]
fn hear_of_wrecks_wreck_in_hub_system_is_known_there() {
    let mut s = sim();
    let f = carer(&s);
    let hub = s.factions[f].hub;
    s.economy.contracts.wrecks.push(wreck(hub));
    s.hear_of_wrecks(0, hub);
    assert_eq!(s.economy.contracts.wrecks[0].known >> f & 1, 1);
}

#[test]
fn hear_of_wrecks_away_from_any_hub_learns_nothing() {
    let mut s = sim();
    let hubs: Vec<u16> = s.factions.iter().map(|f| f.hub).collect();
    let away = (0..60u16).find(|x| !hubs.contains(x)).unwrap_or(0);
    s.economy.contracts.wrecks.push(wreck(away));
    s.economy.traders[0].memory.clear();
    s.hear_of_wrecks(0, away);
    assert_eq!(s.economy.contracts.wrecks[0].known, 0);
}

#[test]
fn post_rescues_known_wreck_gets_a_rescue_lasting_as_long_as_the_crew() {
    let mut s = sim();
    rich(&mut s);
    let f = carer(&s);
    let mut w = wreck(s.factions[f].hub);
    w.known = 1 << f;
    s.economy.contracts.wrecks.push(w);
    let mut budgets = s.contract_budgets();
    s.post_rescues(&mut budgets);
    let id = s.economy.contracts.wrecks[0].contract;
    let c = id.and_then(|id| s.economy.contracts.get(id));
    let c = c.unwrap_or_else(|| panic!("no rescue posted"));
    assert_eq!(c.offer.deadline, 30);
    assert_eq!(c.payer, Payer::Faction(f as u8));
}

#[test]
fn post_rescues_unheard_wreck_gets_none() {
    let mut s = sim();
    rich(&mut s);
    let hub = s.factions[carer(&s)].hub;
    s.economy.contracts.wrecks.push(wreck(hub));
    let mut budgets = s.contract_budgets();
    s.post_rescues(&mut budgets);
    assert!(s.economy.contracts.wrecks[0].contract.is_none());
}

#[test]
fn post_paid_over_budget_posts_nothing() {
    let mut s = sim();
    let hub = s.factions[0].hub;
    let at = (s.economy.port(hub), hub);
    let task = Task::Scout {
        system: hub,
        world: at.0,
    };
    let before = s.economy.contracts.list.len();
    let mut budgets = vec![99; s.factions.len()];
    s.post_paid((0, at), task, (100, 0), &mut budgets);
    assert_eq!(s.economy.contracts.list.len(), before);
    assert_eq!(budgets[0], 99);
}

#[test]
fn contracts_day_rich_faction_posts_scouting_paid_from_treasury() {
    let mut s = sim();
    rich(&mut s);
    let was: Vec<u64> = s.factions.iter().map(|f| f.treasury).collect();
    s.contracts_day();
    let scouts = s.economy.contracts.stats.posted[1];
    assert!(scouts > 0);
    let spent: u64 = was
        .iter()
        .zip(&s.factions)
        .map(|(w, f)| w - f.treasury)
        .sum();
    assert!(spent >= scouts * u64::from(s.economy.contracts.tuning.scout.reward));
}

#[test]
fn return_refunds_go_back_to_the_treasury() {
    let mut s = sim();
    let was = s.factions[0].treasury;
    s.economy.refunds.push((0, 250));
    s.return_refunds();
    assert_eq!(s.factions[0].treasury, was + 250);
    assert!(s.economy.refunds.is_empty());
}

#[test]
fn contract_budgets_nothing_below_the_reserve() {
    let mut s = sim();
    s.factions[0].treasury = s.factions[0].reserve;
    assert_eq!(s.contract_budgets()[0], 0);
}

#[test]
fn fill_funds_adds_a_share_of_the_levy_up_to_the_cap() {
    let mut s = sim();
    let b = s.economy.contracts.tuning.board;
    let levy = s.accounts(0).0;
    assert!(levy > 0);
    s.fill_funds();
    assert_eq!(
        s.economy.contracts.funds[0],
        levy * u64::from(b.levy_pct) / 100
    );
    s.economy.contracts.funds[0] = levy * u64::from(b.fund_days);
    s.fill_funds();
    assert_eq!(s.economy.contracts.funds[0], levy * u64::from(b.fund_days));
}

#[test]
fn contract_budgets_is_the_fund_when_the_treasury_covers_it() {
    let mut s = sim();
    rich(&mut s);
    s.economy.contracts.funds[0] = 700;
    assert_eq!(s.contract_budgets()[0], 700);
}

#[test]
fn contracts_day_spending_comes_out_of_the_fund() {
    let mut s = sim();
    rich(&mut s);
    let was = s.factions[0].treasury;
    s.contracts_day();
    let spent = was - s.factions[0].treasury;
    let levy = s.accounts(0).0;
    let filled = 1_000_000_u64.min(levy * u64::from(s.economy.contracts.tuning.board.fund_days));
    assert_eq!(s.economy.contracts.funds[0], filled.saturating_sub(spent));
}
