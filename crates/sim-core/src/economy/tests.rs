use sim_data::Content;

use super::chart::Chart;
use super::trader::{Cargo, LocalMarket, Outlook, Pilot, Place, Plan, Sighting};
use super::world::{Rates, WorldEconomy, daily};
use super::*;
use crate::config::GenConfig;
use crate::time::HOURS_PER_DAY;

fn content() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e:?}"))
}

fn setup(seed: u64) -> (Galaxy, Economy) {
    let c = content();
    let galaxy = Galaxy::generate(&GenConfig::with_seed(seed), &c);
    let economy = Economy::new(&galaxy, &c, seed);
    (galaxy, economy)
}

fn run_days(e: &mut Economy, days: u64) {
    for d in 0..days {
        for h in 0..HOURS_PER_DAY {
            e.step_hour(d * HOURS_PER_DAY + h);
        }
        e.step_day();
    }
}

fn good(name: &str) -> usize {
    content()
        .economy
        .goods
        .keys()
        .position(|g| g == name)
        .unwrap_or_else(|| panic!("no good {name}"))
}

#[test]
fn economy_new_places_about_400_traders_for_60_systems() {
    let (_, e) = setup(1);
    let npcs: Vec<&Trader> = e
        .traders
        .iter()
        .filter(|t| t.pilot == Pilot::Planner)
        .collect();
    assert_eq!(npcs.len(), 402);
    assert!(npcs.iter().all(|t| !t.memory.is_empty()));
    assert_eq!(e.traders.len(), 403, "the NPCs plus the player");
}

#[test]
fn economy_new_populations_are_in_range() {
    let (_, e) = setup(2);
    for w in &e.worlds {
        let [min, max] = e.rates[usize::from(w.kind)].population;
        assert!((u64::from(min) * 1000..=u64::from(max) * 1000).contains(&w.people));
    }
}

#[test]
fn economy_same_seed_same_economy_after_a_month() {
    let (_, mut a) = setup(3);
    let (_, mut b) = setup(3);
    run_days(&mut a, 30);
    run_days(&mut b, 30);
    assert_eq!(a, b);
}

#[test]
fn economy_traders_trade_within_a_month() {
    let (_, mut e) = setup(4);
    run_days(&mut e, 30);
    assert!(e.stats.peak_daily > 0);
    assert!(e.traders.iter().any(|t| t.credits != 20_000));
}

#[test]
fn economy_traders_stay_on_known_systems() {
    let (g, mut e) = setup(5);
    run_days(&mut e, 40);
    let n = u16::try_from(g.systems.len()).unwrap_or(0);
    for t in &e.traders {
        match &t.place {
            Place::Docked { system, .. } | Place::Lost { system, .. } => assert!(*system < n),
            Place::Travelling { from, to, rest, .. } => {
                assert!(*from < n && *to < n && rest.iter().all(|s| *s < n));
            }
        }
    }
}

#[test]
fn world_with_needs_met_makes_its_goods() {
    let (_, e) = setup(6);
    let food = good("food");
    let c = content();
    let farm = e
        .worlds
        .iter()
        .position(|w| e.rates[usize::from(w.kind)].makes[food] > 0)
        .unwrap_or_else(|| panic!("no farm"));
    let mut w = e.worlds[farm].clone();
    let r = &e.rates[usize::from(w.kind)];
    let before = w.stock[food];
    w.step_day(r, &c.economy.tuning.market, &c.economy.tuning.production);
    assert!(w.stock[food] > before.saturating_sub(daily(r.needs[food], w.people)));
    assert_eq!(w.met_pct, 100);
}

