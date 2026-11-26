//! Scenario tests on the Skiff (build-order Stage 2 exit criteria).

use super::*;

/// Test harness: a Skiff from the debug scenario plus its event log.
struct Rig {
    ship: Ship,
    events: Vec<EventKind>,
}

impl Rig {
    fn new() -> Self {
        let content = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let ship =
            Ship::from_scenario(&content, "skiff_debug", 7, 0).unwrap_or_else(|e| panic!("{e}"));
        Self {
            ship,
            events: Vec::new(),
        }
    }

    fn zone(&self, room: &str) -> usize {
        let r = self
            .ship
            .layout
            .room_index(room)
            .unwrap_or_else(|e| panic!("{e}"));
        self.ship.layout.rooms[r].zones[0]
    }

    fn door(&self, id: &str) -> usize {
        self.ship
            .layout
            .doors
            .iter()
            .position(|d| d.id == id)
            .unwrap_or_else(|| panic!("no door {id}"))
    }

    fn conduit(&self, id: &str) -> usize {
        self.ship
            .layout
            .conduits
            .iter()
            .position(|c| c.id == id)
            .unwrap_or_else(|| panic!("no conduit {id}"))
    }

    fn system(&self, id: &str) -> usize {
        self.ship
            .layout
            .systems
            .iter()
            .position(|s| s.id == id)
            .unwrap_or_else(|| panic!("no system {id}"))
    }

    fn crew(&self, name: &str) -> usize {
        self.ship
            .crew
            .iter()
            .position(|c| c.name == name)
            .unwrap_or_else(|| panic!("no crew {name}"))
    }

    fn try_do(&mut self, command: ShipCommand) -> Result<(), ShipCommandError> {
        self.ship.apply(&command, &mut self.events)
    }

    fn act(&mut self, command: ShipCommand) {
        self.try_do(command).unwrap_or_else(|e| panic!("{e}"));
    }

    fn seal(&mut self, door: &str) {
        let door = self.door(door);
        self.act(ShipCommand::SetDoor {
            door,
            state: DoorState::Sealed,
        });
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn run_seconds(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT) as u64 {
            self.ship.step(DT, &mut self.events);
        }
    }

    /// Runs until `done` holds or `seconds` pass; returns whether it held.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn run_until(&mut self, seconds: f64, done: impl Fn(&Self) -> bool) -> bool {
        for _ in 0..(seconds / DT) as u64 {
            if done(self) {
                return true;
            }
            self.ship.step(DT, &mut self.events);
        }
        done(self)
    }

    fn kpa(&self, room: &str) -> f64 {
        let z = self.zone(room);
        self.ship.zones[z].pressure_kpa(self.ship.layout.zones[z].volume_m3)
    }

    fn o2_kpa(&self, room: &str) -> f64 {
        let z = self.zone(room);
        let zone = &self.ship.zones[z];
        zone.kpa(zone.gas.o2, self.ship.layout.zones[z].volume_m3)
    }

    fn fire(&self, room: &str) -> f64 {
        self.ship.zones[self.zone(room)].fire
    }

    fn powered(&self, system: &str) -> bool {
        self.ship.systems[self.system(system)].powered
    }

    fn saw(&self, event: &EventKind) -> bool {
        self.events.contains(event)
    }
}

#[test]
fn ship_quiet_minute_keeps_air_breathable() {
    let mut rig = Rig::new();
    rig.run_seconds(60.0);
    for room in [
        "bridge",
        "quarters",
        "life_support",
        "engineering",
        "cargo",
        "airlock",
    ] {
        let (kpa, o2) = (rig.kpa(room), rig.o2_kpa(room));
        assert!((95.0..108.0).contains(&kpa), "{room} at {kpa} kPa");
        assert!(o2 > 19.0, "{room} O2 {o2} kPa");
    }
    assert!(rig.ship.crew.iter().all(|c| c.alive && c.health > 99.0));
}

#[test]
fn ship_breach_vents_room_and_sealed_door_holds() {
    let mut rig = Rig::new();
    rig.seal("door_eng_cargo");
    let cargo = rig.zone("cargo");
    rig.act(ShipCommand::Breach {
        zone: cargo,
        area_m2: 0.1,
    });
    rig.run_seconds(120.0);
    assert!(rig.kpa("cargo") < 5.0, "cargo at {}", rig.kpa("cargo"));
    assert!(
        rig.kpa("engineering") > 90.0,
        "engineering at {}",
        rig.kpa("engineering")
    );
}

