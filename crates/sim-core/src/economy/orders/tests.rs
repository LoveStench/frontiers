use sim_data::Content;

use super::*;
use crate::config::GenConfig;
use crate::economy::trader::{Plan, Trader};
use crate::economy::trading::RECENT_TRADES;
use crate::galaxy::{Galaxy, RegionRole};

fn setup() -> (Galaxy, Economy) {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let galaxy = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let economy = Economy::new(&galaxy, &c, 1);
    (galaxy, economy)
}

fn player(e: &Economy) -> usize {
    e.player.unwrap_or_else(|| panic!("no player"))
}

fn here(e: &Economy) -> u16 {
    match e.traders[player(e)].place {
        Place::Docked { system, .. } => system,
        Place::Travelling { .. } | Place::Lost { .. } => panic!("player not docked"),
    }
}

/// The planet the player is docked at.
fn planet(e: &Economy) -> u16 {
    match e.traders[player(e)].place {
        Place::Docked { world, .. } => world,
        Place::Travelling { .. } | Place::Lost { .. } => panic!("player not docked"),
    }
}

/// Another planet of the system the player is docked in.
fn other_planet(e: &Economy) -> u16 {
    let at = planet(e);
    let here = &e.system_worlds[usize::from(here(e))];
    let other = here.iter().copied().find(|&w| w != at);
    other.unwrap_or_else(|| panic!("one planet here"))
}

/// Spare stock of some good at the player's planet: (world, good, spare).
fn spare_here(e: &Economy) -> (u16, u8, u64) {
    let w = planet(e);
    let world = &e.worlds[usize::from(w)];
    for g in 0..world.stock.len() {
        let spare = world.stock[g].saturating_sub(world.target(g));
        if spare >= 10 {
            return (w, u8::try_from(g).unwrap_or(0), spare);
        }
    }
    panic!("nothing spare at the start planet");
}

/// The player's planet and a good it buys.
fn buyer_here(e: &Economy) -> (u16, u8) {
    let w = planet(e);
    let world = &e.worlds[usize::from(w)];
    let g = (0..world.stock.len()).find(|&g| world.target(g) > 0);
    let g = g.unwrap_or_else(|| panic!("no buyer at the start planet"));
    (w, u8::try_from(g).unwrap_or(0))
}

fn buy(e: &mut Economy, (world, good, qty): (u16, u8, u32)) -> Result<(), OrderError> {
    let p = player(e);
    e.order(p, Order::Buy { world, good, qty }, 0)
}

fn sell(e: &mut Economy, (world, good, qty): (u16, u8, u32)) -> Result<(), OrderError> {
    let p = player(e);
    e.order(p, Order::Sell { world, good, qty }, 0)
}

fn travel(e: &mut Economy, system: u16, hour: u64) -> Result<(), OrderError> {
    let p = player(e);
    e.order(
        p,
        Order::TravelTo {
            system,
            world: None,
        },
        hour,
    )
}

#[test]
fn player_starts_docked_at_the_starter_capital_with_its_region_charted() {
    let (g, e) = setup();
    let t = &e.traders[player(&e)];
    let starter = g.regions.iter().position(|r| r.role == RegionRole::Starter);
    let starter = starter.unwrap_or_else(|| panic!("no starter region"));
    assert_eq!(here(&e), g.regions[starter].capital);
    for (s, sys) in g.systems.iter().enumerate() {
        let s = u16::try_from(s).unwrap_or(0);
        let inside = sys.region.map(usize::from) == Some(starter);
        assert_eq!(t.chart.contains(s), inside, "system {s}");
    }
    assert_eq!(t.pilot, Pilot::Commands);
    assert!(t.hold.is_empty() && t.memory.is_empty());
}

