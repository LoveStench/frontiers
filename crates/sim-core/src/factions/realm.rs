//! Territory and money (DESIGN.md §7b territory): each world holds every
//! faction's influence (`WorldEconomy::influence`, public), together never
//! above `influence.max`; a faction at `influence.control` or more controls
//! it (control is over half of max, so one faction at most). Controlled
//! worlds pay a daily levy scaled by how well their needs are met; each
//! held world costs upkeep, more the farther it is from the faction's hub.

use sim_data::factions::FactionTuning;

use super::Faction;
use crate::economy::Economy;
use crate::galaxy::Galaxy;

/// The controller of a world no faction controls.
pub const INDEPENDENT: u8 = u8::MAX;

/// Who controls a world with these influences (`INDEPENDENT` if no one).
#[must_use]
pub fn controller(influence: &[u16], t: &FactionTuning) -> u8 {
    influence
        .iter()
        .position(|&i| u32::from(i) >= t.influence.control)
        .and_then(|f| u8::try_from(f).ok())
        .unwrap_or(INDEPENDENT)
}

/// Who controls the world now that `before` did: whoever reaches
/// `control`, else `before` while it still has `keep`, else no one.
#[must_use]
pub fn ruler_after(influence: &[u16], before: u8, t: &FactionTuning) -> u8 {
    let taker = controller(influence, t);
    if taker != INDEPENDENT {
        return taker;
    }
    let kept = influence
        .get(usize::from(before))
        .is_some_and(|&i| u32::from(i) >= t.influence.keep);
    if kept { before } else { INDEPENDENT }
}

/// Gives every world a zero influence per faction, then each faction
/// `home_start` on its home region's worlds.
pub fn claim_homes(
    galaxy: &Galaxy,
    economy: &mut Economy,
    factions: &[Faction],
    t: &FactionTuning,
) {
    let start = u16::try_from(t.influence.home_start).unwrap_or(u16::MAX);
    for (w, world) in galaxy.worlds.iter().enumerate() {
        let region = galaxy.systems[usize::from(world.system)].region;
        let inf = &mut economy.worlds[w].influence;
        *inf = vec![0; factions.len()];
        for (f, faction) in factions.iter().enumerate() {
            if region == Some(faction.region) {
                inf[f] = start;
            }
        }
    }
}

/// The faction whose home region each world is in (`INDEPENDENT` if none).
#[must_use]
pub fn cores(galaxy: &Galaxy, factions: &[Faction]) -> Vec<u8> {
    galaxy
        .worlds
        .iter()
        .map(|w| {
            let region = galaxy.systems[usize::from(w.system)].region;
            factions
                .iter()
                .position(|f| Some(f.region) == region)
                .and_then(|f| u8::try_from(f).ok())
                .unwrap_or(INDEPENDENT)
        })
        .collect()
}

/// Adds up to `gain` influence for faction `f`: first out of the world's
/// independence (what `max` leaves), then out of the others in proportion
/// to what they hold. Returns what was added.
pub fn add(influence: &mut [u16], f: usize, gain: u32, max: u32) -> u32 {
    let total: u32 = influence.iter().map(|&i| u32::from(i)).sum();
    let from_free = gain.min(max.saturating_sub(total));
    let need = u64::from(gain - from_free);
    let others = u64::from(total - u32::from(influence[f]));
    let mut taken = 0;
    if need > 0 && others > 0 {
        for (g, i) in influence.iter_mut().enumerate() {
            if g == f {
                continue;
            }
            let cut = (need * u64::from(*i) / others).min(u64::from(*i));
            *i -= u16::try_from(cut).unwrap_or(*i);
            taken += u32::try_from(cut).unwrap_or(0);
        }
    }
    let added = from_free + taken;
    let now = u32::from(influence[f]) + added;
    influence[f] = u16::try_from(now.min(max)).unwrap_or(u16::MAX);
    added
}

/// One week: influence fades on worlds a faction does not control and
/// settles toward `settle_to` on the world's `ruler` (out of independence
/// only).
pub fn weekly_drift(influence: &mut [u16], ruler: u8, t: &FactionTuning) {
    for f in 0..influence.len() {
        if u8::try_from(f).ok() == Some(ruler) {
            let total: u32 = influence.iter().map(|&i| u32::from(i)).sum();
            let room = t.influence.max.saturating_sub(total);
            let want = t
                .influence
                .settle_to
                .saturating_sub(u32::from(influence[f]));
            let step = t.influence.settle_per_week.min(want).min(room);
            influence[f] += u16::try_from(step).unwrap_or(0);
        } else {
            let fade = u16::try_from(t.influence.fade_per_week).unwrap_or(u16::MAX);
            influence[f] = influence[f].saturating_sub(fade);
        }
    }
}