#[test]
fn world_without_inputs_makes_less_and_shrinks() {
    let (_, e) = setup(7);
    let c = content();
    let t = &c.economy.tuning;
    let i = e
        .worlds
        .iter()
        .position(|w| e.rates[usize::from(w.kind)].inputs.iter().any(|x| *x > 0))
        .unwrap_or_else(|| panic!("no world with inputs"));
    let mut starved = e.worlds[i].clone();
    let r = e.rates[usize::from(starved.kind)].clone();
    for (g, s) in starved.stock.iter_mut().enumerate() {
        if r.needs[g] > 0 {
            *s = 0;
        }
    }
    let people = starved.people;
    starved.step_day(&r, &t.market, &t.production);
    assert_eq!(starved.met_pct, 0);
    assert!(starved.people < people);
}

#[test]
fn shortages_are_counted_when_they_start() {
    let (_, mut e) = setup(8);
    let food = good("food");
    let hungry = e
        .worlds
        .iter()
        .position(|w| e.rates[usize::from(w.kind)].makes[food] == 0)
        .unwrap_or(0);
    e.worlds[hungry].stock[food] = 0;
    let before = e.stats.shortages_started;
    e.step_day();
    assert!(e.shortages(hungry) & 1 << food != 0);
    assert!(e.stats.shortages_started > before);
}

/// A two-good market's data, to borrow `LocalMarket` views from.
struct Owned {
    prices: Vec<u32>,
    target: Vec<u64>,
    stock: Vec<u64>,
    usage: Vec<u64>,
}

impl Owned {
    fn view(&self, world: u16) -> LocalMarket<'_> {
        LocalMarket {
            world,
            prices: &self.prices,
            target: &self.target,
            stock: &self.stock,
            use_per_day: &self.usage,
            needed: 0,
            people: 1000,
            short: 0,
            met_pct: 100,
            influence: &[],
            forces: &[],
            board: [0; 4],
        }
    }
}

/// Good 0 at `price` with `for_sale` units; good 1 at 50, none for sale.
fn market(price: u32, for_sale: u64) -> Owned {
    Owned {
        prices: vec![price, 50],
        target: vec![0, 1],
        stock: vec![for_sale, 0],
        usage: vec![0, 0],
    }
}

/// A market seen on `day` paying `price` for good 0 (base 10, wanting
/// 1000 units, so its stock was 10 * 1000 / price), and not buying good 1.
fn sighting(world: u16, system: u16, day: u32, price: u32) -> Sighting {
    Sighting {
        world,
        system,
        day,
        stock: vec![10 * 1000 / price, 0],
        target: vec![1000, 0],
        needed: 0,
        people: 1000,
        short: 0,
        met_pct: 100,
        influence: Vec::new(),
        forces: Vec::new(),
        board: [0; 4],
    }
}

const BASES: [u32; 2] = [10, 50];

/// Market rules with a fixed 20-day cover, so these tests do not move when
/// the data is retuned.
fn market_tuning() -> sim_data::economy::MarketTuning {
    sim_data::economy::MarketTuning {
        cover_days: 20,
        ..content().economy.tuning.market
    }
}

fn trader(memory: Vec<Sighting>) -> Trader {
    Trader {
        pilot: Pilot::Planner,
        bulk: false,
        place: Place::Docked {
            system: 0,
            world: 0,
            until: 0,
        },
        hold: Vec::new(),
        credits: 100_000,
        memory,
        memory_cap: 16,
        avoid: Vec::new(),
        last_raid: None,
        hire: None,
        chart: Chart::all(3),
        rng: RngStream::derive(1, key(99, 0)),
        crew: 0,
        alignment: [0, 0],
        refused: Vec::new(),
        told: Vec::new(),
        job: None,
        heard_boards: Vec::new(),
    }
}

/// The planner's view of trader `t` (what it knows about itself).
fn me_of(t: &Trader) -> super::trader::Me<'_> {
    super::trader::Me {
        bulk: t.bulk,
        credits: t.credits,
        cargo: t.hold.first().copied(),
        memory: &t.memory,
        avoid: &t.avoid,
        refused: &t.refused,
    }
}

fn tuning() -> TraderTuning {
    TraderTuning {
        explore_pct: 0,
        ..content().economy.tuning.traders
    }
}