#[test]
fn buy_spare_stock_moves_goods_and_credits() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    let stock = e.worlds[usize::from(w)].stock[usize::from(g)];
    let cost = e.buy_cost(player(&e), w, g, 10);
    let credits = e.traders[player(&e)].credits;
    assert_eq!(buy(&mut e, (w, g, 10)), Ok(()));
    let t = &e.traders[player(&e)];
    assert_eq!(t.credits, credits - cost);
    assert_eq!(t.held(), 10);
    assert_eq!(e.worlds[usize::from(w)].stock[usize::from(g)], stock - 10);
}

#[test]
fn buy_more_than_spare_is_refused() {
    let (_, mut e) = setup();
    let (w, g, spare) = spare_here(&e);
    e.trading.capacity = u32::MAX;
    let p = player(&e);
    e.traders[p].credits = u64::MAX / 4;
    let qty = u32::try_from(spare + 1).unwrap_or(u32::MAX);
    assert_eq!(
        buy(&mut e, (w, g, qty)),
        Err(OrderError::OnlySpare { spare })
    );
}

#[test]
fn buy_with_nothing_spare_is_refused() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    let target = e.worlds[usize::from(w)].target(usize::from(g));
    e.worlds[usize::from(w)].stock[usize::from(g)] = target;
    let keeps_days = e.market.cover_days;
    assert_eq!(
        buy(&mut e, (w, g, 1)),
        Err(OrderError::NoneForSale { keeps_days })
    );
}

#[test]
fn buy_past_hold_room_is_refused() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    let p = player(&e);
    let cap = e.capacity(p);
    e.traders[p].load(g.wrapping_add(1), cap - 5, 0, NO_WORLD);
    assert_eq!(
        buy(&mut e, (w, g, 6)),
        Err(OrderError::HoldFull { room: 5 })
    );
}

#[test]
fn buy_without_the_credits_is_refused() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    let p = player(&e);
    e.traders[p].credits = 0;
    let cost = e.buy_cost(p, w, g, 10);
    assert_eq!(
        buy(&mut e, (w, g, 10)),
        Err(OrderError::CannotAfford { cost, credits: 0 })
    );
}

#[test]
fn buy_zero_units_is_refused() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    assert_eq!(buy(&mut e, (w, g, 0)), Err(OrderError::ZeroQuantity));
}

#[test]
fn buy_unknown_good_is_refused() {
    let (_, mut e) = setup();
    let (w, _, _) = spare_here(&e);
    assert_eq!(buy(&mut e, (w, 200, 1)), Err(OrderError::NoSuchGood));
}

#[test]
fn buy_at_a_world_elsewhere_is_refused() {
    let (_, mut e) = setup();
    let sys = here(&e);
    let elsewhere = (0..e.worlds.len()).find(|&w| e.world_system[w] != sys);
    let w = u16::try_from(elsewhere.unwrap_or(0)).unwrap_or(0);
    assert_eq!(buy(&mut e, (w, 0, 1)), Err(OrderError::WorldNotHere));
}

#[test]
fn bulk_trader_cannot_buy_goods_outside_its_tier() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    let p = player(&e);
    e.traders[p].bulk = true;
    e.bulk_goods &= !(1 << g);
    assert_eq!(buy(&mut e, (w, g, 1)), Err(OrderError::NotCarried));
}

#[test]
fn sell_to_a_buyer_earns_credits_and_empties_the_hold() {
    let (_, mut e) = setup();
    let (w, g) = buyer_here(&e);
    let p = player(&e);
    e.traders[p].load(g, 20, 200, NO_WORLD);
    let credits = e.traders[p].credits;
    assert_eq!(sell(&mut e, (w, g, 20)), Ok(()));
    assert!(e.traders[p].credits > credits);
    assert!(e.traders[p].hold.is_empty());
}

#[test]
fn sell_more_than_held_is_refused() {
    let (_, mut e) = setup();
    let (w, g) = buyer_here(&e);
    let p = player(&e);
    e.traders[p].load(g, 5, 50, NO_WORLD);
    assert_eq!(
        sell(&mut e, (w, g, 6)),
        Err(OrderError::NotHeld { held: 5 })
    );
}

