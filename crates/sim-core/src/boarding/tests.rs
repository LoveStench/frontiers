//! Boarding scenario tests on the raider Skiff (build-order Stage 4).
//! Enemies, in scenario order: 0 captain, 1 elite, 2 engineer, 3-5 crew.

use super::shoot::{Shooter, hurt};
use super::*;
use crate::bubble::Bubble;
use crate::ship::{DoorState, ShipCommand};
use crate::time::TICKS_PER_SECOND;

struct Rig {
    bubble: Bubble,
    events: Vec<EventKind>,
}

impl Rig {
    fn new() -> Self {
        let content = sim_data::Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let bubble = Bubble::from_scenario(&content, "skiff_boarding", 11, 0)
            .unwrap_or_else(|e| panic!("{e}"));
        Self {
            bubble,
            events: Vec::new(),
        }
    }

    fn b(&mut self) -> &mut Boarding {
        self.bubble
            .boarding
            .as_mut()
            .unwrap_or_else(|| panic!("no boarding"))
    }

    fn ship(&mut self) -> &mut Ship {
        &mut self.bubble.ships[0]
    }

    fn input(&mut self, input: OfficerInput) {
        self.bubble.set_boarding_input(input);
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds * f64::from(u32::try_from(TICKS_PER_SECOND).unwrap_or(20))) as u64 {
            self.bubble.tick(&mut self.events);
        }
    }

    fn act(&mut self, c: ShipCommand) {
        let mut ev = Vec::new();
        self.ship()
            .apply(&c, &mut ev)
            .unwrap_or_else(|e| panic!("{e}"));
    }

    fn door(&mut self, id: &str) -> usize {
        self.ship()
            .layout()
            .doors
            .iter()
            .position(|d| d.id == id)
            .unwrap_or_else(|| panic!("no door {id}"))
    }

    fn conduit(&mut self, id: &str) -> usize {
        self.ship()
            .layout()
            .conduits
            .iter()
            .position(|c| c.id == id)
            .unwrap_or_else(|| panic!("no conduit {id}"))
    }

    fn saw(&self, e: &EventKind) -> bool {
        self.events.contains(e)
    }

    /// Puts the officer at `pos` aiming at enemy `e` and keeps the others far away.
    fn face_enemy(&mut self, e: usize, pos: (f64, f64)) {
        let target = self.b().enemies[e].pos;
        self.b().officer.pos = pos;
        let aim = libm::atan2(target.1 - pos.1, target.0 - pos.0);
        self.b().officer.aim = aim;
        self.input(OfficerInput {
            aim,
            ..OfficerInput::default()
        });
    }
}

#[test]
fn boarding_spawns_officer_in_airlock_and_six_enemies() {
    let mut r = Rig::new();
    let officer = r.b().officer.pos;
    assert_eq!(r.b().enemies.len(), 6);
    let room = r
        .ship()
        .layout()
        .room_at(grid::tile_of(officer).0, grid::tile_of(officer).1);
    let airlock = r.ship().layout().room_index("airlock").ok();
    assert_eq!(room, airlock);
}

#[test]
fn boarding_officer_walks_through_a_powered_closed_door() {
    let mut r = Rig::new();
    r.input(OfficerInput {
        move_x: -1.0,
        ..OfficerInput::default()
    });
    r.run(2.0);
    assert!(r.b().officer.pos.0 < 19.0, "{:?}", r.b().officer.pos);
}

#[test]
fn boarding_walls_stop_the_officer() {
    let mut r = Rig::new();
    r.input(OfficerInput {
        move_y: -1.0,
        ..OfficerInput::default()
    });
    r.run(2.0);
    assert!(r.b().officer.pos.1 >= 8.0 + 0.29, "{:?}", r.b().officer.pos);
}

