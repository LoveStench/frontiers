//! Unit tests for taking and working contracts.

use sim_beliefs::observe::LocalMarket;
use sim_beliefs::routes::Routes;
use sim_data::economy::{MarketTuning, TraderTuning};

use super::*;

const BASES: [u32; 2] = [10, 20];

fn market() -> MarketTuning {
    MarketTuning {
        cover_days: 10,
        storage_days: 20,
        price_floor_pct: 50,
        price_ceiling_pct: 300,
        need_ceiling_pct: 500,
        trend_pct: 0,
        shortage_days: 5,
    }
}

fn tuning() -> TraderTuning {
    TraderTuning {
        per_ten_systems: 1,
        capacity: 100,
        bulk_pct: 0,
        bulk_capacity: 200,
        start_credits: 0,
        dock_hours: 2,
        flight_hours: 1,
        memory: 16,
        stale_pct_per_day: 0,
        min_margin_pct: 10,
        explore_pct: 0,
    }
}

/// Systems 0 - 1 - 2 in a line, 10 hours a lane.
fn line() -> Routes {
    let hours = vec![0, 10, 20, 10, 0, 10, 20, 10, 0];
    let next = vec![0, 1, 1, 0, 1, 2, 1, 1, 2];
    Routes::from_tables(3, hours, next)
}

fn rules() -> Rules {
    Rules {
        principled_max: 200,
        caught_pct: 50,
        caught_unpatrolled_pct: 5,
    }
}

/// World `world` in `system` holding `stock` of good 0 against `target`,
/// with `force` faction strength in its system.
fn seen(world: u16, system: u16, (stock, target): (u32, u32), force: u16) -> Sighting {
    Sighting {
        world,
        system,
        day: 10,
        stock: vec![stock, 0],
        target: vec![target, 0],
        needed: 0,
        people: 0,
        short: 0,
        met_pct: 100,
        influence: Vec::new(),
        forces: vec![force],
        board: [0; 4],
    }
}

/// A planet here's columns.
struct Stall {
    prices: [u32; 2],
    target: [u64; 2],
    stock: [u64; 2],
}

impl Stall {
    fn view(&self, world: u16) -> LocalMarket<'_> {
        LocalMarket {
            world,
            prices: &self.prices,
            target: &self.target,
            stock: &self.stock,
            use_per_day: &[0, 0],
            needed: 0,
            people: 0,
            short: 0,
            met_pct: 100,
            influence: &[],
            forces: &[],
            board: [0; 4],
        }
    }
}

/// Selling good 0 at 10 (200 spare).
fn seller() -> Stall {
    Stall {
        prices: [10, 20],
        target: [0, 0],
        stock: [200, 0],
    }
}

/// Wanting good 0 (none spare), paying 15.
fn buyer() -> Stall {
    Stall {
        prices: [15, 20],
        target: [100, 0],
        stock: [0, 0],
    }
}

fn outlook<'a>(
    local: &'a [LocalMarket<'a>],
    routes: &'a Routes,
    (t, m): (&'a TraderTuning, &'a MarketTuning),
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

fn crew<'a>(hold: &'a [Cargo], memory: &'a [Sighting]) -> Crew<'a> {
    Crew {
        credits: 10_000,
        hold,
        room: 100,
        carries: u32::MAX,
        principled: 0,
        memory,
        avoid: &[],
    }
}

fn offer(id: u32, task: Task, at: u16) -> Offer {
    Offer {
        id,
        task,
        at,
        at_system: 0,
        reward: 1_000,
        bond: 0,
        posted: 10,
        deadline: 40,
    }
}

/// Deliver 50 of good 0 to world 1 in system 0.
fn deliver_here() -> Task {
    Task::Deliver {
        good: 0,
        qty: 50,
        to: 1,
        to_system: 0,
    }
}