/// A line of systems 0 - 1 - 2, 10 hours per lane.
fn line_routes() -> Routes {
    let c = content();
    let mut g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    g.systems.truncate(3);
    g.lanes = vec![
        crate::galaxy::Lane {
            a: 0,
            b: 1,
            hours: 10,
        },
        crate::galaxy::Lane {
            a: 1,
            b: 2,
            hours: 10,
        },
    ];
    routes_of(&g)
}

fn outlook<'a>(
    local: &'a [LocalMarket<'a>],
    routes: &'a Routes,
    t: &'a TraderTuning,
    m: &'a sim_data::economy::MarketTuning,
) -> Outlook<'a> {
    Outlook {
        here: 0,
        at: 0,
        day: 10,
        local,
        neighbours: &[1],
        routes,
        tuning: t,
        bulk_goods: 0b1,
        bases: &BASES,
        market: m,
    }
}

#[test]
fn plan_buys_where_remembered_margin_per_hour_is_best() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let m = market(10, 1000);
    let here = [m.view(0)];
    // Near market pays 30; far market pays 34 but is twice the trip.
    let mut tr = trader(vec![sighting(5, 1, 10, 30), sighting(6, 2, 10, 34)]);
    let plan = tr.plan(&outlook(&here, &routes, &t, &mt));
    assert!(
        matches!(
            plan,
            Plan::Buy {
                good: 0,
                sell_at: 5,
                system: 1,
                ..
            }
        ),
        "{plan:?}"
    );
}

#[test]
fn plan_without_memory_explores_a_neighbour() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let m = market(10, 1000);
    let here = [m.view(0)];
    let plan = trader(Vec::new()).plan(&outlook(&here, &routes, &t, &mt));
    assert_eq!(plan, Plan::Explore { system: 1 });
}

#[test]
fn plan_ignores_thin_margins() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let m = market(10, 1000);
    let here = [m.view(0)];
    let plan = trader(vec![sighting(5, 1, 10, 11)]).plan(&outlook(&here, &routes, &t, &mt));
    assert_eq!(plan, Plan::Explore { system: 1 });
}

#[test]
fn plan_distrusts_old_memories() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let m = market(18, 1000);
    let here = [m.view(0)];
    let mut o = outlook(&here, &routes, &t, &mt);
    o.day = 25;
    // Seen today paying 40 (its ceiling): worth buying at 18.
    let mut fresh = trader(vec![sighting(5, 1, 25, 40)]);
    assert!(matches!(fresh.plan(&o), Plan::Buy { .. }));
    // Seen 25 days ago it is trusted at 50%: 20, under 18 plus the margin.
    let mut old = trader(vec![sighting(5, 1, 0, 40)]);
    assert_eq!(old.plan(&o), Plan::Explore { system: 1 });
}

#[test]
fn plan_expects_a_full_market_to_have_used_its_stock() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let m = market(14, 1000);
    let here = [m.view(0)];
    let mut o = outlook(&here, &routes, &t, &mt);
    o.day = 25;
    // Seen today at its wanted stock it pays base (10): not worth it.
    let mut today = trader(vec![sighting(5, 1, 25, 10)]);
    assert_eq!(today.plan(&o), Plan::Explore { system: 1 });
    // Seen full 15 days ago, it has used 750 of its 1000 since: price 40,
    // trusted at 70% = 28, worth buying at 14.
    let mut earlier = trader(vec![sighting(5, 1, 10, 10)]);
    assert!(matches!(earlier.plan(&o), Plan::Buy { .. }));
}

#[test]
fn plan_with_unsold_cargo_carries_it_to_a_buyer() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let mut tr = trader(vec![sighting(6, 2, 10, 40)]);
    tr.hold = vec![Cargo {
        good: 0,
        qty: 100,
        paid: 10,
        sell_at: 0,
    }];
    let plan = tr.plan(&outlook(&[], &routes, &t, &mt));
    assert_eq!(
        plan,
        Plan::Carry {
            sell_at: 6,
            system: 2
        }
    );
}

