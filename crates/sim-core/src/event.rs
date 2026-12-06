//! Append-only truth log of typed events with stable IDs (DESIGN.md §16).
//! Compaction by age arrives with history (Stage 12).

use serde::{Deserialize, Serialize};

use crate::hash::StateHasher;
use crate::time::Tick;

/// Stable, sequential event identifier. Never reused.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct EventId(pub u64);

/// What happened. Ship events carry `ship`, the ship's index in the bubble
/// (0 is the first ship opened); their other indices refer to that ship's layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    /// A new galaxy was generated (the first event of every run).
    GalaxyGenerated {
        systems: u16,
        attempts: u32,
    },
    BubbleOpened,
    BubbleClosed,
    Breached {
        ship: u8,
        zone: u16,
        area_cm2: u32,
    },
    BreachSealed {
        ship: u8,
        zone: u16,
    },
    FireStarted {
        ship: u8,
        zone: u16,
    },
    FireOut {
        ship: u8,
        zone: u16,
    },
    ConduitChanged {
        ship: u8,
        conduit: u16,
        intact: bool,
    },
    DoorChanged {
        ship: u8,
        door: u16,
        state: u8,
    },
    PowerChanged {
        ship: u8,
        system: u16,
        on: bool,
    },
    SystemOverheated {
        ship: u8,
        system: u16,
    },
    SystemRecovered {
        ship: u8,
        system: u16,
    },
    CrewDied {
        ship: u8,
        crew: u16,
    },
    CrewBlocked {
        ship: u8,
        crew: u16,
    },
    SystemBroken {
        ship: u8,
        system: u16,
    },
    SystemRepaired {
        ship: u8,
        system: u16,
    },
    /// `ship` fired weapon `system`.
    VolleyFired {
        ship: u8,
        system: u16,
    },
    /// A volley missed `ship`.
    VolleyMissed {
        ship: u8,
    },
    /// A volley struck `ship`: `absorbed` by shields and `hull` through, in tenths of a point.
    VolleyHit {
        ship: u8,
        absorbed: u32,
        hull: u32,
    },
    ShieldDown {
        ship: u8,
    },
    /// The fight ended: `winner` is a ship index, or 255 for a draw.
    CombatEnded {
        winner: u8,
    },
    /// The bubble switched between full fidelity and abstract stepping.
    FidelityChanged {
        abstract_mode: bool,
    },
    /// Boarding: `unit` 0 is the officer, 1 + i is enemy i.
    ShotFired {
        unit: u8,
    },
    /// Boarding: `damage` in tenths of a point.
    UnitHit {
        unit: u8,
        damage: u32,
    },
    UnitKilled {
        unit: u8,
    },
    ShieldBroken,
    ReloadStarted {
        weapon: u8,
    },
    MedkitUsed,
    GrenadeThrown,
    /// `zone` is `u16::MAX` outside any room.
    GrenadeExploded {
        zone: u16,
    },
    /// The officer used a door, airlock or breaker.
    Used,
    Surrendered,
    BoardingCleared,
    OfficerDown,
    /// A command-piloted trader bought (`sold` false) or sold `qty` of `good`
    /// at `world`. Planner trades are not logged (too many; §5b-4).
    Traded {
        trader: u32,
        world: u16,
        good: u8,
        qty: u32,
        sold: bool,
    },
    /// A command-piloted trader left `from` for `to` (the route's end).
    Departed {
        trader: u32,
        from: u16,
        to: u16,
    },
    /// A command-piloted trader docked at the end of its route.
    Arrived {
        trader: u32,
        system: u16,
    },
    /// World `world` ran short of a good it needs.
    ShortageBegan {
        world: u16,
        good: u8,
    },
    /// World `world` is no longer short of `good`.
    ShortageEnded {
        world: u16,
        good: u8,
    },
    /// People at `world` have been dying of hunger or thirst long enough
    /// to call it a famine (a chronicle headline).
    FamineBegan {
        world: u16,
        /// The world had another famine begin within `famine_repeat_years`
        /// (not a headline; counted per decade).
        recurring: bool,
    },
    /// The famine at `world` is over; it lasted `days` days.
    FamineEnded {
        world: u16,
        days: u32,
        /// As for the famine's start.
        recurring: bool,
    },
    /// Control of `world` passed from faction `from` to `to` (faction
    /// indices; `factions::INDEPENDENT` for no one).
    WorldChangedHands {
        world: u16,
        from: u8,
        to: u8,
    },
    /// Factions `a` and `b` (a < b) made a pact.
    PactSigned {
        a: u8,
        b: u8,
    },
    /// Their pact ran its term and both renewed it.
    PactRenewed {
        a: u8,
        b: u8,
    },
    /// Their pact ran its term and one side let it go.
    PactLapsed {
        a: u8,
        b: u8,
    },
    /// Faction `by` broke its pact with `with`.
    PactBroken {
        by: u8,
        with: u8,
    },
    /// Faction `faction`'s leader died, or was `overthrown` in a challenge
    /// (a lost war or a weak spell), and was succeeded by a leader of
    /// archetype `archetype` named `name` (indices into the faction's
    /// leader definitions); `desperate` when a weak candidate could win.
    LeaderSucceeded {
        faction: u8,
        archetype: u16,
        name: u16,
        desperate: bool,
        overthrown: bool,
    },
    /// Faction `owner` launched a ship of fleet class `class`.
    ShipCommissioned {
        owner: u8,
        class: u16,
    },
    /// Faction `owner` lost a ship of class `class` (`starved`: for want
    /// of supply rather than in battle).
    ShipLost {
        owner: u8,
        class: u16,
        starved: bool,
    },
    /// Faction `by` declared war on `on`.
    WarDeclared {
        by: u8,
        on: u8,
    },
    /// Factions `a` and `b` (a < b) made peace after `days` of war.
    PeaceMade {
        a: u8,
        b: u8,
        days: u32,
    },
    /// Fleets of `a` and `b` fought at `system`; each side lost ships.
    BattleFought {
        system: u16,
        a: u8,
        b: u8,
        lost_a: u8,
        lost_b: u8,
    },
    /// Pirate cell `cell` formed with its haven on world `haven`.
    PirateCellFormed {
        cell: u16,
        haven: u16,
    },
    /// Pirate cell `cell` raided trader `trader` leaving `system`, taking
    /// loot worth `value` at its haven.
    TraderRaided {
        cell: u16,
        trader: u32,
        system: u16,
        value: u64,
    },
    /// Pirate cell `cell` lost its last ship.
    PirateCellGone {
        cell: u16,
    },
    /// Clan `cell` demands `toll` of commanded trader `trader`.
    TollDemanded {
        cell: u16,
        trader: u32,
        system: u16,
        toll: u64,
    },
    TollPaid {
        cell: u16,
        trader: u32,
        toll: u64,
    },
    TollRefused {
        cell: u16,
        trader: u32,
    },
    /// Clan `winner` beat clan `loser` and took in what was left of it.
    ClanAbsorbed {
        winner: u16,
        loser: u16,
    },
    /// Faction `faction` sacked clan `cell`'s haven; it has a new one on
    /// world `haven`.
    ClanScattered {
        cell: u16,
        faction: u8,
        haven: u16,
    },
    /// Faction `faction`'s fleet fought clan `cell` in `system`.
    PiratesFought {
        cell: u16,
        faction: u8,
        system: u16,
        lost_cell: u8,
        lost_fleet: u8,
    },
    /// Beaten faction `faction` joined `by`; `cells` clans of deserters
    /// turned pirate.
    FactionAbsorbed {
        faction: u8,
        by: u8,
        cells: u8,
    },
    /// Beaten faction `faction` broke up into `cells` remnant clans.
    FactionCollapsed {
        faction: u8,
        cells: u8,
    },
    /// Faction `faction` is back, holding `world`.
    FactionReturned {
        faction: u8,
        world: u16,
    },
    /// A freighter hired by `by` sold `qty` of `good` to `to`'s yard.
    WarGoodsDelivered {
        by: u8,
        to: u8,
        good: u8,
        qty: u32,
    },
    /// Trader `trader`, attacked by clan `cell` at `system`, ran (having
    /// dumped cargo if `dumped`); `escaped` if it got away (§7b, Draft 70).
    EscapeTried {
        cell: u16,
        trader: u32,
        system: u16,
        dumped: bool,
        escaped: bool,
    },
    /// Clan `cell` destroyed trader `trader`'s ship at `system`.
    TraderLost {
        cell: u16,
        trader: u32,
        system: u16,
    },
    /// A crew starts over in lost trader `trader`'s slot at `system` (a new
    /// crew, or the same captain in a new ship).
    CrewRestarted {
        trader: u32,
        system: u16,
    },
    /// Trader `trader` took contract `id` of kind `kind` (§6b; 0 delivery,
    /// 1 scouting, 2 rescue, 3 smuggling).
    ContractTaken {
        id: u32,
        trader: u32,
        kind: u8,
    },
    /// Trader `trader` did contract `id` and was paid.
    ContractDone {
        id: u32,
        trader: u32,
        kind: u8,
    },
    /// Trader `trader` failed contract `id`: out of time, abandoned, its
    /// ship lost, or `caught` smuggling.
    ContractFailed {
        id: u32,
        trader: u32,
        kind: u8,
        caught: bool,
    },
    /// Trader `by` brought the stranded crew of lost trader `trader` home.
    CrewRescued {
        trader: u32,
        by: u32,
    },
    /// Faction `faction` became the hegemon with a true score of `score` %
    /// (DESIGN.md §8.1).
    HegemonyBegan {
        faction: u8,
        score: u8,
    },
    /// Faction `faction`'s hegemony ended after `days`.
    HegemonyEnded {
        faction: u8,
        days: u32,
    },
    /// Faction `faction`, in strife, began buying enough loyalty to hold
    /// its far worlds (§8.1 favours).
    FavoursBegan {
        faction: u8,
    },
    /// Its favours no longer hold them; it spent `spent` credits.
    FavoursFailed {
        faction: u8,
        spent: u64,
    },
    /// Faction `member` joined the coalition against `against` (§8.1).
    CoalitionJoined {
        member: u8,
        against: u8,
    },
    /// Faction `member` left the coalition against `against` after `days`.
    CoalitionLeft {
        member: u8,
        against: u8,
        days: u32,
    },
}