#[test]
fn sell_to_a_world_that_does_not_buy_is_refused() {
    let (_, mut e) = setup();
    let (w, g) = buyer_here(&e);
    e.worlds[usize::from(w)].target[usize::from(g)] = 0;
    let p = player(&e);
    e.traders[p].load(g, 5, 50, NO_WORLD);
    assert_eq!(sell(&mut e, (w, g, 5)), Err(OrderError::DoesNotBuy));
}

#[test]
fn orders_to_an_npc_trader_are_refused() {
    let (_, mut e) = setup();
    assert_eq!(e.order(0, Order::Stop, 0), Err(OrderError::NotCommanded));
    assert_eq!(
        e.order(usize::MAX, Order::Stop, 0),
        Err(OrderError::NotCommanded)
    );
}

#[test]
fn trades_are_noted_at_the_system_and_capped() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    for _ in 0..RECENT_TRADES + 2 {
        assert_eq!(buy(&mut e, (w, g, 1)), Ok(()));
    }
    let list = &e.recent[usize::from(here(&e))];
    assert_eq!(list.len(), RECENT_TRADES);
    let last = list[RECENT_TRADES - 1];
    assert_eq!(
        (last.world, last.good, last.qty, last.sold),
        (w, g, 1, false)
    );
    assert_eq!(last.trader, u32::try_from(player(&e)).unwrap_or(0));
}

/// A charted neighbour of the start system, and the lane's hours.
fn charted_neighbour(e: &Economy) -> (u16, u32) {
    let p = player(e);
    let lanes = &e.lanes[usize::from(here(e))];
    let found = lanes.iter().find(|(o, _)| e.traders[p].chart.contains(*o));
    *found.unwrap_or_else(|| panic!("no charted neighbour"))
}

#[test]
fn travel_sets_off_and_writes_down_the_markets_left_behind() {
    let (_, mut e) = setup();
    let (to, hours) = charted_neighbour(&e);
    let from = here(&e);
    assert_eq!(travel(&mut e, to, 5), Ok(()));
    let t = &e.traders[player(&e)];
    assert_eq!(
        t.place,
        Place::Travelling {
            from,
            to,
            depart: 5,
            arrive: 5 + u64::from(hours),
            rest: Vec::new(),
            land: NO_WORLD,
        }
    );
    assert!(t.memory.iter().all(|s| s.system == from));
    assert_eq!(t.memory.len(), e.system_worlds[usize::from(from)].len());
}

#[test]
fn commanded_departure_is_still_listed_when_the_next_hour_ends() {
    // Raids read the hour's departures after `step_hour`; a departure
    // ordered between hours must still be there, as a planner's is.
    let (_, mut e) = setup();
    let (to, _) = charted_neighbour(&e);
    let (from, p) = (here(&e), player(&e));
    assert_eq!(travel(&mut e, to, 5), Ok(()));
    e.step_hour(6);
    assert!(e.departures.contains(&(p, from, to)));
}

#[test]
fn trading_while_under_way_is_refused() {
    let (_, mut e) = setup();
    let (w, g, _) = spare_here(&e);
    let (to, _) = charted_neighbour(&e);
    assert_eq!(travel(&mut e, to, 0), Ok(()));
    assert_eq!(buy(&mut e, (w, g, 1)), Err(OrderError::NotDocked));
}

#[test]
fn travel_to_where_you_are_is_refused() {
    let (_, mut e) = setup();
    let sys = here(&e);
    assert_eq!(travel(&mut e, sys, 0), Err(OrderError::AlreadyThere));
}