#[test]
fn observe_keeps_the_newest_sightings() {
    let mut tr = trader(vec![sighting(1, 1, 1, 5), sighting(2, 2, 2, 5)]);
    let m = market(10, 0);
    tr.observe(0, 9, &[m.view(7)], 2);
    let worlds: Vec<u16> = tr.memory.iter().map(|s| s.world).collect();
    assert_eq!(worlds, vec![2, 7]);
}

#[test]
fn observe_records_goods_not_bought_as_wanting_none() {
    let mut tr = trader(Vec::new());
    let mut m = market(10, 0);
    m.target[0] = 0;
    tr.observe(0, 1, &[m.view(3)], 4);
    assert_eq!(tr.memory[0].target, vec![0, 1]);
}

#[test]
fn observe_seeing_a_world_again_replaces_it_and_moves_it_last() {
    let mut tr = trader(vec![sighting(1, 1, 1, 5), sighting(2, 2, 2, 5)]);
    let m = market(10, 300);
    tr.observe(0, 9, &[m.view(1)], 4);
    let worlds: Vec<u16> = tr.memory.iter().map(|s| s.world).collect();
    assert_eq!(worlds, vec![2, 1]);
    assert_eq!(tr.memory[1].stock, vec![300, 0]);
    assert_eq!(tr.memory[1].day, 9);
}

#[test]
fn buyable_here_includes_only_goods_on_sale() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let m = market(10, 1000);
    let here = [m.view(0)];
    let o = outlook(&here, &routes, &t, &mt);
    assert_eq!(me_of(&trader(Vec::new())).buyable_here(&o), 0b01);
}

#[test]
fn buyable_here_bulk_skips_goods_it_cannot_carry() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let m = market(10, 1000);
    let here = [m.view(0)];
    let mut o = outlook(&here, &routes, &t, &mt);
    o.bulk_goods = 0b10;
    let mut tr = trader(Vec::new());
    tr.bulk = true;
    assert_eq!(me_of(&tr).buyable_here(&o), 0);
}

#[test]
fn buyable_here_with_no_markets_is_empty() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let o = outlook(&[], &routes, &t, &mt);
    assert_eq!(me_of(&trader(Vec::new())).buyable_here(&o), 0);
}

#[test]
fn load_new_good_adds_a_lot() {
    let mut tr = trader(Vec::new());
    tr.load(2, 100, 1_200, 7);
    assert_eq!(
        tr.hold,
        vec![Cargo {
            good: 2,
            qty: 100,
            paid: 12,
            sell_at: 7
        }]
    );
}

#[test]
fn load_same_good_merges_at_average_paid() {
    let mut tr = trader(Vec::new());
    tr.load(2, 100, 1_000, 7);
    tr.load(2, 300, 6_000, 7);
    assert_eq!(tr.hold.len(), 1);
    assert_eq!(tr.hold[0].qty, 400);
    assert_eq!(tr.hold[0].paid, 17);
}

#[test]
fn load_zero_units_changes_nothing() {
    let mut tr = trader(Vec::new());
    tr.load(2, 0, 0, 7);
    assert!(tr.hold.is_empty());
}

#[test]
fn held_sums_every_lot() {
    let mut tr = trader(Vec::new());
    tr.load(0, 100, 1_000, 0);
    tr.load(1, 40, 2_000, 0);
    assert_eq!(tr.held(), 140);
}

#[test]
fn unload_part_of_a_lot_keeps_the_rest() {
    let mut tr = trader(Vec::new());
    tr.load(0, 100, 1_000, 0);
    assert_eq!(tr.unload(0, 30), 30);
    assert_eq!(tr.hold[0].qty, 70);
}

#[test]
fn unload_more_than_held_empties_the_lot() {
    let mut tr = trader(Vec::new());
    tr.load(0, 100, 1_000, 0);
    assert_eq!(tr.unload(0, 500), 100);
    assert!(tr.hold.is_empty());
}