#[test]
fn boarding_line_of_sight_is_blocked_by_walls() {
    let mut r = Rig::new();
    let ship = r.ship().clone();
    assert!(grid::line_of_sight(&ship, (12.5, 9.5), (17.5, 9.5)));
    assert!(!grid::line_of_sight(&ship, (12.5, 9.5), (10.5, 3.5)));
}

#[test]
fn boarding_unpowered_closed_door_locks() {
    let mut r = Rig::new();
    let c = r.conduit("conduit_eng_cargo");
    r.act(ShipCommand::CutConduit { conduit: c });
    r.run(0.1);
    r.input(OfficerInput {
        move_x: -1.0,
        ..OfficerInput::default()
    });
    r.run(2.0);
    assert!(r.b().officer.pos.0 > 20.0, "{:?}", r.b().officer.pos);
}

#[test]
fn boarding_rifle_kills_the_elite() {
    let mut r = Rig::new();
    let elite = r.b().enemies[1].pos;
    r.face_enemy(1, (elite.0 + 3.0, elite.1));
    let aim = r.b().officer.aim;
    r.input(OfficerInput {
        aim,
        fire: true,
        ..OfficerInput::default()
    });
    r.run(3.0);
    assert_eq!(r.b().enemies[1].state, EnemyState::Dead);
    assert!(r.saw(&EventKind::UnitKilled { unit: 2 }));
}

#[test]
fn boarding_enemies_shoot_back() {
    let mut r = Rig::new();
    let elite = r.b().enemies[1].pos;
    r.face_enemy(1, (elite.0 + 3.0, elite.1));
    r.run(4.0);
    let o = r.b().officer.clone();
    assert!(o.shield < 50.0 || o.health < 100.0);
}

#[test]
fn boarding_shield_absorbs_then_recharges() {
    let mut r = Rig::new();
    let mut ev = Vec::new();
    hurt(r.b(), Shooter::Officer, 30.0, &mut ev);
    assert_eq!((r.b().officer.shield, r.b().officer.health), (20.0, 100.0));
    r.run(5.0);
    assert!((r.b().officer.shield - 50.0).abs() < 1e-9);
}

#[test]
fn boarding_breaking_the_shield_is_reported() {
    let mut r = Rig::new();
    let mut ev = Vec::new();
    hurt(r.b(), Shooter::Officer, 60.0, &mut ev);
    assert!(ev.contains(&EventKind::ShieldBroken));
    assert_eq!(r.b().officer.health, 90.0);
}

#[test]
fn boarding_empty_magazine_reloads_from_a_spare() {
    let mut r = Rig::new();
    r.b().officer.guns[0].magazine = 0;
    r.input(OfficerInput {
        fire: true,
        ..OfficerInput::default()
    });
    r.run(0.1);
    r.input(OfficerInput::default());
    r.run(2.0);
    let gun = r.b().officer.guns[0].clone();
    assert_eq!((gun.magazine, gun.spares), (30, Some(2)));
    assert!(r.saw(&EventKind::ReloadStarted { weapon: 0 }));
}

#[test]
fn boarding_switching_weapon_changes_gun() {
    let mut r = Rig::new();
    r.input(OfficerInput {
        weapon: Some(1),
        ..OfficerInput::default()
    });
    r.run(0.1);
    assert_eq!(r.b().officer.weapon, 1);
}

#[test]
fn boarding_medkit_heals_once() {
    let mut r = Rig::new();
    r.b().officer.health = 30.0;
    r.input(OfficerInput {
        medkit: true,
        ..OfficerInput::default()
    });
    r.run(0.1);
    assert_eq!(r.b().officer.health, 80.0);
    assert_eq!(r.b().officer.medkits, 0);
}

#[test]
fn boarding_killing_the_captain_forces_surrender() {
    let mut r = Rig::new();
    let mut ev = Vec::new();
    hurt(r.b(), Shooter::Enemy(0), 1000.0, &mut ev);
    r.run(0.1);
    assert_eq!(r.b().outcome, Some(BoardingOutcome::Surrendered));
    assert!(r.saw(&EventKind::Surrendered));
    assert_eq!(r.b().enemies[1].state, EnemyState::Surrendered);
}