#[test]
fn ship_vent_dampers_stop_ducts_draining_the_ship() {
    let mut rig = Rig::new();
    rig.seal("door_eng_cargo");
    let cargo = rig.zone("cargo");
    rig.act(ShipCommand::Breach {
        zone: cargo,
        area_m2: 0.1,
    });
    rig.run_seconds(120.0);
    assert!(!rig.ship.zones[cargo].damper_open);
    assert!(
        rig.kpa("life_support") > 90.0,
        "life support at {}",
        rig.kpa("life_support")
    );
}

#[test]
fn ship_breach_with_open_door_drains_neighbour() {
    let mut rig = Rig::new();
    let cargo = rig.zone("cargo");
    rig.act(ShipCommand::Breach {
        zone: cargo,
        area_m2: 0.1,
    });
    rig.run_seconds(60.0);
    assert!(
        rig.kpa("engineering") < 80.0,
        "engineering at {}",
        rig.kpa("engineering")
    );
}

#[test]
fn ship_fire_burns_oxygen_and_heats_room() {
    // Compared with an identical ship with no fire (heat raises partial
    // pressures, so moles are compared, not kPa).
    let (mut rig, mut calm) = (Rig::new(), Rig::new());
    let z = rig.zone("cargo");
    rig.act(ShipCommand::StartFire { zone: z });
    rig.run_seconds(30.0);
    calm.run_seconds(30.0);
    assert!(rig.saw(&EventKind::FireStarted {
        ship: 0,
        zone: idx(z)
    }));
    assert!(rig.ship.zones[z].gas.o2 < calm.ship.zones[z].gas.o2);
    assert!(rig.ship.zones[z].gas.co2 > calm.ship.zones[z].gas.co2);
    assert!(rig.ship.zones[z].temp_k > calm.ship.zones[z].temp_k);
}

#[test]
fn ship_fire_spreads_through_open_door() {
    let mut rig = Rig::new();
    let cargo = rig.zone("cargo");
    rig.act(ShipCommand::StartFire { zone: cargo });
    assert!(
        rig.run_until(900.0, |r| r.fire("engineering") > 0.0),
        "no spread in 15 minutes"
    );
}

#[test]
fn ship_fire_does_not_spread_through_sealed_doors() {
    let mut rig = Rig::new();
    for door in ["door_eng_cargo", "door_life_cargo", "door_cargo_airlock"] {
        rig.seal(door);
    }
    let cargo = rig.zone("cargo");
    rig.act(ShipCommand::StartFire { zone: cargo });
    rig.run_seconds(600.0);
    assert_eq!(rig.fire("engineering"), 0.0);
    assert_eq!(rig.fire("life_support"), 0.0);
}

#[test]
fn ship_crew_puts_out_fire() {
    let mut rig = Rig::new();
    let (cargo, bo) = (rig.zone("cargo"), rig.crew("Bo"));
    rig.act(ShipCommand::StartFire { zone: cargo });
    rig.act(ShipCommand::Order {
        crew: bo,
        order: Order::FightFire(cargo),
    });
    assert!(rig.run_until(180.0, |r| r.saw(&EventKind::FireOut {
        ship: 0,
        zone: idx(cargo)
    })));
}

#[test]
fn ship_venting_puts_out_fire() {
    let mut rig = Rig::new();
    rig.seal("door_eng_cargo");
    let cargo = rig.zone("cargo");
    rig.act(ShipCommand::StartFire { zone: cargo });
    rig.act(ShipCommand::Breach {
        zone: cargo,
        area_m2: 0.5,
    });
    assert!(rig.run_until(60.0, |r| r.fire("cargo") == 0.0));
}

#[test]
fn ship_power_shortage_sheds_lowest_priority_first() {
    let mut rig = Rig::new();
    let cy = rig.crew("Cy");
    let quarters = rig.zone("quarters");
    rig.act(ShipCommand::Order {
        crew: cy,
        order: Order::GoTo(quarters),
    });
    rig.run_seconds(1.0);
    assert!(!rig.powered("cargo_climate"));
    for system in ["electrolyser", "scrubber", "vents", "radiator", "helm"] {
        assert!(rig.powered(system), "{system} lost power");
    }
}

#[test]
fn ship_flat_battery_still_keeps_life_support() {
    let mut rig = Rig::new();
    let cy = rig.crew("Cy");
    let quarters = rig.zone("quarters");
    rig.act(ShipCommand::Order {
        crew: cy,
        order: Order::GoTo(quarters),
    });
    rig.run_seconds(1800.0);
    // Flat: what is left cannot power even the smallest shed consumer.
    let b = rig.system("battery");
    let capacity = rig.ship.layout.systems[b].def.capacity_j;
    assert!(rig.ship.systems[b].charge_j < capacity * 0.01);
    for system in ["electrolyser", "scrubber", "vents", "radiator"] {
        assert!(rig.powered(system), "{system} lost power");
    }
    assert!(!rig.powered("quarters_sys"));
}