impl EventKind {
    /// This kind's fixed hash code (the history counts events by it).
    #[must_use]
    pub fn code(&self) -> u64 {
        self.fields().0
    }

    /// `(code, a, b)`: a fixed numbering for hashing. Never renumber a code.
    /// Ship events add `1000 × ship` to their code.
    fn fields(&self) -> (u64, u64, u64) {
        use EventKind as E;
        if let Some(f) = self
            .boarding_fields()
            .or_else(|| self.combat_fields())
            .or_else(|| self.trade_fields())
            .or_else(|| self.faction_fields())
        {
            return f;
        }
        let (code, ship, a, b): (u64, u8, u64, u64) = match *self {
            // Codes 1 and 2 were the Stage 1 toy world's events; retired.
            E::GalaxyGenerated { systems, attempts } => (36, 0, systems.into(), attempts.into()),
            E::BubbleOpened => (3, 0, 0, 0),
            E::BubbleClosed => (4, 0, 0, 0),
            E::Breached {
                ship,
                zone,
                area_cm2,
            } => (5, ship, zone.into(), area_cm2.into()),
            E::BreachSealed { ship, zone } => (6, ship, zone.into(), 0),
            E::FireStarted { ship, zone } => (7, ship, zone.into(), 0),
            E::FireOut { ship, zone } => (8, ship, zone.into(), 0),
            E::ConduitChanged {
                ship,
                conduit,
                intact,
            } => (9, ship, conduit.into(), intact.into()),
            E::DoorChanged { ship, door, state } => (10, ship, door.into(), state.into()),
            E::PowerChanged { ship, system, on } => (11, ship, system.into(), on.into()),
            E::SystemOverheated { ship, system } => (12, ship, system.into(), 0),
            E::SystemRecovered { ship, system } => (13, ship, system.into(), 0),
            E::CrewDied { ship, crew } => (14, ship, crew.into(), 0),
            E::CrewBlocked { ship, crew } => (15, ship, crew.into(), 0),
            E::SystemBroken { ship, system } => (16, ship, system.into(), 0),
            E::SystemRepaired { ship, system } => (17, ship, system.into(), 0),
            // Combat and boarding events are numbered in combat_fields and oarding_fields.
            _ => (0, 0, 0, 0),
        };
        (code + 1000 * u64::from(ship), a, b)
    }