#[test]
fn travel_off_the_charts_is_refused() {
    let (_, mut e) = setup();
    let p = player(&e);
    let far = (0..e.lanes.len()).find(|&s| {
        let s = u16::try_from(s).unwrap_or(0);
        !e.traders[p].chart.contains(s)
            && e.lanes[usize::from(s)]
                .iter()
                .all(|(o, _)| !e.traders[p].chart.contains(*o))
    });
    let far = u16::try_from(far.unwrap_or_else(|| panic!("no far system"))).unwrap_or(0);
    assert_eq!(travel(&mut e, far, 0), Err(OrderError::NoRoute));
}

#[test]
fn travel_to_a_system_that_does_not_exist_is_refused() {
    let (_, mut e) = setup();
    assert_eq!(travel(&mut e, u16::MAX, 0), Err(OrderError::NoSuchSystem));
}

#[test]
fn stop_clears_the_rest_of_the_route() {
    let (_, mut e) = setup();
    let p = player(&e);
    let start = here(&e);
    let far = (0..e.lanes.len())
        .filter_map(|s| u16::try_from(s).ok())
        .find(|&s| e.route(p, start, s).is_some_and(|r| r.len() >= 2));
    let far = far.unwrap_or_else(|| panic!("no two-hop route"));
    assert_eq!(travel(&mut e, far, 0), Ok(()));
    assert_eq!(e.order(p, Order::Stop, 0), Ok(()));
    assert!(matches!(&e.traders[p].place, Place::Travelling { rest, .. } if rest.is_empty()));
}

#[test]
fn stop_while_docked_is_refused() {
    let (_, mut e) = setup();
    let p = player(&e);
    assert_eq!(e.order(p, Order::Stop, 0), Err(OrderError::NotTravelling));
}

#[test]
fn commanded_trader_waits_docked_until_ordered() {
    let (_, mut e) = setup();
    let before = e.traders[player(&e)].clone();
    for h in 0..500 {
        e.step_hour(h);
    }
    assert_eq!(e.traders[player(&e)], before);
}

#[test]
fn commanded_trader_docks_on_arrival_without_selling_and_charts_it() {
    let (_, mut e) = setup();
    let p = player(&e);
    let start = here(&e);
    let unknown = e.lanes[usize::from(start)]
        .iter()
        .find(|(o, _)| !e.traders[p].chart.contains(*o))
        .copied();
    let (to, hours) = unknown.unwrap_or_else(|| charted_neighbour(&e));
    e.traders[p].load(0, 10, 100, NO_WORLD);
    assert_eq!(travel(&mut e, to, 0), Ok(()));
    for h in 0..=u64::from(hours) {
        e.step_hour(h);
    }
    let t = &e.traders[p];
    assert_eq!(
        t.place,
        Place::Docked {
            system: to,
            world: e.port(to),
            until: u64::MAX
        }
    );
    assert!(t.chart.contains(to));
    assert_eq!(t.held(), 10);
}

/// Drives trader `i` (switched to commands) with the planner's own
/// choices, as a player bot would, at the points in the hour where the
/// planner acts: selling on arrival after the moves, choosing a plan with the
/// other planners, and acting on it after theirs (it is the last NPC).
struct Driver {
    i: usize,
    sell_at: u16,
    plan_at: u64,
    docked: bool,
}

impl Driver {
    /// After the moves: sells on arrival and chooses a plan if one is due.
    fn before_plans(&mut self, e: &mut Economy, hour: u64) -> Option<(u16, Plan)> {
        let Place::Docked { system, world, .. } = e.traders[self.i].place else {
            self.docked = false;
            return None;
        };
        if !self.docked {
            self.docked = true;
            self.sell_on_arrival(e, world, hour);
            self.plan_at = hour + u64::from(e.trading.dock_hours);
        }
        (hour >= self.plan_at).then(|| (system, e.choose(self.i, system)))
    }

    fn sell_on_arrival(&self, e: &mut Economy, world: u16, hour: u64) {
        for mut c in e.traders[self.i].hold.clone() {
            c.sell_at = self.sell_at;
            if e.sells_at(world, c) {
                let order = Order::Sell {
                    world,
                    good: c.good,
                    qty: c.qty,
                };
                assert_eq!(e.order(self.i, order, hour), Ok(()));
            }
        }
    }