#[test]
fn ship_cut_conduit_unpowers_rooms_beyond_it() {
    let mut rig = Rig::new();
    let conduit = rig.conduit("conduit_bridge_quarters");
    rig.act(ShipCommand::CutConduit { conduit });
    rig.run_seconds(1.0);
    assert!(rig.powered("helm"));
    assert!(!rig.powered("quarters_sys"));
    assert!(!rig.powered("electrolyser"));
}

#[test]
fn ship_open_breaker_acts_like_a_cut() {
    let mut rig = Rig::new();
    let conduit = rig.conduit("conduit_eng_cargo");
    rig.act(ShipCommand::SetBreaker {
        conduit,
        closed: false,
    });
    rig.run_seconds(1.0);
    assert!(!rig.powered("cargo_climate"));
}

#[test]
fn ship_crew_dies_in_vacuum() {
    let mut rig = Rig::new();
    rig.seal("door_eng_cargo");
    let (cargo, bo) = (rig.zone("cargo"), rig.crew("Bo"));
    rig.act(ShipCommand::Order {
        crew: bo,
        order: Order::GoTo(cargo),
    });
    assert!(rig.run_until(60.0, |r| !r.ship.crew[bo].is_moving()));
    rig.act(ShipCommand::Breach {
        zone: cargo,
        area_m2: 0.5,
    });
    assert!(rig.run_until(120.0, |r| r.saw(&EventKind::CrewDied {
        ship: 0,
        crew: idx(bo)
    })));
}

#[test]
fn ship_crew_cannot_pass_sealed_doors() {
    let mut rig = Rig::new();
    for door in ["door_eng_cargo", "door_life_cargo", "door_cargo_airlock"] {
        rig.seal(door);
    }
    let (cargo, bo) = (rig.zone("cargo"), rig.crew("Bo"));
    let result = rig.try_do(ShipCommand::Order {
        crew: bo,
        order: Order::GoTo(cargo),
    });
    assert!(matches!(result, Err(ShipCommandError::Unreachable { .. })));
}

#[test]
fn ship_crew_patches_breach() {
    let mut rig = Rig::new();
    let (cargo, bo) = (rig.zone("cargo"), rig.crew("Bo"));
    rig.act(ShipCommand::Breach {
        zone: cargo,
        area_m2: 0.01,
    });
    rig.act(ShipCommand::Order {
        crew: bo,
        order: Order::PatchBreach(cargo),
    });
    assert!(rig.run_until(60.0, |r| {
        r.saw(&EventKind::BreachSealed {
            ship: 0,
            zone: idx(cargo),
        })
    }));
}

#[test]
fn ship_crew_walks_to_ordered_room() {
    let mut rig = Rig::new();
    let (cargo, bo) = (rig.zone("cargo"), rig.crew("Bo"));
    rig.act(ShipCommand::Order {
        crew: bo,
        order: Order::GoTo(cargo),
    });
    assert!(rig.run_until(60.0, |r| r.ship.crew[bo].zone == cargo
        && !r.ship.crew[bo].is_moving()));
}

#[test]
fn ship_unmanned_reactor_runs_at_half_output() {
    let mut rig = Rig::new();
    rig.run_seconds(0.1);
    assert!(rig.ship.systems[rig.system("reactor")].manned);
    let cy = rig.crew("Cy");
    let quarters = rig.zone("quarters");
    rig.act(ShipCommand::Order {
        crew: cy,
        order: Order::GoTo(quarters),
    });
    rig.run_seconds(0.1);
    let reactor = rig.system("reactor");
    assert!(!rig.ship.systems[reactor].manned);
    assert!((power::efficiency(&rig.ship, reactor) - 0.5).abs() < 1e-12);
}

#[test]
fn ship_bad_command_index_is_refused() {
    let mut rig = Rig::new();
    let result = rig.try_do(ShipCommand::CutConduit { conduit: 99 });
    assert!(matches!(result, Err(ShipCommandError::NoSuch { .. })));
}

#[test]
fn ship_bad_breach_size_is_refused() {
    let mut rig = Rig::new();
    let result = rig.try_do(ShipCommand::Breach {
        zone: 0,
        area_m2: -1.0,
    });
    assert!(matches!(result, Err(ShipCommandError::BadValue(_))));
}

#[test]
fn ship_same_commands_give_same_hash() {
    let run = || {
        let mut rig = Rig::new();
        let cargo = rig.zone("cargo");
        rig.act(ShipCommand::StartFire { zone: cargo });
        rig.run_seconds(120.0);
        let mut h = StateHasher::new();
        rig.ship.hash_into(&mut h);
        h.finish()
    };
    assert_eq!(run(), run());
}
