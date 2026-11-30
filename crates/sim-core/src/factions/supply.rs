//! War supply (DESIGN.md §7b Merchants): a faction with the `supplier` trait
//! keeps hired freighters taking war goods to both sides of other factions'
//! wars, and banks their profits.

use sim_ai::supply::{self, Run, SupplyOutlook};
use sim_data::factions::Supplier;

use super::Faction;
use crate::economy::{Delivery, Economy};
use crate::event::EventKind;
use crate::fleets::Military;
use crate::war::Wars;

/// What the supply day reads besides the factions and the economy.
pub struct Front<'a> {
    pub wars: &'a Wars,
    pub military: &'a Military,
    pub hour: u64,
}

/// One day: profits paid in, hires that are over ended, blockades noted,
/// and at most one freighter hired by each supplier.
pub fn daily(
    factions: &mut [Faction],
    economy: &mut Economy,
    front: &Front,
    events: &mut Vec<EventKind>,
) {
    bank(factions, economy, events);
    let n = factions.len();
    let mut still = vec![0u32; n * n];
    for i in 0..economy.traders.len() {
        review(i, factions, economy, front, &mut still);
    }
    for f in 0..n {
        if let Some(s) = factions[f].traits.supplier {
            let mine = &still[f * n..(f + 1) * n];
            send(f, &s, factions, economy, front, mine);
        }
    }
}

/// Pays the faction's share of each delivery into its treasury.
fn bank(factions: &mut [Faction], economy: &mut Economy, events: &mut Vec<EventKind>) {
    for d in std::mem::take(&mut economy.deliveries) {
        let Delivery {
            by,
            to,
            good,
            qty,
            profit,
        } = d;
        if let Some(f) = factions.get_mut(usize::from(by)) {
            f.treasury = f.treasury.saturating_add(profit);
        }
        events.push(EventKind::WarGoodsDelivered { by, to, good, qty });
    }
}

/// Ends trader `i`'s hire if it has run out or its war is over; otherwise
/// counts it (in `still`, by supplier and side) and notes any blockade.
fn review(i: usize, factions: &[Faction], economy: &mut Economy, front: &Front, still: &mut [u32]) {
    let Some(hire) = economy.traders[i].hire else {
        return;
    };
    if economy.day >= hire.until_day || !supplies(factions, hire.by, hire.to, front.wars) {
        economy.release(i, front.hour);
        return;
    }
    let system = economy.world_system(usize::from(hire.yard));
    let blocked = front.wars.enemies_of(hire.to).iter().any(|&e| {
        front
            .military
            .fleets_of(e)
            .any(|x| x.system() == Some(system))
    });
    still[usize::from(hire.by) * factions.len() + usize::from(hire.to)] += 1;
    if let Some(h) = &mut economy.traders[i].hire {
        h.blocked = blocked;
    }
}

/// Whether `by` supplies `to`: `to` is at war and `by` is at peace.
fn supplies(factions: &[Faction], by: u8, to: u8, wars: &Wars) -> bool {
    let standing = |f: u8| {
        factions
            .get(usize::from(f))
            .is_some_and(|x| x.fate.fallen.is_none())
    };
    by != to
        && standing(by)
        && standing(to)
        && wars.enemies_of(by).is_empty()
        && !wars.enemies_of(to).is_empty()
}

/// Hires a freighter at supplier `f`'s hub for the side it is sending the
/// fewest to (the lower index on a tie), if it knows a run and has one free.
fn send(
    f: usize,
    s: &Supplier,
    factions: &[Faction],
    economy: &mut Economy,
    front: &Front,
    still: &[u32],
) {
    let me = u8::try_from(f).unwrap_or(u8::MAX);
    let mut sides: Vec<u8> = (0..factions.len())
        .filter_map(|o| u8::try_from(o).ok())
        .filter(|&to| supplies(factions, me, to, front.wars))
        .filter(|&to| still[usize::from(to)] < s.freighters)
        .collect();
    sides.sort_by_key(|&to| (still[usize::from(to)], to));
    let goods = front.military.war_goods();
    let run = |to: &u8| run_for(&factions[f], (factions, *to), economy, &goods).map(|r| (*to, r));
    let Some((to, run)) = sides.iter().find_map(run) else {
        return;
    };
    if let Some(i) = economy.free_freighter(factions[f].hub) {
        let until = economy.day + s.hire_days;
        economy.hire(i, (me, to), run, (until, s.share_pct));
    }
}

/// The best run to faction `to`'s yard that `supplier` knows of.
fn run_for(
    supplier: &Faction,
    (factions, to): (&[Faction], u8),
    economy: &Economy,
    goods: &[u8],
) -> Option<Run> {
    let known = &supplier.beliefs.worlds;
    let outlook = SupplyOutlook {
        known,
        goods,
        bases: economy.bases(),
        routes: economy.routes(),
        hub: supplier.hub,
        capacity: economy.freighter_capacity(),
    };
    let yard = supply::believed_yard(known, factions[usize::from(to)].hub, to)?;
    supply::best_run(&outlook, yard)
}

#[cfg(test)]
mod tests;