#[test]
fn boarding_officer_death_loses_the_raid() {
    let mut r = Rig::new();
    let mut ev = Vec::new();
    hurt(r.b(), Shooter::Officer, 1000.0, &mut ev);
    r.run(0.1);
    assert_eq!(r.b().outcome, Some(BoardingOutcome::OfficerDown));
}

#[test]
fn boarding_venting_a_room_kills_the_enemy_in_it() {
    let mut r = Rig::new();
    r.b().officer.pos = (2.5, 9.5);
    r.b().enemies[3].pos = (21.5, 9.5);
    r.b().enemies[3].post = (21.5, 9.5);
    let inner = r.door("door_cargo_airlock");
    let outer = r.door("door_airlock_outer");
    r.act(ShipCommand::SetDoor {
        door: inner,
        state: DoorState::Sealed,
    });
    r.act(ShipCommand::SetDoor {
        door: outer,
        state: DoorState::Open,
    });
    r.run(60.0);
    assert_eq!(r.b().enemies[3].state, EnemyState::Dead);
}

#[test]
fn boarding_use_opens_the_nearest_door() {
    let mut r = Rig::new();
    let d = r.door("door_cargo_airlock");
    r.b().officer.pos = (20.4, 9.5);
    r.input(OfficerInput {
        use_: true,
        ..OfficerInput::default()
    });
    r.run(0.1);
    assert_eq!(r.ship().doors()[d], DoorState::Open);
    assert!(r.saw(&EventKind::Used));
}

#[test]
fn boarding_engineer_repairs_a_cut_conduit() {
    let mut r = Rig::new();
    let c = r.conduit("conduit_eng_cargo");
    r.act(ShipCommand::CutConduit { conduit: c });
    r.run(30.0);
    assert!(r.ship().conduits()[c].intact);
}

#[test]
fn boarding_grenade_sets_the_room_on_fire() {
    let mut r = Rig::new();
    r.b().officer.pos = (17.5, 9.5);
    r.input(OfficerInput {
        aim: std::f64::consts::PI,
        grenade: true,
        ..OfficerInput::default()
    });
    r.run(2.0);
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, EventKind::GrenadeExploded { .. }))
    );
    assert!(r.ship().zones().iter().any(|z| z.fire > 0.0));
    assert_eq!(r.b().officer.grenades, 1);
}

#[test]
fn boarding_same_inputs_same_state() {
    let run = || {
        let mut r = Rig::new();
        r.input(OfficerInput {
            move_x: -1.0,
            aim: 3.0,
            fire: true,
            ..OfficerInput::default()
        });
        r.run(5.0);
        let mut h = StateHasher::new();
        r.bubble.hash_into(&mut h);
        h.finish()
    };
    assert_eq!(run(), run());
}

#[test]
fn boarding_stops_galaxy_time() {
    let content = sim_data::Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim =
        crate::Sim::new(crate::GenConfig::with_seed(1), &content).unwrap_or_else(|e| panic!("{e}"));
    sim.open(
        Bubble::from_scenario(&content, "skiff_boarding", 1, 0).unwrap_or_else(|e| panic!("{e}")),
    );
    sim.step_ticks(100);
    assert_eq!(sim.clock(), crate::time::Tick::ZERO);
    assert_eq!(sim.bubble().map(Bubble::ship_ticks), Some(100));
}

#[test]
fn boarding_input_presses_wait_for_the_next_step() {
    let mut r = Rig::new();
    r.input(OfficerInput {
        medkit: true,
        ..OfficerInput::default()
    });
    r.input(OfficerInput {
        move_x: 1.0,
        ..OfficerInput::default()
    });
    r.b().officer.health = 10.0;
    r.run(0.1);
    assert_eq!(r.b().officer.medkits, 0);
}