    /// After the other planners have acted: carries out the plan by order.
    fn after_plans(&mut self, e: &mut Economy, hour: u64, made: Option<(u16, Plan)>) {
        let Some((here, plan)) = made else {
            return;
        };
        let dest = self.buy_or_aim(e, hour, plan);
        let wait = hour + u64::from(e.trading.dock_hours.max(1));
        let Place::Docked { world: at, .. } = e.traders[self.i].place else {
            return;
        };
        match dest {
            // Nowhere new to go: wait out a dock period.
            Some((to, land)) if to == here && (land == at || land == NO_WORLD) => {
                self.plan_at = wait;
            }
            Some((to, land)) => {
                let order = Order::TravelTo {
                    system: to,
                    world: Some(land).filter(|w| *w != NO_WORLD),
                };
                assert_eq!(e.order(self.i, order, hour), Ok(()));
                // A flight may land before the next look.
                self.docked = false;
            }
            None => self.plan_at = wait,
        }
    }

    /// Buys what the plan buys (by order); returns where it heads next.
    fn buy_or_aim(&mut self, e: &mut Economy, hour: u64, plan: Plan) -> Option<(u16, u16)> {
        match plan {
            Plan::Buy {
                world,
                good,
                qty,
                sell_at,
                system: to,
            } => {
                let qty = e.buyable(self.i, world, good, qty);
                if qty > 0 {
                    assert_eq!(
                        e.order(self.i, Order::Buy { world, good, qty }, hour),
                        Ok(())
                    );
                }
                self.sell_at = sell_at;
                Some((to, sell_at))
            }
            Plan::Carry {
                sell_at,
                system: to,
            } => {
                self.sell_at = sell_at;
                Some((to, sell_at))
            }
            Plan::Fetch { world, system: to } => Some((to, world)),
            Plan::Explore { system: to } => Some((to, NO_WORLD)),
            Plan::Wait => None,
            Plan::Take { contract } => {
                let _ = e.take(self.i, contract, hour);
                None
            }
        }
    }
}

/// The parts of a trader both pilots must agree on (not the pilot itself,
/// the dock timer, or lots' planned buyers, which only the planner uses).
fn same_rules_state(t: &Trader) -> impl PartialEq + std::fmt::Debug {
    let place = match &t.place {
        Place::Docked { system, world, .. } => (*system, 0, 0, Vec::new(), *world),
        Place::Travelling {
            from,
            to,
            arrive,
            rest,
            land,
            ..
        } => (*from, *to, *arrive, rest.clone(), *land),
        Place::Lost { system, until } => (*system, 0, *until, Vec::new(), 0),
    };
    let hold: Vec<(u8, u32, u32)> = t.hold.iter().map(|c| (c.good, c.qty, c.paid)).collect();
    (place, hold, t.credits, t.memory.clone(), t.rng.clone())
}

/// Runs `npc` as usual and `cmd` with trader `i` driven by `d`, for
/// `hours`, checking after every hour that they agree.
fn run_side_by_side(npc: &mut Economy, cmd: &mut Economy, d: &mut Driver, hours: u64) {
    let i = d.i;
    for hour in 0..hours {
        npc.step_hour(hour);
        cmd.step_moves(hour);
        let made = d.before_plans(cmd, hour);
        cmd.step_plans(hour);
        d.after_plans(cmd, hour, made);
        if (hour + 1) % 24 == 0 {
            npc.step_day();
            cmd.step_day();
        }
        assert_eq!(npc.worlds, cmd.worlds, "worlds differ at hour {hour}");
        assert_eq!(
            same_rules_state(&npc.traders[i]),
            same_rules_state(&cmd.traders[i]),
            "trader differs at hour {hour}"
        );
    }
}

