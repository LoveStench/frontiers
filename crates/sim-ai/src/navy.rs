//! Navy decisions (DESIGN.md §7b fleets): how big a navy a faction keeps
//! and where its fleets stand. Pure functions over what the faction knows:
//! its own fleets and yards (its own records), its worlds and its beliefs
//! about rivals' pressure (through `faction::Outlook`).

use crate::faction::Outlook;

/// What a faction weighs when deciding whether to lay down a ship.
#[derive(Debug, Clone)]
pub struct NavyOutlook {
    /// Its navy drive (0-100): how much fleet it keeps per world held.
    pub navy: u32,
    /// Strength of its fleets now, and of ships on order.
    pub strength: u32,
    pub building: u32,
    /// Worlds it holds.
    pub held: u32,
    /// Believed strength of enemies it must answer (0 in peace).
    pub threat: u32,
    pub treasury: u64,
    pub reserve: u64,
    /// Per class: (strength, rough cost at base prices).
    pub classes: Vec<(u32, u64)>,
    /// Ships it may still add (fleet limits less ships and orders).
    pub room: u32,
    /// Whether any of its fleets is short of supplies (it builds no more
    /// ships it cannot keep).
    pub hungry: bool,
    /// Quantity over quality (manpower): it lays down its cheapest class.
    pub cheapest: bool,
}

/// The strength a faction wants: a share of its worlds by its navy drive,
/// plus enough to answer believed threats.
#[must_use]
pub fn wanted(o: &NavyOutlook) -> u32 {
    o.held * o.navy / 100 + o.threat * 3 / 2
}

/// The class to lay down, if its navy is short of what it wants: the
/// strongest it can pay for out of half its spare money, or the cheapest
/// if it builds for quantity (the first on a tie).
#[must_use]
pub fn build_order(o: &NavyOutlook) -> Option<u16> {
    if o.room == 0 || o.hungry || o.strength + o.building >= wanted(o) {
        return None;
    }
    let spare = o.treasury.saturating_sub(o.reserve) / 2;
    let affordable = o
        .classes
        .iter()
        .enumerate()
        .filter(|(_, c)| c.1 <= spare)
        .filter_map(|(i, &c)| Some((u16::try_from(i).ok()?, c)));
    let pick = if o.cheapest {
        affordable.min_by_key(|&(i, (_, cost))| (cost, i))
    } else {
        affordable.min_by_key(|&(i, (strength, _))| (std::cmp::Reverse(strength), i))
    };
    pick.map(|(i, _)| i)
}

/// Systems where it holds worlds, ranked by believed pressure (the
/// strongest rival influence it knows of on a world there; its governors
/// report its own worlds), the most pressed first, then by index.
#[must_use]
pub fn frontier(o: &Outlook) -> Vec<(u16, u32)> {
    let mut by_system: Vec<(u16, u32)> = Vec::new();
    for w in (0..o.held.len()).filter(|&w| o.held[w]) {
        let system = o.world_system[w];
        let pressure = u32::from(o.pressure.get(w).copied().unwrap_or(0));
        match by_system.iter_mut().find(|(s, _)| *s == system) {
            Some((_, p)) => *p = (*p).max(pressure),
            None => by_system.push((system, pressure)),
        }
    }
    by_system.retain(|&(_, p)| p > 0);
    by_system.sort_unstable_by_key(|&(s, p)| (std::cmp::Reverse(p), s));
    by_system
}

/// Where each fleet should stand, for fleets in the order given (strongest
/// first): the most pressed frontier systems in turn, then the hub.
#[must_use]
pub fn stations(o: &Outlook, fleets: usize) -> Vec<u16> {
    let front = frontier(o);
    (0..fleets)
        .map(|i| front.get(i).map_or(o.hub, |&(s, _)| s))
        .collect()
}

/// Raid reports in one system before a fleet is sent there.
const HUNT_REPORTS: u32 = 3;

/// What a faction at peace weighs when it might hunt pirates: the havens
/// it knows of and where raids were reported lately (system, how many).
pub struct HuntOutlook<'a> {
    pub havens: &'a [u16],
    pub raids: &'a [(u16, u32)],
}