#[test]
fn pick_contract_paying_more_than_trade_is_taken() {
    let (s, b) = (seller(), buyer());
    let local = [s.view(0), b.view(1)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let plan = pick(
        &crew(&[], &[]),
        &[offer(7, deliver_here(), 0)],
        &o,
        &rules(),
        0,
    );
    assert_eq!(plan, Some(Plan::Take { contract: 7 }));
}

#[test]
fn pick_contract_paying_less_than_trade_is_left() {
    let (s, b) = (seller(), buyer());
    let local = [s.view(0), b.view(1)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let offers = [offer(7, deliver_here(), 0)];
    assert_eq!(pick(&crew(&[], &[]), &offers, &o, &rules(), u64::MAX), None);
}

#[test]
fn pick_bond_above_credits_is_left() {
    let (s, b) = (seller(), buyer());
    let local = [s.view(0), b.view(1)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let mut bonded = offer(7, deliver_here(), 0);
    bonded.bond = 20_000;
    assert_eq!(pick(&crew(&[], &[]), &[bonded], &o, &rules(), 0), None);
}

#[test]
fn pick_deadline_too_near_is_left() {
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let mut far = offer(
        7,
        Task::Scout {
            system: 2,
            world: 9,
        },
        0,
    );
    far.deadline = 10;
    assert_eq!(pick(&crew(&[], &[]), &[far], &o, &rules(), 0), None);
}

#[test]
fn pick_posted_at_other_planet_flies_there_first() {
    let (s, b) = (seller(), buyer());
    let local = [s.view(0), b.view(1)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let plan = pick(
        &crew(&[], &[]),
        &[offer(7, deliver_here(), 1)],
        &o,
        &rules(),
        0,
    );
    assert_eq!(
        plan,
        Some(Plan::Fetch {
            world: 1,
            system: 0
        })
    );
}

#[test]
fn pick_better_paying_of_two_is_taken() {
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let near = offer(
        1,
        Task::Scout {
            system: 1,
            world: 5,
        },
        0,
    );
    let far = offer(
        2,
        Task::Scout {
            system: 2,
            world: 9,
        },
        0,
    );
    let plan = pick(&crew(&[], &[]), &[far, near], &o, &rules(), 0);
    assert_eq!(plan, Some(Plan::Take { contract: 1 }));
}

#[test]
fn pick_principled_crew_will_not_smuggle() {
    let s = seller();
    let local = [s.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let job = Task::Smuggle {
        good: 0,
        qty: 50,
        to: 5,
        to_system: 1,
    };
    let mut paid = offer(7, job, 0);
    paid.reward = 5_000;
    let mut c = crew(&[], &[]);
    c.principled = 500;
    assert_eq!(pick(&c, &[paid], &o, &rules(), 0), None);
    c.principled = 0;
    assert!(pick(&c, &[paid], &o, &rules(), 0).is_some());
}

#[test]
fn appraise_smuggling_into_patrolled_world_scores_lower() {
    let s = seller();
    let local = [s.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let job = offer(
        7,
        Task::Smuggle {
            good: 0,
            qty: 50,
            to: 5,
            to_system: 1,
        },
        0,
    );
    let quiet = [seen(5, 1, (0, 0), 0)];
    let patrolled = [seen(5, 1, (0, 0), 30)];
    let calm = appraise(&crew(&[], &quiet), &job, &o, &rules());
    let risky = appraise(&crew(&[], &patrolled), &job, &o, &rules());
    assert!(calm > risky, "{calm:?} {risky:?}");
}

#[test]
fn appraise_bulk_freighter_cannot_carry_rare_good() {
    let (s, b) = (seller(), buyer());
    let local = [s.view(0), b.view(1)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let mut c = crew(&[], &[]);
    c.carries = 0b10;
    assert_eq!(
        appraise(&c, &offer(7, deliver_here(), 0), &o, &rules()),
        None
    );
}

#[test]
fn appraise_cargo_too_big_for_hold_is_none() {
    let (s, b) = (seller(), buyer());
    let local = [s.view(0), b.view(1)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let mut c = crew(&[], &[]);
    c.room = 10;
    assert_eq!(
        appraise(&c, &offer(7, deliver_here(), 0), &o, &rules()),
        None
    );
}

#[test]
fn next_step_homeward_heads_for_posting_planet() {
    let (routes, t, m) = (line(), tuning(), market());
    let mut o = outlook(&[], &routes, (&t, &m));
    o.here = 2;
    o.at = 9;
    let mut posted = offer(
        7,
        Task::Scout {
            system: 2,
            world: 9,
        },
        3,
    );
    posted.at_system = 0;
    let job = Job {
        offer: posted,
        homeward: true,
    };
    let plan = next_step(&crew(&[], &[]), &job, &o);
    assert_eq!(
        plan,
        Plan::Fetch {
            world: 3,
            system: 0
        }
    );
}

#[test]
fn next_step_scout_heads_for_target_system() {
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let job = Job {
        offer: offer(
            7,
            Task::Scout {
                system: 2,
                world: 9,
            },
            0,
        ),
        homeward: false,
    };
    let plan = next_step(&crew(&[], &[]), &job, &o);
    assert_eq!(
        plan,
        Plan::Fetch {
            world: 9,
            system: 2
        }
    );
}

#[test]
fn next_step_delivery_with_cargo_aboard_carries_it() {
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let hold = [Cargo {
        good: 0,
        qty: 60,
        paid: 10,
        sell_at: 0,
    }];
    let job = Job {
        offer: offer(7, deliver_here(), 0),
        homeward: false,
    };
    let plan = next_step(&crew(&hold, &[]), &job, &o);
    assert_eq!(
        plan,
        Plan::Carry {
            sell_at: 1,
            system: 0
        }
    );
}

#[test]
fn next_step_delivery_buys_here_when_planet_sells() {
    let s = seller();
    let local = [s.view(0)];
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&local, &routes, (&t, &m));
    let job = Job {
        offer: offer(7, deliver_here(), 0),
        homeward: false,
    };
    let plan = next_step(&crew(&[], &[]), &job, &o);
    let buy = Plan::Buy {
        world: 0,
        good: 0,
        qty: 50,
        sell_at: 1,
        system: 0,
    };
    assert_eq!(plan, buy);
}

#[test]
fn next_step_delivery_fetches_from_remembered_market() {
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let memory = [seen(5, 1, (300, 100), 0)];
    let job = Job {
        offer: offer(7, deliver_here(), 0),
        homeward: false,
    };
    let plan = next_step(&crew(&[], &memory), &job, &o);
    assert_eq!(
        plan,
        Plan::Fetch {
            world: 5,
            system: 1
        }
    );
}

#[test]
fn next_step_delivery_with_no_source_waits() {
    let (routes, t, m) = (line(), tuning(), market());
    let o = outlook(&[], &routes, (&t, &m));
    let job = Job {
        offer: offer(7, deliver_here(), 0),
        homeward: false,
    };
    assert_eq!(next_step(&crew(&[], &[]), &job, &o), Plan::Wait);
}