    /// Codes 18..=23: combat events.
    fn combat_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        let ship_code = |code: u64, ship: u8| code + 1000 * u64::from(ship);
        Some(match *self {
            E::VolleyFired { ship, system } => (ship_code(18, ship), system.into(), 0),
            E::VolleyMissed { ship } => (ship_code(19, ship), 0, 0),
            E::VolleyHit {
                ship,
                absorbed,
                hull,
            } => (ship_code(20, ship), absorbed.into(), hull.into()),
            E::ShieldDown { ship } => (ship_code(21, ship), 0, 0),
            E::CombatEnded { winner } => (22, winner.into(), 0),
            E::FidelityChanged { abstract_mode } => (23, abstract_mode.into(), 0),
            _ => return None,
        })
    }

    /// Codes 37..=43: trade and economy events.
    fn trade_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        Some(match *self {
            E::Traded {
                trader,
                world,
                good,
                qty,
                sold,
            } => (
                37,
                u64::from(trader) << 32 | u64::from(world) << 8 | u64::from(good),
                u64::from(qty) << 1 | u64::from(sold),
            ),
            E::Departed { trader, from, to } => {
                (38, trader.into(), u64::from(from) << 16 | u64::from(to))
            }
            E::Arrived { trader, system } => (39, trader.into(), system.into()),
            E::ShortageBegan { world, good } => (40, world.into(), good.into()),
            E::ShortageEnded { world, good } => (41, world.into(), good.into()),
            E::FamineBegan { world, recurring } => (42, world.into(), recurring.into()),
            E::FamineEnded {
                world,
                days,
                recurring,
            } => (
                43,
                u64::from(world) << 1 | u64::from(recurring),
                days.into(),
            ),
            _ => return None,
        })
    }

    /// Codes 44..=54: faction, fleet and war events (then pirates).
    fn faction_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        let pair = |a: u8, b: u8| u64::from(a) << 8 | u64::from(b);
        Some(match *self {
            E::WorldChangedHands { world, from, to } => (44, world.into(), pair(from, to)),
            E::PactSigned { a, b } => (45, pair(a, b), 0),
            E::PactRenewed { a, b } => (46, pair(a, b), 0),
            E::PactLapsed { a, b } => (47, pair(a, b), 0),
            E::PactBroken { by, with } => (48, pair(by, with), 0),
            E::LeaderSucceeded {
                faction,
                archetype,
                name,
                desperate,
                overthrown,
            } => (
                49,
                u64::from(faction) << 2 | u64::from(overthrown) << 1 | u64::from(desperate),
                u64::from(archetype) << 16 | u64::from(name),
            ),
            E::ShipCommissioned { owner, class } => (50, owner.into(), class.into()),
            E::ShipLost {
                owner,
                class,
                starved,
            } => (51, u64::from(owner) << 1 | u64::from(starved), class.into()),
            E::WarDeclared { by, on } => (52, pair(by, on), 0),
            E::PeaceMade { a, b, days } => (53, pair(a, b), days.into()),
            E::BattleFought {
                system,
                a,
                b,
                lost_a,
                lost_b,
            } => (
                54,
                u64::from(system) << 16 | pair(a, b),
                pair(lost_a, lost_b),
            ),
            _ => return self.pirate_fields(),
        })
    }

    /// Codes 55..=57: pirate events; 58..=59: hegemony; 60..=61: coalitions;
    /// 62..=63: favours; 64..=69: tolls and clans
    /// (`clan_fields`); 70..=72: fates.
    fn pirate_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        Some(match *self {
            E::PirateCellFormed { cell, haven } => (55, cell.into(), haven.into()),
            E::TraderRaided {
                cell,
                trader,
                system,
                value,
            } => (
                56,
                u64::from(cell) << 48 | u64::from(system) << 32 | u64::from(trader),
                value,
            ),
            E::PirateCellGone { cell } => (57, cell.into(), 0),
            E::HegemonyBegan { faction, score } => (58, faction.into(), score.into()),
            E::HegemonyEnded { faction, days } => (59, faction.into(), days.into()),
            E::FavoursBegan { faction } => (62, faction.into(), 0),
            E::FavoursFailed { faction, spent } => (63, faction.into(), spent),
            E::CoalitionJoined { member, against } => {
                (60, u64::from(member) << 8 | u64::from(against), 0)
            }
            E::CoalitionLeft {
                member,
                against,
                days,
            } => (61, u64::from(member) << 8 | u64::from(against), days.into()),
            _ => return self.clan_fields(),
        })
    }

    /// Codes 70..=72: factions beaten and back; 73: war supply; 74..=76:
    /// ships lost to pirates (`loss_fields`).
    fn fate_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        Some(match *self {
            E::FactionAbsorbed { faction, by, cells } => {
                (70, u64::from(faction) << 8 | u64::from(by), cells.into())
            }
            E::FactionCollapsed { faction, cells } => (71, faction.into(), cells.into()),
            E::FactionReturned { faction, world } => (72, faction.into(), world.into()),
            E::WarGoodsDelivered { by, to, good, qty } => (
                73,
                u64::from(by) << 16 | u64::from(to) << 8 | u64::from(good),
                qty.into(),
            ),
            _ => return self.loss_fields(),
        })
    }

    /// Codes 74..=76: escapes, ships lost and crews restarting.
    fn loss_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        Some(match *self {
            E::EscapeTried {
                cell,
                trader,
                system,
                dumped,
                escaped,
            } => (
                74,
                u64::from(cell) << 48 | u64::from(system) << 32 | u64::from(trader),
                u64::from(dumped) << 1 | u64::from(escaped),
            ),
            E::TraderLost {
                cell,
                trader,
                system,
            } => (
                75,
                u64::from(cell) << 48 | u64::from(system) << 32 | u64::from(trader),
                0,
            ),
            E::CrewRestarted { trader, system } => (76, trader.into(), system.into()),
            _ => return self.contract_fields(),
        })
    }

    /// Codes 77..=80: contracts taken, done, failed; crews rescued.
    fn contract_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        let job = |id: u32, trader: u32| u64::from(id) << 32 | u64::from(trader);
        Some(match *self {
            E::ContractTaken { id, trader, kind } => (77, job(id, trader), kind.into()),
            E::ContractDone { id, trader, kind } => (78, job(id, trader), kind.into()),
            E::ContractFailed {
                id,
                trader,
                kind,
                caught,
            } => (
                79,
                job(id, trader),
                u64::from(kind) << 1 | u64::from(caught),
            ),
            E::CrewRescued { trader, by } => (80, job(trader, by), 0),
            _ => return None,
        })
    }

    /// Codes 64..=69: tolls and pirate clans.
    fn clan_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        Some(match *self {
            E::TollDemanded {
                cell,
                trader,
                system,
                toll,
            } => (
                64,
                u64::from(cell) << 48 | u64::from(system) << 32 | u64::from(trader),
                toll,
            ),
            E::TollPaid { cell, trader, toll } => {
                (65, u64::from(cell) << 32 | u64::from(trader), toll)
            }
            E::TollRefused { cell, trader } => (66, u64::from(cell) << 32 | u64::from(trader), 0),
            E::ClanAbsorbed { winner, loser } => {
                (67, u64::from(winner) << 16 | u64::from(loser), 0)
            }
            E::ClanScattered {
                cell,
                faction,
                haven,
            } => (68, u64::from(cell) << 16 | u64::from(haven), faction.into()),
            E::PiratesFought {
                cell,
                faction,
                system,
                lost_cell,
                lost_fleet,
            } => (
                69,
                u64::from(cell) << 32 | u64::from(system) << 8 | u64::from(faction),
                u64::from(lost_cell) << 8 | u64::from(lost_fleet),
            ),
            _ => return self.fate_fields(),
        })
    }

    /// Codes 24..=35: boarding events (no ship index; one boarding at a time).
    fn boarding_fields(&self) -> Option<(u64, u64, u64)> {
        use EventKind as E;
        Some(match *self {
            E::ShotFired { unit } => (24, unit.into(), 0),
            E::UnitHit { unit, damage } => (25, unit.into(), damage.into()),
            E::UnitKilled { unit } => (26, unit.into(), 0),
            E::ShieldBroken => (27, 0, 0),
            E::ReloadStarted { weapon } => (28, weapon.into(), 0),
            E::MedkitUsed => (29, 0, 0),
            E::GrenadeThrown => (30, 0, 0),
            E::GrenadeExploded { zone } => (31, zone.into(), 0),
            E::Used => (32, 0, 0),
            E::Surrendered => (33, 0, 0),
            E::BoardingCleared => (34, 0, 0),
            E::OfficerDown => (35, 0, 0),
            _ => return None,
        })
    }

    fn hash_into(&self, h: &mut StateHasher) {
        let (code, a, b) = self.fields();
        h.write_u64(code);
        h.write_u64(a);
        h.write_u64(b);
    }
}
/// One logged event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub tick: Tick,
    pub kind: EventKind,
}