/// Where a faction at peace, with no world invaded, sends a fleet after
/// pirates: the nearest haven it knows of, else the system with the most
/// raids reported, within supply reach of its worlds (lowest index on a tie).
#[must_use]
pub fn hunt(o: &Outlook, h: &HuntOutlook) -> Option<u16> {
    if !o.wars.is_empty() || !o.invaded.is_empty() {
        return None;
    }
    let reach = |s: u16| {
        let held = (0..o.held.len()).filter(|&w| o.held[w]);
        let hours = held.map(|w| o.routes.hours(o.world_system[w], s)).min();
        hours.filter(|&t| t <= o.supply_reach)
    };
    let haven = h.havens.iter().filter_map(|&s| Some((reach(s)?, s))).min();
    let raided = || {
        h.raids
            .iter()
            .filter(|r| r.1 >= HUNT_REPORTS && reach(r.0).is_some())
            .max_by_key(|r| (r.1, std::cmp::Reverse(r.0)))
    };
    haven.map(|(_, s)| s).or_else(|| raided().map(|r| r.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn navy() -> NavyOutlook {
        NavyOutlook {
            navy: 50,
            strength: 0,
            building: 0,
            held: 20,
            threat: 0,
            treasury: 1_000_000,
            reserve: 0,
            classes: vec![(2, 10_000), (12, 60_000), (5, 25_000)],
            room: 10,
            hungry: false,
            cheapest: false,
        }
    }

    #[test]
    fn wanted_grows_with_worlds_drive_and_threat() {
        let mut o = navy();
        assert_eq!(wanted(&o), 10);
        o.threat = 8;
        assert_eq!(wanted(&o), 22);
    }

    #[test]
    fn build_order_takes_the_strongest_it_can_afford() {
        let mut o = navy();
        assert_eq!(build_order(&o), Some(1));
        o.treasury = 60_000;
        assert_eq!(build_order(&o), Some(2));
    }

    #[test]
    fn build_order_stops_when_strong_enough_or_full() {
        let mut o = navy();
        o.strength = 6;
        o.building = 4;
        assert_eq!(build_order(&o), None);
        let mut o = navy();
        o.room = 0;
        assert_eq!(build_order(&o), None);
    }

    #[test]
    fn build_order_for_quantity_takes_the_cheapest() {
        let mut o = navy();
        o.cheapest = true;
        assert_eq!(build_order(&o), Some(0));
        o.classes = vec![(5, 25_000), (2, 25_000)];
        assert_eq!(build_order(&o), Some(0), "the first on a tie");
    }

    #[test]
    fn build_order_for_quantity_without_money_builds_nothing() {
        let mut o = navy();
        o.cheapest = true;
        o.treasury = 0;
        assert_eq!(build_order(&o), None);
    }

    #[test]
    fn build_order_with_a_hungry_fleet_builds_nothing() {
        let mut o = navy();
        o.hungry = true;
        assert_eq!(build_order(&o), None);
    }

    #[test]
    fn build_order_without_money_builds_nothing() {
        let mut o = navy();
        o.treasury = 1_000;
        assert_eq!(build_order(&o), None);
    }

    use crate::faction::tests::Fixture;

    fn hunt_for(f: &Fixture, havens: &[u16], raids: &[(u16, u32)]) -> Option<u16> {
        hunt(&f.outlook(), &HuntOutlook { havens, raids })
    }

    #[test]
    fn hunt_goes_to_the_nearest_known_haven() {
        assert_eq!(hunt_for(&Fixture::new(), &[2, 1], &[]), Some(1));
    }

    #[test]
    fn hunt_without_a_haven_goes_where_raids_are_reported() {
        let f = Fixture::new();
        assert_eq!(hunt_for(&f, &[], &[(1, 3), (2, 5)]), Some(2));
        assert_eq!(hunt_for(&f, &[], &[(1, 2)]), None, "too few reports");
        assert_eq!(hunt_for(&f, &[], &[]), None);
    }

    #[test]
    fn hunt_stays_within_supply_reach() {
        let f = Fixture::new();
        let mut o = f.outlook();
        o.supply_reach = 10;
        let h = HuntOutlook {
            havens: &[2],
            raids: &[(2, 9)],
        };
        assert_eq!(hunt(&o, &h), None);
    }

    #[test]
    fn hunt_never_at_war_or_invaded() {
        let f = Fixture::new();
        let h = HuntOutlook {
            havens: &[1],
            raids: &[],
        };
        let mut o = f.outlook();
        o.wars = &[(1, 0)];
        assert_eq!(hunt(&o, &h), None);
        let mut o = f.outlook();
        o.invaded = &[(0, 5)];
        assert_eq!(hunt(&o, &h), None);
    }
}