#[test]
fn unload_good_not_held_takes_nothing() {
    let mut tr = trader(Vec::new());
    assert_eq!(tr.unload(3, 10), 0);
}

#[test]
fn routes_path_follows_the_line() {
    let r = line_routes();
    assert_eq!(r.path(0, 2), vec![1, 2]);
    assert_eq!(r.hours(0, 2), 20);
    assert!(r.path(1, 1).is_empty());
}

/// A world that does not make food or water, its people's needs stocked
/// at `pct` % of the wanted stock (and everything else plentiful).
fn importer_stocked_at(pct: u64) -> (WorldEconomy, Rates) {
    let (_, e) = setup(3);
    let (food, water) = (good("food"), good("water"));
    let i = e
        .worlds
        .iter()
        .position(|w| {
            let r = &e.rates[usize::from(w.kind)];
            r.makes[food] == 0 && r.makes[water] == 0
        })
        .unwrap_or_else(|| panic!("no importer"));
    let mut w = e.worlds[i].clone();
    let r = e.rates[usize::from(w.kind)].clone();
    for g in 0..w.stock.len() {
        let full = w.target(g).max(1) * 2;
        w.stock[g] = if r.needs[g] > r.inputs[g] {
            w.target(g) * pct / 100
        } else {
            full
        };
    }
    (w, r)
}

#[test]
fn world_fed_and_well_stocked_grows() {
    let c = content();
    let (mut w, r) = importer_stocked_at(110);
    let before = w.people;
    w.step_day(&r, &c.economy.tuning.market, &c.economy.tuning.production);
    assert!(w.people > before);
}

/// Worlds that grew on half-empty larders drew the food small worlds near
/// them needed (seed 93, world 187).
#[test]
fn world_fed_but_below_its_wanted_stock_does_not_grow() {
    let c = content();
    let (mut w, r) = importer_stocked_at(90);
    let before = w.people;
    w.step_day(&r, &c.economy.tuning.market, &c.economy.tuning.production);
    assert!(w.fed_pct >= c.economy.tuning.production.met_for_growth_pct);
    assert_eq!(w.people, before);
}

#[test]
fn world_fed_but_running_down_its_stock_does_not_grow() {
    let c = content();
    let (mut w, r) = importer_stocked_at(20);
    let before = w.people;
    w.step_day(&r, &c.economy.tuning.market, &c.economy.tuning.production);
    assert!(w.fed_pct >= c.economy.tuning.production.met_for_growth_pct);
    assert_eq!(w.people, before);
}

/// A market at `price` for good 0 wanting 1000 and holding `stock`.
fn buyer(price: u32, stock: u64) -> Owned {
    Owned {
        prices: vec![price, 50],
        target: vec![1000, 1],
        stock: vec![stock, 0],
        usage: vec![0, 0],
    }
}

#[test]
fn plan_buys_here_to_sell_at_another_world_in_the_system() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let (seller, short) = (market(10, 1000), buyer(40, 100));
    let here = [seller.view(0), short.view(1)];
    let plan = trader(Vec::new()).plan(&outlook(&here, &routes, &t, &mt));
    assert_eq!(
        plan,
        Plan::Buy {
            world: 0,
            good: 0,
            qty: 400,
            sell_at: 1,
            system: 0
        }
    );
}

#[test]
fn plan_in_system_takes_only_what_the_buyer_has_room_for() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let (seller, short) = (market(10, 1000), buyer(40, 900));
    let here = [seller.view(0), short.view(1)];
    let plan = trader(Vec::new()).plan(&outlook(&here, &routes, &t, &mt));
    assert!(
        matches!(
            plan,
            Plan::Buy {
                qty: 100,
                sell_at: 1,
                ..
            }
        ),
        "{plan:?}"
    );
}

#[test]
fn plan_in_system_ignores_thin_margins() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let (seller, short) = (market(10, 1000), buyer(11, 100));
    let here = [seller.view(0), short.view(1)];
    let plan = trader(Vec::new()).plan(&outlook(&here, &routes, &t, &mt));
    assert_eq!(plan, Plan::Explore { system: 1 });
}