/// The append-only log. Keeps a running digest so hashing it is O(1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventLog {
    events: Vec<Event>,
    next_id: u64,
    digest: u64,
}

impl Default for EventLog {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            next_id: 0,
            digest: StateHasher::new().state(),
        }
    }
}

impl EventLog {
    /// Appends an event and returns its ID.
    pub fn push(&mut self, tick: Tick, kind: EventKind) -> EventId {
        let id = EventId(self.next_id);
        self.next_id += 1;
        let mut h = StateHasher::from_state(self.digest);
        h.write_u64(id.0);
        h.write_u64(tick.0);
        kind.hash_into(&mut h);
        self.digest = h.state();
        self.events.push(Event { id, tick, kind });
        id
    }

    /// Number of events ever logged.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.next_id
    }

    /// Whether nothing has been logged.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.next_id == 0
    }

    /// Removes and returns the events logged before `before`, oldest
    /// first (for compaction into the history). IDs and the digest are kept,
    /// so later events keep their IDs and the hash is unchanged.
    pub fn drain_before(&mut self, before: Tick) -> Vec<Event> {
        let end = self.events.partition_point(|e| e.tick < before);
        self.events.drain(..end).collect()
    }

    /// Events still held in full detail.
    #[must_use]
    pub fn held(&self) -> usize {
        self.events.len()
    }

    /// Events with an ID at or after `from`, oldest first.
    #[must_use]
    pub fn since(&self, from: EventId) -> &[Event] {
        let start = self.events.partition_point(|e| e.id < from);
        &self.events[start..]
    }

    /// Feeds the log's running digest into a state hash.
    pub fn hash_into(&self, h: &mut StateHasher) {
        h.write_u64(self.next_id);
        h.write_u64(self.digest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn met() -> EventKind {
        EventKind::GalaxyGenerated {
            systems: 60,
            attempts: 1,
        }
    }

    #[test]
    fn event_log_ids_are_sequential() {
        let mut log = EventLog::default();
        assert_eq!(log.push(Tick::ZERO, met()), EventId(0));
        assert_eq!(log.push(Tick::ZERO, met()), EventId(1));
    }

    #[test]
    fn event_log_empty_has_len_zero() {
        let log = EventLog::default();
        assert!(log.is_empty());
        assert_eq!(log.len(), 0);
    }

    #[test]
    fn event_log_since_returns_tail() {
        let mut log = EventLog::default();
        for _ in 0..5 {
            log.push(Tick::ZERO, met());
        }
        let tail = log.since(EventId(3));
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[0].id, EventId(3));
    }

    #[test]
    fn event_log_digest_changes_with_content() {
        let mut a = EventLog::default();
        let mut b = EventLog::default();
        a.push(Tick::ZERO, met());
        b.push(
            Tick::ZERO,
            EventKind::GalaxyGenerated {
                systems: 60,
                attempts: 2,
            },
        );
        assert_ne!(a.digest, b.digest);
    }

    #[test]
    fn event_log_since_past_end_is_empty() {
        let mut log = EventLog::default();
        log.push(Tick::ZERO, met());
        assert!(log.since(EventId(10)).is_empty());
    }
}