/// Daily upkeep of world `w` for a faction whose hub is in `hub`.
#[must_use]
pub fn world_upkeep(economy: &Economy, w: usize, hub: u16, t: &FactionTuning) -> u64 {
    t.world_upkeep(economy.routes().hours(hub, economy.world_systems()[w]))
}

/// Unrest in a faction that cannot pay its upkeep: the held world that
/// costs it most for what it pays (never one in its hub system or its home
/// region, `cores`; the lowest index on a tie) loses `unrest_per_week`.
/// Heartlands hold: only conquests and expansions are shed.
pub fn unrest(
    economy: &mut Economy,
    (control, cores): (&[u8], &[u8]),
    (f, hub): (u8, u16),
    t: &FactionTuning,
) {
    let loss = |w: usize| {
        let world = &economy.worlds[w];
        let cost = i64::try_from(world_upkeep(economy, w, hub, t)).unwrap_or(i64::MAX);
        cost - i64::try_from(t.levy(world.people, world.met_pct)).unwrap_or(0)
    };
    let worst = (0..control.len())
        .filter(|&w| control[w] == f && cores[w] != f && economy.world_systems()[w] != hub)
        .max_by_key(|&w| (loss(w), std::cmp::Reverse(w)));
    if let Some(w) = worst {
        let fall = u16::try_from(t.treasury.unrest_per_week).unwrap_or(u16::MAX);
        let inf = &mut economy.worlds[w].influence[usize::from(f)];
        *inf = inf.saturating_sub(fall);
    }
}

/// The worlds faction `f` holds outside its hub system and its home region
/// (`cores`): those unrest and strife can shed.
#[must_use]
pub fn far_worlds(
    economy: &Economy,
    (control, cores): (&[u8], &[u8]),
    (f, hub): (u8, u16),
) -> Vec<usize> {
    (0..control.len())
        .filter(|&w| control[w] == f && cores[w] != f && economy.world_systems()[w] != hub)
        .collect()
}

/// Internal strife in the hegemon (§8.1 slow decay): every world faction
/// `f` holds outside its hub system and its home region (`cores`) loses
/// `loss` influence. A world that falls below `keep` secedes: `f`'s
/// influence there goes to 0. Returns the worlds that seceded. Heartlands
/// hold.
pub fn strife(
    economy: &mut Economy,
    (control, cores): (&[u8], &[u8]),
    (f, hub): (u8, u16),
    (loss, t): (u32, &FactionTuning),
) -> Vec<u16> {
    let fall = u16::try_from(loss).unwrap_or(u16::MAX);
    let mut seceded = Vec::new();
    for w in far_worlds(economy, (control, cores), (f, hub)) {
        let inf = &mut economy.worlds[w].influence[usize::from(f)];
        *inf = inf.saturating_sub(fall);
        if u32::from(*inf) < t.influence.keep {
            *inf = 0;
            seceded.extend(u16::try_from(w).ok());
        }
    }
    seceded
}

/// People on the worlds faction `f` holds.
#[must_use]
pub fn people(economy: &Economy, control: &[u8], f: u8) -> u64 {
    let held = economy.worlds.iter().zip(control);
    held.filter(|(_, c)| **c == f).map(|(w, _)| w.people).sum()
}

/// A day's levy from the worlds faction `f` (hub in `hub`) holds, and the
/// day's upkeep.
#[must_use]
pub fn day_accounts(
    economy: &Economy,
    control: &[u8],
    (f, hub): (u8, u16),
    t: &FactionTuning,
) -> (u64, u64) {
    let mut levy = 0;
    let mut upkeep = 0;
    for (w, world) in economy.worlds.iter().enumerate() {
        if control[w] == f {
            levy += t.levy(world.people, world.met_pct);
            upkeep += world_upkeep(economy, w, hub, t);
        }
    }
    (levy, upkeep)
}

#[cfg(test)]
mod tests {
    use sim_data::Content;

    use super::*;

    fn tuning() -> FactionTuning {
        Content::embedded()
            .unwrap_or_else(|e| panic!("{e:?}"))
            .faction_tuning
    }

    #[test]
    fn controller_is_whoever_reaches_control() {
        let t = tuning();
        assert_eq!(controller(&[100, 650, 0], &t), 1);
        assert_eq!(controller(&[500, 400, 0], &t), INDEPENDENT);
        assert_eq!(controller(&[], &t), INDEPENDENT);
    }

