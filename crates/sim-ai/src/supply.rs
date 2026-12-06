//! War supply (DESIGN.md §7b Merchants): a supplier sends hired freighters
//! with the goods of war to both sides of other factions' wars. It chooses
//! from its beliefs only: what each yard wanted and what each market had to
//! spare when it was last seen.

use sim_beliefs::observe::Sighting;
use sim_beliefs::routes::{NO_ROUTE, Routes};

/// Loading, unloading and waiting on a run, in hours, so that short hops
/// are not valued as free.
const TURN_HOURS: u64 = 24;

/// What a supplier decides from.
pub struct SupplyOutlook<'a> {
    /// Its newest sighting of each world.
    pub known: &'a [Option<Sighting>],
    /// The goods ships are built from (public shipbuilding rules).
    pub goods: &'a [u8],
    pub bases: &'a [u32],
    pub routes: &'a Routes,
    /// Where its freighters set out from.
    pub hub: u16,
    /// Most units one freighter carries.
    pub capacity: u32,
}

/// One run: buy `good` at `source` and sell it at `yard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub good: u8,
    pub source: u16,
    pub yard: u16,
}

/// Where faction `f` builds its ships, as last seen: the most populous
/// world it led in its hub system (where its hub is is public).
#[must_use]
pub fn believed_yard(known: &[Option<Sighting>], hub: u16, f: u8) -> Option<u16> {
    known
        .iter()
        .flatten()
        .filter(|s| s.system == hub && leads(s, f))
        .max_by_key(|s| (s.people, std::cmp::Reverse(s.world)))
        .map(|s| s.world)
}

/// Whether faction `f` had the most influence on the sighted world.
fn leads(s: &Sighting, f: u8) -> bool {
    let of = |x: usize| s.influence.get(x).copied().unwrap_or(0);
    let mine = of(usize::from(f));
    mine > 0 && (0..s.influence.len()).all(|x| of(x) <= mine)
}

/// The run to `yard` worth the most per hour, if any is known.
#[must_use]
pub fn best_run(o: &SupplyOutlook, yard: u16) -> Option<Run> {
    let at = o.known.get(usize::from(yard))?.as_ref()?;
    let mut best: Option<(u64, Run)> = None;
    for &good in o.goods {
        let g = usize::from(good);
        let wants = short_by(at, g).min(o.capacity);
        for from in o.known.iter().flatten().filter(|s| s.world != yard) {
            let units = wants.min(spare(from, g));
            let Some(worth) = worth(o, (from.system, at.system), units, g) else {
                continue;
            };
            if best.is_none_or(|(b, _)| worth > b) {
                let run = Run {
                    good,
                    source: from.world,
                    yard,
                };
                best = Some((worth, run));
            }
        }
    }
    best.map(|(_, run)| run)
}

fn short_by(s: &Sighting, g: usize) -> u32 {
    let wants = s.target.get(g).copied().unwrap_or(0);
    wants.saturating_sub(s.stock.get(g).copied().unwrap_or(0))
}

fn spare(s: &Sighting, g: usize) -> u32 {
    let has = s.stock.get(g).copied().unwrap_or(0);
    has.saturating_sub(s.target.get(g).copied().unwrap_or(0))
}

/// What `units` are worth per 1000 hours of the run, if it is possible.
fn worth(o: &SupplyOutlook, (from, to): (u16, u16), units: u32, g: usize) -> Option<u64> {
    let (out, on) = (o.routes.hours(o.hub, from), o.routes.hours(from, to));
    if units == 0 || out == NO_ROUTE || on == NO_ROUTE {
        return None;
    }
    let value = u64::from(units) * u64::from(o.bases.get(g).copied().unwrap_or(0));
    Some(value * 1000 / (u64::from(out) + u64::from(on) + TURN_HOURS))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(world: u16, system: u16, stock: u32, target: u32) -> Option<Sighting> {
        Some(Sighting {
            world,
            system,
            day: 0,
            stock: vec![0, stock],
            target: vec![0, target],
            needed: 0,
            people: 1000 + u64::from(world),
            short: 0,
            met_pct: 100,
            influence: vec![0, 30, 10],
            forces: vec![0; 3],
            board: [0; 4],
        })
    }

    /// Systems 0-1-2 in a line, 10 hours a lane.
    fn routes() -> Routes {
        let hours = vec![0, 10, 20, 10, 0, 10, 20, 10, 0];
        Routes::from_tables(3, hours, vec![0; 9])
    }

    fn outlook<'a>(known: &'a [Option<Sighting>], routes: &'a Routes) -> SupplyOutlook<'a> {
        SupplyOutlook {
            known,
            goods: &[1],
            bases: &[10, 100],
            routes,
            hub: 0,
            capacity: 50,
        }
    }

    #[test]
    fn believed_yard_is_the_biggest_world_it_leads_at_its_hub() {
        let known = [seen(0, 2, 0, 0), seen(1, 2, 0, 0), seen(2, 1, 0, 0), None];
        assert_eq!(believed_yard(&known, 2, 1), Some(1));
        assert_eq!(believed_yard(&known, 2, 2), None, "it does not lead there");
        assert_eq!(believed_yard(&known, 0, 1), None, "none seen");
    }

    #[test]
    fn best_run_equal_trips_takes_the_first() {
        // System 1 is on the way to system 2, so both trips take 20 hours.
        let known = [seen(0, 2, 0, 40), seen(1, 0, 90, 0), seen(2, 1, 90, 0)];
        let r = routes();
        assert_eq!(
            best_run(&outlook(&known, &r), 0),
            Some(Run {
                good: 1,
                source: 1,
                yard: 0
            })
        );
    }

    #[test]
    fn best_run_prefers_more_goods() {
        let known = [seen(0, 2, 0, 40), seen(1, 0, 5, 0), seen(2, 1, 90, 0)];
        let r = routes();
        let run = best_run(&outlook(&known, &r), 0);
        assert_eq!(run.map(|r| r.source), Some(2));
    }

    #[test]
    fn best_run_nothing_wanted_or_spare_is_none() {
        let r = routes();
        let full = [seen(0, 2, 40, 40), seen(1, 0, 90, 0)];
        assert_eq!(best_run(&outlook(&full, &r), 0), None);
        let bare = [seen(0, 2, 0, 40), seen(1, 0, 20, 20)];
        assert_eq!(best_run(&outlook(&bare, &r), 0), None);
        assert_eq!(best_run(&outlook(&[None], &r), 0), None, "yard not seen");
    }
}