#[test]
fn commanded_trader_driven_by_the_planner_matches_an_npc_exactly() {
    let (_, mut npc) = setup();
    let mut cmd = npc.clone();
    // The last NPC, so in both runs it acts after every other trader.
    let i = npc.traders.len() - 2;
    cmd.traders[i].pilot = Pilot::Commands;
    let Place::Docked { until, .. } = &mut cmd.traders[i].place else {
        panic!("trader {i} starts under way");
    };
    let plan_at = *until;
    *until = u64::MAX;
    let mut d = Driver {
        i,
        sell_at: NO_WORLD,
        plan_at,
        docked: true,
    };
    run_side_by_side(&mut npc, &mut cmd, &mut d, 24 * 120);
    let start = u64::from(npc.trading.start_credits);
    assert_ne!(
        cmd.traders[i].credits, start,
        "the driven trader never traded"
    );
    assert!(
        cmd.traders[i].memory.len() > 1,
        "the driven trader never travelled"
    );
}

#[test]
fn trade_at_another_planet_of_the_system_is_refused() {
    let (_, mut e) = setup();
    let other = other_planet(&e);
    assert_eq!(buy(&mut e, (other, 0, 1)), Err(OrderError::AtAnotherPlanet));
    assert_eq!(
        sell(&mut e, (other, 0, 1)),
        Err(OrderError::AtAnotherPlanet)
    );
}

fn travel_to_planet(e: &mut Economy, system: u16, world: u16, hour: u64) -> Result<(), OrderError> {
    let p = player(e);
    let order = Order::TravelTo {
        system,
        world: Some(world),
    };
    e.order(p, order, hour)
}

#[test]
fn flying_to_another_planet_takes_the_flight_hours() {
    let (_, mut e) = setup();
    let (sys, other) = (here(&e), other_planet(&e));
    let flight = u64::from(e.trading.flight_hours);
    assert_eq!(travel_to_planet(&mut e, sys, other, 10), Ok(()));
    for h in 10..10 + flight {
        e.step_moves(h);
        assert!(matches!(
            e.traders[player(&e)].place,
            Place::Travelling { .. }
        ));
    }
    e.step_moves(10 + flight);
    assert_eq!(planet(&e), other);
    assert_eq!(here(&e), sys);
}

#[test]
fn flying_between_planets_is_no_lane_departure_or_news_arrival() {
    let (_, mut e) = setup();
    let (sys, other) = (here(&e), other_planet(&e));
    let p = player(&e);
    assert_eq!(travel_to_planet(&mut e, sys, other, 0), Ok(()));
    assert!(e.departures.iter().all(|d| d.0 != p));
    e.step_moves(1);
    assert!(e.arrivals.iter().all(|a| a.0 != p));
}

#[test]
fn travel_to_the_planet_you_are_at_is_refused() {
    let (_, mut e) = setup();
    let (sys, at) = (here(&e), planet(&e));
    assert_eq!(
        travel_to_planet(&mut e, sys, at, 0),
        Err(OrderError::AlreadyThere)
    );
}

#[test]
fn travel_to_a_planet_of_another_system_by_mistake_is_refused() {
    let (_, mut e) = setup();
    let sys = here(&e);
    let (to, _) = charted_neighbour(&e);
    let elsewhere = e.system_worlds[usize::from(to)][0];
    assert_eq!(
        travel_to_planet(&mut e, sys, elsewhere, 0),
        Err(OrderError::WorldNotHere)
    );
}

#[test]
fn travel_to_a_chosen_planet_arrives_there() {
    let (_, mut e) = setup();
    let (to, hours) = charted_neighbour(&e);
    let port = e.port(to);
    let choice = e.system_worlds[usize::from(to)]
        .iter()
        .copied()
        .find(|&w| w != port)
        .unwrap_or_else(|| panic!("one planet there"));
    assert_eq!(travel_to_planet(&mut e, to, choice, 0), Ok(()));
    for h in 0..=u64::from(hours) {
        e.step_moves(h);
    }
    assert_eq!(planet(&e), choice);
}