    #[test]
    fn ruler_after_keeps_a_ruler_above_keep_until_someone_takes_over() {
        let t = tuning();
        let keep = u16::try_from(t.influence.keep).unwrap_or(0);
        assert_eq!(ruler_after(&[keep, 300], 0, &t), 0);
        assert_eq!(ruler_after(&[keep - 1, 300], 0, &t), INDEPENDENT);
        assert_eq!(ruler_after(&[keep, 0], INDEPENDENT, &t), INDEPENDENT);
        assert_eq!(ruler_after(&[300, 650], 0, &t), 1);
    }

    #[test]
    fn add_takes_from_independence_first() {
        let mut inf = [100, 200];
        assert_eq!(add(&mut inf, 0, 300, 1000), 300);
        assert_eq!(inf, [400, 200]);
    }

    #[test]
    fn add_then_takes_from_rivals_in_proportion() {
        let mut inf = [0, 600, 300];
        assert_eq!(add(&mut inf, 0, 400, 1000), 400);
        assert_eq!(inf, [400, 400, 200]);
    }

    #[test]
    fn add_never_exceeds_max_or_takes_more_than_rivals_have() {
        let mut inf = [900, 100];
        let added = add(&mut inf, 0, 500, 1000);
        assert_eq!(added, 100);
        assert_eq!(inf, [1000, 0]);
    }

    #[test]
    fn weekly_drift_fades_rivals_and_settles_the_ruler() {
        let t = tuning();
        let mut inf = [700, 100];
        weekly_drift(&mut inf, 0, &t);
        let fade = u16::try_from(t.influence.fade_per_week).unwrap_or(0);
        let settle = u16::try_from(t.influence.settle_per_week).unwrap_or(0);
        assert_eq!(inf, [700 + settle, 100 - fade]);
    }

    #[test]
    fn weekly_drift_never_settles_past_settle_to() {
        let t = tuning();
        let top = u16::try_from(t.influence.settle_to).unwrap_or(0);
        let mut inf = [top, 0];
        weekly_drift(&mut inf, 0, &t);
        assert_eq!(inf[0], top);
    }

    #[test]
    fn unrest_wears_down_only_the_costliest_world_away_from_the_hub() {
        let t = tuning();
        let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let g = crate::galaxy::Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
        let mut e = Economy::new(&g, &c, 1);
        for w in &mut e.worlds {
            w.influence = vec![0];
        }
        // Worlds of the same people: the farthest from the hub costs most
        // and goes first; a world in the hub system never does.
        let sys = e.world_systems().to_vec();
        let hub = sys[0];
        let hours = |w: usize| e.routes().hours(hub, sys[w]);
        let far = (1..sys.len())
            .filter(|&w| sys[w] != hub)
            .max_by_key(|&w| hours(w))
            .unwrap_or(1);
        let mid = (1..sys.len())
            .find(|&w| w != far && sys[w] != hub && hours(w) < hours(far))
            .unwrap_or(2);
        for w in [0, far, mid] {
            e.worlds[w].influence = vec![700];
            e.worlds[w].people = 1_000_000;
        }
        let control: Vec<u8> = e
            .worlds
            .iter()
            .map(|w| controller(&w.influence, &t))
            .collect();
        let no_home = vec![INDEPENDENT; sys.len()];
        unrest(&mut e, (&control, &no_home), (0, hub), &t);
        let fall = u16::try_from(t.treasury.unrest_per_week).unwrap_or(0);
        assert_eq!(e.worlds[far].influence[0], 700 - fall);
        assert_eq!(e.worlds[mid].influence[0], 700);
        assert_eq!(e.worlds[0].influence[0], 700);
    }

    /// Seed 1 with faction 0 holding world 0 (its hub), a far world and a
    /// home-region world at 700: `(economy, control, cores, far, home)`.
    fn strife_fixture() -> (Economy, Vec<u8>, Vec<u8>, usize, usize) {
        let t = tuning();
        let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let g = crate::galaxy::Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
        let mut e = Economy::new(&g, &c, 1);
        for w in &mut e.worlds {
            w.influence = vec![0];
        }
        let sys = e.world_systems().to_vec();
        let mut outside = (1..sys.len()).filter(|&w| sys[w] != sys[0]);
        let far = outside.next().unwrap_or(1);
        let home = outside.next().unwrap_or(2);
        for w in [0, far, home] {
            e.worlds[w].influence = vec![700];
        }
        let control = e
            .worlds
            .iter()
            .map(|w| controller(&w.influence, &t))
            .collect();
        let mut cores = vec![INDEPENDENT; sys.len()];
        cores[home] = 0;
        (e, control, cores, far, home)
    }

