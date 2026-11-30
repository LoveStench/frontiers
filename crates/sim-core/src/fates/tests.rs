use sim_data::Content;

use super::*;
use crate::GenConfig;
use crate::factions::{self};
use crate::galaxy::Galaxy;
use crate::war::Wars;

struct Setup {
    factions: Vec<Faction>,
    economy: Economy,
    control: Vec<u8>,
    military: Military,
    wars: Wars,
    pirates: Pirates,
    tuning: FactionTuning,
}

const NEAR_BEATEN: u32 = 89;

fn setup() -> Setup {
    let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
    let g = Galaxy::generate(&GenConfig::with_seed(1), &c);
    let mut economy = Economy::new(&g, &c, 1);
    for w in &mut economy.worlds {
        w.influence = vec![0; 3];
    }
    let control = vec![INDEPENDENT; economy.worlds.len()];
    Setup {
        factions: factions::place(&g, &c, 1),
        control,
        military: Military::new(&c, 1),
        wars: Wars::default(),
        pirates: Pirates::new(&c, 1, economy.bases()),
        tuning: c.faction_tuning,
        economy,
    }
}

impl Setup {
    fn day(&mut self) -> Vec<EventKind> {
        let mut events = Vec::new();
        let mut realm = Realm {
            factions: &mut self.factions,
            economy: &mut self.economy,
            control: &self.control,
            military: &mut self.military,
            wars: &mut self.wars,
            pirates: &mut self.pirates,
            tuning: &self.tuning,
        };
        daily(&mut realm, &mut events);
        events
    }

    /// Every other faction holds a world; faction `f` is a day from its end,
    /// with a full fleet and some money.
    fn brink(&mut self, f: usize) {
        for g in 0..self.factions.len() {
            self.control[g] = u8::try_from(g).unwrap_or(0);
        }
        self.control[f] = INDEPENDENT;
        self.factions[f].fate.landless_days = NEAR_BEATEN;
        self.factions[f].treasury = 1001;
        let hub = self.factions[f].hub;
        self.military
            .grant_fleets(u8::try_from(f).unwrap_or(0), hub, 1);
    }

    fn fleet_ships(&self, f: u8) -> usize {
        self.military.fleets_of(f).map(|x| x.ships.len()).sum()
    }

    fn clan_ships(&self) -> usize {
        self.pirates.cells.iter().map(|c| c.ships.len()).sum()
    }

    /// Faction 0 fell long ago, and its one clan is strong.
    fn remnant(&mut self) {
        self.brink(0);
        self.factions[0].piracy.chance = 100;
        self.factions[0].piracy.cells = 1;
        self.day();
        self.economy.day += self.tuning.fates.return_days;
        let cell = &mut self.pirates.cells[0];
        cell.credits = self.tuning.fates.return_credits;
        while cell.size() < self.tuning.fates.return_ships {
            let ship = cell.ships[0].clone();
            cell.ships.push(ship);
        }
    }
}

#[test]
fn daily_a_faction_with_a_world_is_never_beaten() {
    let mut s = setup();
    s.brink(0);
    s.control[0] = 0;
    assert!(s.day().is_empty());
    assert_eq!(
        s.factions[0].fate.landless_days, 0,
        "the count starts again"
    );
}

#[test]
fn daily_landless_a_day_short_is_not_beaten() {
    let mut s = setup();
    s.brink(0);
    s.factions[0].fate.landless_days = NEAR_BEATEN - 1;
    assert!(s.day().is_empty());
    assert_eq!(s.factions[0].fate.fallen, None);
}

#[test]
fn fall_pirate_turns_its_ships_and_money_into_clans() {
    let mut s = setup();
    s.brink(0);
    s.factions[0].piracy.chance = 100;
    s.factions[0].piracy.cells = 2;
    s.pirates_price_zero();
    let ships = s.fleet_ships(0);
    let events = s.day();
    assert_eq!(
        events,
        vec![EventKind::FactionCollapsed {
            faction: 0,
            cells: 2
        }]
    );
    assert!(ships > 1);
    assert_eq!((s.fleet_ships(0), s.clan_ships()), (0, ships));
    let money: u64 = s.pirates.cells.iter().map(|c| c.credits).sum();
    assert_eq!((s.factions[0].treasury, money), (0, 1001));
    assert!(s.pirates.cells.iter().all(|c| c.origin == Some(0)));
}