/// Trader 0 flying between two planets of a system until hour `until`,
/// holding food for the second; returns (economy, system, that planet, food).
fn in_system_run(until: u64) -> (Economy, u16, u16, usize) {
    let (_, mut e) = setup(1);
    let food = good("food");
    let system = (0..e.system_worlds.len())
        .find(|&s| e.system_worlds[s].len() >= 2)
        .and_then(|s| u16::try_from(s).ok())
        .unwrap_or(0);
    let to = e.system_worlds[usize::from(system)][1];
    let t = &mut e.traders[0];
    t.pilot = Pilot::Planner;
    t.place = Place::Travelling {
        from: system,
        to: system,
        depart: until.saturating_sub(1),
        arrive: until,
        rest: Vec::new(),
        land: to,
    };
    t.hold = vec![Cargo {
        good: u8::try_from(food).unwrap_or(0),
        qty: 50,
        paid: 1,
        sell_at: to,
    }];
    (e, system, to, food)
}

#[test]
fn in_system_run_sells_on_landing() {
    let (mut e, _, to, food) = in_system_run(5);
    let before = e.worlds[usize::from(to)].stock[food];
    e.step_moves(5);
    assert!(e.traders[0].hold.is_empty());
    assert_eq!(e.worlds[usize::from(to)].stock[food], before + 50);
}

#[test]
fn in_system_run_sells_nothing_before_landing() {
    let (mut e, _, _, _) = in_system_run(5);
    e.step_moves(4);
    assert_eq!(e.traders[0].hold.len(), 1);
}

#[test]
fn in_system_run_never_sells_for_a_commanded_trader() {
    let (mut e, _, _, _) = in_system_run(5);
    e.traders[0].pilot = Pilot::Commands;
    e.step_moves(5);
    assert_eq!(e.traders[0].hold.len(), 1);
}

#[test]
fn cargo_for_another_planet_here_is_kept_on_landing() {
    let (mut e, system, to, food) = in_system_run(5);
    let other = e.system_worlds[usize::from(system)][0];
    e.dock(0, system, other, 5);
    assert_eq!(e.traders[0].hold.len(), 1);
    let lot = e.traders[0].hold[0];
    assert!(!e.sells_at(other, lot) && e.sells_at(to, lot));
    assert_eq!(usize::from(lot.good), food);
}

#[test]
fn plan_flies_to_the_planet_where_a_better_run_starts() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    // Nothing for sale at planet 0; planet 1 sells cheap what 2 wants.
    let (empty, seller, short) = (market(10, 0), market(10, 1000), buyer(40, 100));
    let here = [empty.view(0), seller.view(1), short.view(2)];
    let plan = trader(Vec::new()).plan(&outlook(&here, &routes, &t, &mt));
    assert_eq!(
        plan,
        Plan::Fetch {
            world: 1,
            system: 0
        }
    );
}

#[test]
fn plan_prefers_the_same_run_from_the_planet_it_is_at() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let (a, b, short) = (market(10, 1000), market(10, 1000), buyer(40, 100));
    let here = [a.view(0), b.view(1), short.view(2)];
    let plan = trader(Vec::new()).plan(&outlook(&here, &routes, &t, &mt));
    assert!(matches!(plan, Plan::Buy { world: 0, .. }), "{plan:?}");
}

#[test]
fn plan_carries_cargo_to_another_planet_of_the_system_that_buys_it() {
    let routes = line_routes();
    let (t, mt) = (tuning(), market_tuning());
    let (none, short) = (market(10, 0), buyer(40, 100));
    let here = [none.view(0), short.view(1)];
    let mut tr = trader(Vec::new());
    tr.hold = vec![Cargo {
        good: 0,
        qty: 100,
        paid: 10,
        sell_at: 9,
    }];
    let plan = tr.plan(&outlook(&here, &routes, &t, &mt));
    assert_eq!(
        plan,
        Plan::Carry {
            sell_at: 1,
            system: 0
        }
    );
}