#[test]
fn stopping_short_arrives_at_the_port() {
    let (_, mut e) = setup();
    let p = player(&e);
    let start = here(&e);
    // Two hops away, with a planet chosen there.
    let (near, hours) = charted_neighbour(&e);
    let far = e.lanes[usize::from(near)]
        .iter()
        .map(|l| l.0)
        .find(|&s| s != start)
        .unwrap_or_else(|| panic!("dead end"));
    e.traders[p].place = Place::Travelling {
        from: start,
        to: near,
        depart: 0,
        arrive: u64::from(hours),
        rest: vec![far],
        land: e.system_worlds[usize::from(far)][0],
    };
    assert_eq!(e.order(p, Order::Stop, 0), Ok(()));
    e.step_moves(u64::from(hours));
    assert_eq!((here(&e), planet(&e)), (near, e.port(near)));
}

#[test]
fn stopping_during_a_flight_still_arrives_at_the_planet() {
    let (_, mut e) = setup();
    let (sys, other) = (here(&e), other_planet(&e));
    let p = player(&e);
    assert_eq!(travel_to_planet(&mut e, sys, other, 0), Ok(()));
    assert_eq!(e.order(p, Order::Stop, 0), Ok(()));
    e.step_moves(1);
    assert_eq!(planet(&e), other);
}

#[test]
fn port_is_the_hub_world_else_the_most_populous() {
    let (_, mut e) = setup();
    let sys = here(&e);
    let hub = e.port(sys);
    assert_eq!(Some(e.worlds[usize::from(hub)].kind), e.hub_kind);
    let biggest = other_planet(&e);
    e.worlds[usize::from(biggest)].people = u64::MAX / 2;
    e.hub_kind = None;
    assert_eq!(e.port(sys), biggest);
}

/// A scouting contract posted at the player's planet, paid by its purse.
fn scout_here(e: &mut Economy) -> u32 {
    let (at, system) = (planet(e), here(e));
    let far = e.neighbours[usize::from(system)][0];
    let offer = crate::contracts::Offer {
        id: 0,
        task: crate::contracts::Task::Scout {
            system: far,
            world: e.port(far),
        },
        at,
        at_system: system,
        reward: 400,
        bond: 0,
        posted: 0,
        deadline: 30,
    };
    e.contracts
        .post(offer, crate::contracts::Payer::World(at), false)
}

#[test]
fn take_order_gives_the_player_the_contract() {
    let (_, mut e) = setup();
    let id = scout_here(&mut e);
    let p = player(&e);
    assert_eq!(e.order(p, Order::Take { contract: id }, 0), Ok(()));
    assert_eq!(e.traders[p].job, Some(id));
}

#[test]
fn take_order_for_missing_contract_says_it_is_gone() {
    let (_, mut e) = setup();
    let p = player(&e);
    let got = e.order(p, Order::Take { contract: 77 }, 0);
    assert_eq!(got, Err(OrderError::Contract(TakeError::Gone)));
}

#[test]
fn abandon_order_breaks_the_contract() {
    let (_, mut e) = setup();
    let id = scout_here(&mut e);
    let p = player(&e);
    assert_eq!(e.order(p, Order::Take { contract: id }, 0), Ok(()));
    assert_eq!(e.order(p, Order::Abandon, 0), Ok(()));
    assert!(e.traders[p].job.is_none() && e.contracts.get(id).is_none());
    let crew = e.traders[p].crew;
    assert!(e.reputation.worlds[usize::from(planet(&e))].get(crew) < 0);
}

#[test]
fn abandon_order_without_contract_is_refused() {
    let (_, mut e) = setup();
    let p = player(&e);
    assert_eq!(e.order(p, Order::Abandon, 0), Err(OrderError::NoContract));
}