impl Setup {
    /// Clans need no float, so money is conserved to the credit.
    fn pirates_price_zero(&mut self) {
        self.pirates.ship_price = 0;
    }
}

#[test]
fn fall_friendly_joins_the_best_liked_and_leaves_deserters() {
    let mut s = setup();
    s.brink(0);
    s.factions[0].piracy.chance = 0;
    s.factions[0].piracy.deserters = 1;
    s.factions[0].affinity = vec![0, 5, 50];
    s.factions[0].grudges = vec![0; 3];
    let ships = s.fleet_ships(0);
    let before = s.factions[2].treasury;
    let events = s.day();
    assert_eq!(
        events,
        vec![EventKind::FactionAbsorbed {
            faction: 0,
            by: 2,
            cells: 1
        }]
    );
    assert_eq!(s.fleet_ships(2) + s.clan_ships(), ships);
    assert_eq!(s.factions[2].treasury, before + 1001);
}

#[test]
fn fall_friendless_turns_pirate() {
    let mut s = setup();
    s.brink(0);
    s.factions[0].piracy.chance = 0;
    s.factions[0].affinity = vec![0; 3];
    s.factions[0].grudges = vec![50; 3];
    assert!(matches!(
        s.day()[..],
        [EventKind::FactionCollapsed { faction: 0, .. }]
    ));
}

#[test]
fn fall_ends_its_influence_wars_and_pacts() {
    let mut s = setup();
    s.brink(0);
    s.economy.worlds[5].influence[0] = 40;
    s.factions[1].coalition = Some((0, 3));
    s.day();
    assert!(s.economy.worlds.iter().all(|w| w.influence[0] == 0));
    assert_eq!(s.factions[1].coalition, None);
    assert!(s.factions[0].fate.fallen.is_some());
}

#[test]
fn fall_happens_once() {
    let mut s = setup();
    s.brink(0);
    assert_eq!(s.day().len(), 1);
    assert!(s.day().is_empty());
}

#[test]
fn return_strong_old_clan_brings_the_faction_back() {
    let mut s = setup();
    s.remnant();
    let grudges = s.factions[0].grudges.clone();
    let haven = s.pirates.cells[0].haven;
    let ships = s.clan_ships();
    let events = s.day();
    assert_eq!(
        events,
        vec![EventKind::FactionReturned {
            faction: 0,
            world: haven
        }]
    );
    assert_eq!(s.factions[0].fate.fallen, None);
    assert_eq!(s.factions[0].grudges, grudges);
    assert_eq!(s.factions[0].treasury, s.tuning.fates.return_credits);
    assert!(s.pirates.cells.is_empty());
    assert_eq!(s.fleet_ships(0), ships);
    let inf = &s.economy.worlds[usize::from(haven)].influence;
    assert_eq!(factions::controller(inf, &s.tuning), 0);
}

#[test]
fn return_too_soon_or_too_weak_waits() {
    let mut s = setup();
    s.remnant();
    s.economy.day -= 1;
    assert!(s.day().is_empty(), "too soon");
    s.economy.day += 1;
    s.pirates.cells[0].credits -= 1;
    assert!(s.day().is_empty(), "too poor");
    s.pirates.cells[0].credits += 1;
    s.pirates.cells[0].ships.truncate(1);
    assert!(s.day().is_empty(), "too few ships");
}

#[test]
fn return_waits_while_the_haven_is_held() {
    let mut s = setup();
    s.remnant();
    let haven = usize::from(s.pirates.cells[0].haven);
    s.control[haven] = 1;
    assert!(s.day().is_empty());
}
