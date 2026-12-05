//! Where a clan hunts (DESIGN.md §7b physical pirates, Draft 70): the lanes
//! its packs sit on and the system it works next, from the traffic it has
//! seen and what its stays paid, not at random.

use sim_beliefs::rng::RngStream;

use super::choose_target;

/// Lanes (by the neighbour they lead to) for up to `packs` packs out of a
/// system: busiest first by `seen` (neighbour, ships seen using it), ties
/// in the order of `lanes` from a random starting point.
#[must_use]
pub fn pick_lanes(
    lanes: &[u16],
    seen: &[(u16, u32)],
    packs: usize,
    rng: &mut RngStream,
) -> Vec<u16> {
    if lanes.is_empty() || packs == 0 {
        return Vec::new();
    }
    let start = usize::try_from(rng.below(lanes.len() as u64)).unwrap_or(0);
    let mut order: Vec<(u32, usize, u16)> = lanes
        .iter()
        .enumerate()
        .map(|(k, &n)| {
            let count = seen.iter().find(|s| s.0 == n).map_or(0, |s| s.1);
            let turn = (k + lanes.len() - start) % lanes.len();
            (count, turn, n)
        })
        .collect();
    order.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    order.into_iter().take(packs).map(|o| o.2).collect()
}

/// The system a clan works next: `explore_pct` of the time (or when no stay
/// paid) new ground as `choose_target` picks it, else the ground whose stays
/// paid best a day (`paid`: system, credits a day; ties to the first).
pub fn choose_ground(
    haven: u16,
    (grounds, hated): (&[u16], &[u16]),
    paid: &[(u16, u64)],
    explore_pct: u32,
    rng: &mut RngStream,
) -> u16 {
    let best = paid
        .iter()
        .filter(|p| p.1 > 0 && grounds.contains(&p.0))
        .fold(None, |b: Option<(u16, u64)>, &p| match b {
            Some(b) if b.1 >= p.1 => Some(b),
            _ => Some(p),
        });
    let explore = rng.below(100) < u64::from(explore_pct);
    match best {
        Some((system, _)) if !explore => system,
        _ => choose_target(haven, (grounds, hated), rng),
    }
}

#[cfg(test)]
mod tests;