#[test]
fn step_day_in_parallel_matches_serial_exactly() {
    let (_, mut serial) = setup(3);
    let mut parallel = serial.clone();
    parallel.parallel = true;
    run_days(&mut serial, 30);
    run_days(&mut parallel, 30);
    assert_eq!(serial.worlds, parallel.worlds);
}

#[test]
fn plan_steers_clear_of_a_system_it_avoids() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let m = market(10, 1000);
    let here = [m.view(0)];
    let mut tr = trader(vec![sighting(5, 1, 10, 30), sighting(6, 2, 10, 34)]);
    tr.avoid = vec![(1, 11)];
    let plan = tr.plan(&outlook(&here, &routes, &t, &mt));
    assert!(matches!(plan, Plan::Buy { system: 2, .. }), "{plan:?}");
}

#[test]
fn plan_avoid_expired_is_ignored() {
    let routes = line_routes();
    let t = tuning();
    let mt = market_tuning();
    let m = market(10, 1000);
    let here = [m.view(0)];
    let mut tr = trader(vec![sighting(5, 1, 10, 30), sighting(6, 2, 10, 34)]);
    tr.avoid = vec![(1, 10)];
    let plan = tr.plan(&outlook(&here, &routes, &t, &mt));
    assert!(matches!(plan, Plan::Buy { system: 1, .. }), "{plan:?}");
}

#[test]
fn lose_share_takes_percent_of_each_lot_at_least_one() {
    let mut tr = trader(Vec::new());
    tr.load(0, 100, 1_000, 7);
    tr.load(1, 1, 10, 7);
    assert_eq!(tr.lose_share(50), vec![(0, 50), (1, 1)]);
    assert_eq!(tr.held(), 50);
    assert_eq!(tr.hold.len(), 1, "an emptied lot is dropped");
}

#[test]
fn lose_share_empty_hold_takes_nothing() {
    assert!(trader(Vec::new()).lose_share(50).is_empty());
}

#[test]
fn avoid_until_replaces_same_system_and_forgets_expired() {
    let mut tr = trader(Vec::new());
    tr.avoid = vec![(1, 5), (2, 50)];
    tr.avoid_until(2, 10, 100);
    assert_eq!(tr.avoid, vec![(2, 100)]);
}

#[test]
fn avoid_until_full_list_drops_oldest() {
    let mut tr = trader(Vec::new());
    tr.avoid = (0..8).map(|s| (s, 100)).collect();
    tr.avoid_until(9, 0, 100);
    assert_eq!(tr.avoid.len(), super::trader::AVOID_MAX);
    assert_eq!(tr.avoid.first(), Some(&(1, 100)));
    assert_eq!(tr.avoid.last(), Some(&(9, 100)));
}

#[test]
fn strip_takes_a_share_of_every_stock_and_pays_its_value() {
    let (_, mut e) = setup(1);
    let w = 0;
    let before: Vec<u64> = e.worlds[w].stock.clone();
    let prices: Vec<u32> = e.worlds[w].price.clone();
    let value = e.strip(w, 30);
    let mut expected = 0u64;
    for (g, &s) in before.iter().enumerate() {
        let taken = s * 30 / 100;
        assert_eq!(e.worlds[w].stock[g], s - taken);
        expected += taken * u64::from(prices[g]);
    }
    assert_eq!(value, expected);
}

#[test]
fn strip_zero_pct_takes_nothing() {
    let (_, mut e) = setup(1);
    let before = e.worlds[0].stock.clone();
    assert_eq!(e.strip(0, 0), 0);
    assert_eq!(e.worlds[0].stock, before);
}

#[test]
fn strip_unknown_world_is_nothing() {
    let (_, mut e) = setup(1);
    assert_eq!(e.strip(usize::MAX, 50), 0);
}