    #[test]
    fn strife_wears_down_every_far_world_but_not_heartlands() {
        let (mut e, control, cores, far, home) = strife_fixture();
        let hub = e.world_systems()[0];
        let gone = strife(&mut e, (&control, &cores), (0, hub), (40, &tuning()));
        assert!(gone.is_empty());
        assert_eq!(e.worlds[far].influence[0], 660);
        assert_eq!(e.worlds[home].influence[0], 700, "home region holds");
        assert_eq!(e.worlds[0].influence[0], 700, "hub system holds");
    }

    #[test]
    fn strife_zero_changes_nothing() {
        let (mut e, control, cores, far, _) = strife_fixture();
        let hub = e.world_systems()[0];
        strife(&mut e, (&control, &cores), (0, hub), (0, &tuning()));
        assert_eq!(e.worlds[far].influence[0], 700);
    }

    #[test]
    fn strife_beyond_a_world_influence_stops_at_zero() {
        let (mut e, control, cores, far, _) = strife_fixture();
        let hub = e.world_systems()[0];
        strife(&mut e, (&control, &cores), (0, hub), (u32::MAX, &tuning()));
        assert_eq!(e.worlds[far].influence[0], 0);
    }

    #[test]
    fn strife_below_keep_secedes_to_zero() {
        let t = tuning();
        let (mut e, control, cores, far, home) = strife_fixture();
        let hub = e.world_systems()[0];
        let loss = 700 - t.influence.keep + 1;
        let gone = strife(&mut e, (&control, &cores), (0, hub), (loss, &t));
        assert_eq!(gone, vec![u16::try_from(far).unwrap_or(0)]);
        assert_eq!(e.worlds[far].influence[0], 0);
        assert_eq!(e.worlds[home].influence[0], 700);
    }

    #[test]
    fn strife_down_to_exactly_keep_does_not_secede() {
        let t = tuning();
        let (mut e, control, cores, far, _) = strife_fixture();
        let hub = e.world_systems()[0];
        let gone = strife(
            &mut e,
            (&control, &cores),
            (0, hub),
            (700 - t.influence.keep, &t),
        );
        assert!(gone.is_empty());
        assert_eq!(u32::from(e.worlds[far].influence[0]), t.influence.keep);
    }

    #[test]
    fn unrest_never_wears_down_a_home_region_world() {
        let t = tuning();
        let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let g = crate::galaxy::Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
        let mut e = Economy::new(&g, &c, 1);
        for w in &mut e.worlds {
            w.influence = vec![0];
        }
        // The farthest world costs most but is in the faction's home
        // region, so the nearer one goes instead.
        let sys = e.world_systems().to_vec();
        let hub = sys[0];
        let hours = |w: usize| e.routes().hours(hub, sys[w]);
        let far = (1..sys.len())
            .filter(|&w| sys[w] != hub)
            .max_by_key(|&w| hours(w))
            .unwrap_or(1);
        let mid = (1..sys.len())
            .find(|&w| w != far && sys[w] != hub && hours(w) < hours(far))
            .unwrap_or(2);
        for w in [far, mid] {
            e.worlds[w].influence = vec![700];
            e.worlds[w].people = 1_000_000;
        }
        let control: Vec<u8> = e
            .worlds
            .iter()
            .map(|w| controller(&w.influence, &t))
            .collect();
        let mut home = vec![INDEPENDENT; sys.len()];
        home[far] = 0;
        unrest(&mut e, (&control, &home), (0, hub), &t);
        let fall = u16::try_from(t.treasury.unrest_per_week).unwrap_or(0);
        assert_eq!(e.worlds[far].influence[0], 700);
        assert_eq!(e.worlds[mid].influence[0], 700 - fall);
    }

    #[test]
    fn unrest_with_only_home_worlds_wears_down_nothing() {
        let t = tuning();
        let c = Content::embedded().unwrap_or_else(|e| panic!("{e:?}"));
        let g = crate::galaxy::Galaxy::generate(&crate::GenConfig::with_seed(1), &c);
        let mut e = Economy::new(&g, &c, 1);
        for w in &mut e.worlds {
            w.influence = vec![700];
        }
        let control: Vec<u8> = e
            .worlds
            .iter()
            .map(|w| controller(&w.influence, &t))
            .collect();
        let home = vec![0; control.len()];
        let hub = e.world_systems()[0];
        unrest(&mut e, (&control, &home), (0, hub), &t);
        assert!(e.worlds.iter().all(|w| w.influence[0] == 700));
    }
}
