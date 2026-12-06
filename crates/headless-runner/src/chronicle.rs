//! `chronicle`: runs one seed and prints its history in words: the headline
//! events in order, per-decade counts of everything else, what each faction
//! believes at the end, and the save size (DESIGN.md §4 criterion 7,
//! §16 item 6).

use sim_core::event::{Event, EventId, EventKind};
use sim_core::history::DecadeCounts;
use sim_core::sim::is_headline;
use sim_core::time::{DAYS_PER_YEAR, HOURS_PER_DAY, HOURS_PER_YEAR, TICKS_PER_HOUR};
use sim_core::{BuildId, Sim, save, seed};
use sim_data::Content;

use crate::args::RunArgs;

/// Runs the seed (with a dev-only hegemon lever, if `lever` names a
/// faction) and prints its chronicle.
pub fn chronicle(run_args: &RunArgs, lever: Option<&str>, build: &BuildId) -> Result<(), String> {
    let config = run_args.config(build)?;
    let content = Content::embedded().map_err(|e| format!("{e:?}"))?;
    let mut sim = Sim::new(config, &content).map_err(|e| e.to_string())?;
    if let Some(id) = lever {
        let lever = crate::sweep::lever_of(&content, id)?;
        sim.apply_lever(lever, &content)
            .map_err(|e| e.to_string())?;
        println!("lever  {}", crate::sweep::lever_text(id));
    }
    sim.set_parallel_planning(true);
    sim.step_hours(run_args.years * HOURS_PER_YEAR);
    println!("seed   {}", seed::encode(&config, build));
    println!("years  {}\n", run_args.years);
    print_headlines(&sim);
    print_decades(&sim.history().decades);
    print_beliefs(&sim);
    print_factions(&sim);
    print_pirates(&sim);
    print_contracts(&sim);
    print_crews(&sim, &content);
    let bytes = save::encode(&sim, build).map_err(|e| e.to_string())?.len();
    println!(
        "\nsave   {} KB ({} of {} events held in full detail)",
        bytes / 1024,
        sim.log().held(),
        sim.log().len()
    );
    Ok(())
}

fn print_headlines(sim: &Sim) {
    println!("Chronicle");
    let recent = sim.log().since(EventId(0)).iter();
    let recent = recent.filter(|e| is_headline(&e.kind));
    for e in sim.history().chronicle.iter().chain(recent) {
        println!("  {}  {}", when(e), headline(e, sim));
    }
}

/// "Year 3, day 140".
fn when(e: &Event) -> String {
    let day = e.tick.0 / (TICKS_PER_HOUR * HOURS_PER_DAY);
    format!(
        "Year {}, day {:>3}",
        day / DAYS_PER_YEAR,
        day % DAYS_PER_YEAR
    )
}

fn headline(e: &Event, sim: &Sim) -> String {
    match e.kind {
        EventKind::GalaxyGenerated { systems, .. } => {
            format!("The galaxy takes shape: {systems} systems.")
        }
        EventKind::FamineBegan { world, .. } => {
            format!(
                "Famine on {}: people are dying of hunger and thirst.",
                place(sim, world)
            )
        }
        EventKind::FamineEnded { world, days, .. } => {
            format!(
                "The famine on {} is over after {days} days.",
                place(sim, world)
            )
        }
        ref other => faction_headline(other, sim).unwrap_or_else(|| format!("{other:?}")),
    }
}

/// Headlines about factions, in words.
fn faction_headline(kind: &EventKind, sim: &Sim) -> Option<String> {
    let name = |f: u8| {
        sim.factions()
            .get(usize::from(f))
            .map_or_else(|| "independence".to_owned(), |x| x.name.clone())
    };
    Some(match *kind {
        EventKind::WorldChangedHands { world, from, to } => {
            format!(
                "{} passes from {} to {}.",
                place(sim, world),
                name(from),
                name(to)
            )
        }
        EventKind::PactSigned { a, b } => format!("{} and {} sign a pact.", name(a), name(b)),
        EventKind::PactLapsed { a, b } => {
            format!("The pact between {} and {} lapses.", name(a), name(b))
        }
        EventKind::PactBroken { by, with } => {
            format!("{} breaks its pact with {}.", name(by), name(with))
        }
        EventKind::LeaderSucceeded { .. } => return leader_headline(kind, sim),
        ref other => return war_headline(other, sim),
    })
}

/// A new leader, in words: by age, in desperate times, or overthrown.
fn leader_headline(kind: &EventKind, sim: &Sim) -> Option<String> {
    let EventKind::LeaderSucceeded {
        faction,
        archetype,
        name: n,
        desperate,
        overthrown,
    } = *kind
    else {
        return None;
    };
    let f = sim.factions().get(usize::from(faction))?;
    let who = f
        .leader_defs
        .get(usize::from(archetype))
        .and_then(|d| Some(format!("{}, {}", d.names.get(usize::from(n))?, d.archetype)))
        .unwrap_or_default();
    if overthrown {
        return Some(format!("{}'s leader is overthrown by {who}.", f.name));
    }
    let how = if desperate { " in desperate times" } else { "" };
    Some(format!("{} has a new leader{how}: {who}.", f.name))
}

/// "Elsk Prime (Elsk Verge)".
fn place(sim: &Sim, world: u16) -> String {
    let g = sim.galaxy();
    let Some(w) = g.worlds.get(usize::from(world)) else {
        return "?".into();
    };
    let region = g.systems[usize::from(w.system)]
        .region
        .and_then(|r| g.regions.get(usize::from(r)))
        .map_or("unclaimed space", |r| r.name.as_str());
    format!("{} ({region})", w.name)
}

fn print_decades(decades: &[DecadeCounts]) {
    println!("\nDecades (everything compacted)");
    for d in decades {
        let parts: Vec<String> = d
            .counts
            .iter()
            .map(|(code, n)| format!("{n} × {}", kind_name(*code)))
            .collect();
        let years = d.decade * 10;
        println!("  years {years}-{}: {}", years + 9, parts.join(", "));
    }
}

fn kind_name(code: u64) -> String {
    match code {
        36 => "galaxy generated".into(),
        37 => "player trades".into(),
        38 => "player departures".into(),
        39 => "player arrivals".into(),
        40 => "shortages began".into(),
        41 => "shortages ended".into(),
        42 => "famines began".into(),
        43 => "famines ended".into(),
        44 => "worlds changed hands".into(),
        45 => "pacts signed".into(),
        46 => "pacts renewed".into(),
        47 => "pacts lapsed".into(),
        48 => "pacts broken".into(),
        49 => "leaders succeeded".into(),
        50 => "ships commissioned".into(),
        51 => "ships lost".into(),
        52 => "wars declared".into(),
        53 => "peaces made".into(),
        54 => "battles".into(),
        55 => "pirate cells formed".into(),
        56 => "traders raided".into(),
        57 => "pirate cells gone".into(),
        58 => "hegemonies began".into(),
        59 => "hegemonies ended".into(),
        60 => "coalitions joined".into(),
        61 => "coalitions left".into(),
        62 => "favours begun".into(),
        63 => "favours failed".into(),
        _ => late_kind_name(code),
    }
}

/// As `kind_name`, for tolls, clans, fates, war supply and stops.
fn late_kind_name(code: u64) -> String {
    match code {
        64 => "tolls demanded of the player".into(),
        65 => "tolls paid".into(),
        66 => "tolls refused".into(),
        67 => "clans absorbed".into(),
        68 => "havens sacked".into(),
        69 => "pirate fights with fleets".into(),
        70 => "factions absorbed".into(),
        71 => "factions collapsed".into(),
        72 => "factions returned".into(),
        73 => "war goods deliveries".into(),
        74 => "escapes tried".into(),
        75 => "trade ships lost".into(),
        76 => "crews restarted".into(),
        77 => "contracts taken".into(),
        78 => "contracts done".into(),
        79 => "contracts failed".into(),
        80 => "stranded crews rescued".into(),
        other => format!("event {other}"),
    }
}

/// Each faction's worlds, treasury, leader and pacts now.
fn print_factions(sim: &Sim) {
    println!(
        "
Factions now"
    );
    let control = sim.control();
    let independent = control
        .iter()
        .filter(|&&c| c == sim_core::factions::INDEPENDENT)
        .count();
    for i in 0..sim.factions().len() {
        println!("{}", faction_line(sim, i));
        print_fleets(sim, u8::try_from(i).unwrap_or(u8::MAX));
    }
    println!("  independent: {independent} of {} worlds", control.len());
}

/// One faction's worlds, hegemony, treasury, leader and pacts.
fn faction_line(sim: &Sim, i: usize) -> String {
    let control = sim.control();
    let f = &sim.factions()[i];
    let held = control.iter().filter(|&&c| usize::from(c) == i).count();
    let pacts: Vec<&str> = f
        .pacts
        .iter()
        .filter_map(|p| {
            sim.factions()
                .get(usize::from(p.with))
                .map(|x| x.name.as_str())
        })
        .collect();
    let score = sim.hegemony().scores.get(i).copied().unwrap_or(0);
    let (levy, upkeep) = sim.accounts(i);
    let hegemon = if sim.hegemony().hegemon.map(|(h, _)| usize::from(h)) == Some(i) {
        " (the hegemon)"
    } else {
        ""
    };
    format!(
        "  {}: {held} worlds (peak {}), hegemony {score}%{hegemon}, {} credits (levy {levy}, upkeep {upkeep} a day), led by {}; pacts with {}",
        f.name,
        f.peak_worlds,
        f.treasury,
        f.leader.name(&f.leader_defs),
        if pacts.is_empty() {
            "no one".to_owned()
        } else {
            pacts.join(", ")
        }
    )
}

/// Headlines about wars, in words.
fn war_headline(kind: &EventKind, sim: &Sim) -> Option<String> {
    let name = |f: u8| {
        sim.factions()
            .get(usize::from(f))
            .map_or_else(|| "independence".to_owned(), |x| x.name.clone())
    };
    Some(match *kind {
        EventKind::WarDeclared { by, on } => format!("{} declares war on {}.", name(by), name(on)),
        EventKind::PeaceMade { a, b, days } => {
            format!(
                "{} and {} make peace after {days} days of war.",
                name(a),
                name(b)
            )
        }
        EventKind::BattleFought {
            system,
            a,
            b,
            lost_a,
            lost_b,
        } => {
            let at = sim
                .galaxy()
                .systems
                .get(usize::from(system))
                .map_or("?", |s| s.name.as_str());
            let s = if lost_a == 1 { "" } else { "s" };
            format!(
                "Battle at {at}: {} loses {lost_a} ship{s}, {} loses {lost_b}.",
                name(a),
                name(b)
            )
        }
        _ => return pirate_headline(kind, sim),
    })
}

/// Headlines about pirate cells forming and falling (raids are too many).
fn pirate_headline(kind: &EventKind, sim: &Sim) -> Option<String> {
    let clan = |id: u16| sim.pirates().clan_name(id).to_owned();
    let name = |f: u8| {
        sim.factions()
            .get(usize::from(f))
            .map_or_else(|| "?".to_owned(), |x| x.name.clone())
    };
    Some(match *kind {
        EventKind::PirateCellFormed { cell, haven } => {
            format!(
                "The {} clan makes its haven at {}.",
                clan(cell),
                world_name(sim, haven)
            )
        }
        EventKind::PirateCellGone { cell } => {
            format!("The {} clan loses its last ship.", clan(cell))
        }
        EventKind::ClanAbsorbed { winner, loser } => format!(
            "The {} clan beats the {} clan and takes in its ships.",
            clan(winner),
            clan(loser)
        ),
        EventKind::ClanScattered {
            cell,
            faction,
            haven,
        } => format!(
            "{} sacks the {} clan's haven; the survivors settle at {}.",
            name(faction),
            clan(cell),
            world_name(sim, haven)
        ),
        _ => return fate_headline(kind, sim),
    })
}

/// Headlines about factions beaten and back, then hegemony's.
fn fate_headline(kind: &EventKind, sim: &Sim) -> Option<String> {
    let name = |f: u8| {
        sim.factions()
            .get(usize::from(f))
            .map_or_else(|| "?".to_owned(), |x| x.name.clone())
    };
    Some(match *kind {
        EventKind::FactionAbsorbed { faction, by, .. } => format!(
            "{} is beaten; its survivors join {}.",
            name(faction),
            name(by)
        ),
        EventKind::FactionCollapsed { faction, .. } => {
            format!("{} is beaten; its survivors turn pirate.", name(faction))
        }
        EventKind::FactionReturned { faction, world } => format!(
            "{} is back, holding {}.",
            name(faction),
            world_name(sim, world)
        ),
        _ => return hegemony_headline(kind, sim),
    })
}

/// Headlines about hegemony and coalitions.
fn hegemony_headline(kind: &EventKind, sim: &Sim) -> Option<String> {
    let name = |f: u8| {
        sim.factions()
            .get(usize::from(f))
            .map_or_else(|| "?".to_owned(), |x| x.name.clone())
    };
    Some(match *kind {
        EventKind::HegemonyBegan { faction, score } => format!(
            "{} becomes the galaxy's hegemon, with {score}% of its power.",
            name(faction)
        ),
        EventKind::HegemonyEnded { faction, days } => format!(
            "{}'s hegemony ends after {:.1} years.",
            name(faction),
            f64::from(days) / 365.0
        ),
        EventKind::FavoursBegan { faction } => format!(
            "{} pays to hold the loyalty of its far worlds.",
            name(faction)
        ),
        EventKind::FavoursFailed { faction, spent } => format!(
            "{} can no longer buy its far worlds' loyalty ({spent} credits spent).",
            name(faction)
        ),
        EventKind::CoalitionJoined { member, against } => format!(
            "{} joins the coalition against {}.",
            name(member),
            name(against)
        ),
        EventKind::CoalitionLeft {
            member,
            against,
            days,
        } => format!(
            "{} leaves the coalition against {} after {:.1} years.",
            name(member),
            name(against),
            f64::from(days) / 365.0
        ),
        _ => return None,
    })
}

/// A world's name, with its system ("?" if unknown).
fn world_name(sim: &Sim, world: u16) -> String {
    let g = sim.galaxy();
    g.worlds.get(usize::from(world)).map_or_else(
        || "?".to_owned(),
        |w| format!("{} ({})", w.name, g.systems[usize::from(w.system)].name),
    )
}

/// Each pirate cell: its haven, where it lies in wait, ships and purse.
fn print_pirates(sim: &Sim) {
    let p = sim.pirates();
    println!("\nPirates ({} ships):", p.ships());
    for c in &p.cells {
        println!(
            "  {} clan ({}): haven {}, waiting at {}, {} ships, {} credits",
            p.clan_name(c.id),
            p.tuning
                .tempers
                .get(usize::from(c.temper))
                .map_or("", |t| t.id.as_str()),
            world_name(sim, c.haven),
            sim.galaxy().systems[usize::from(c.system)].name,
            c.size(),
            c.credits
        );
    }
}

/// Contracts over the whole run, by kind, and what is on the boards now.
fn print_contracts(sim: &Sim) {
    let c = &sim.economy().contracts;
    let s = &c.stats;
    println!("\nContracts (posted / taken / done / failed / lapsed):");
    for (k, name) in ["delivery", "scouting", "rescue", "smuggling"]
        .iter()
        .enumerate()
    {
        println!(
            "  {name:<10} {} / {} / {} / {} / {}",
            s.posted[k], s.taken[k], s.done[k], s.failed[k], s.lapsed[k]
        );
    }
    let taken = c.list.iter().filter(|x| x.taker.is_some()).count();
    println!(
        "  paid {} credits; {} smugglers caught; {} crews stranded, {} rescued; {} on the boards now ({taken} taken)",
        s.paid,
        s.caught,
        s.stranded,
        s.rescued,
        c.list.len()
    );
}

/// Crews' records and opinions of ships met (§5c, Draft 75): the totals,
/// how opinions are spread, the player's crew and the busiest crews.
fn print_crews(sim: &Sim, content: &Content) {
    use sim_core::crews::{Count, CrewRecord};
    let c = &sim.economy().crews;
    let t = c.tier_counts();
    println!(
        "
Crews: {} records ({} living); {} died; {} deeds witnessed; {} pairs gossiped",
        c.records.len(),
        c.living(),
        c.stats.died,
        c.stats.witnessed,
        c.stats.gossip
    );
    println!(
        "  opinions of ships met, Anathema to Kin: {}",
        t.map(|n| n.to_string()).join(" / ")
    );
    let player = sim.economy().player.map(|p| sim.economy().traders[p].crew);
    if let Some(r) = player.and_then(|p| c.get(p)) {
        println!("  player: {}", crew_line(r, sim, content));
    }
    let mut busiest: Vec<&CrewRecord> = c.records.iter().collect();
    busiest.sort_by_key(|r| std::cmp::Reverse((r.count(Count::ContractsDone), r.crew)));
    for r in busiest.iter().take(5) {
        println!("  {}", crew_line(r, sim, content));
    }
}

/// One crew's record in words.
fn crew_line(r: &sim_core::crews::CrewRecord, sim: &Sim, content: &Content) -> String {
    use sim_core::crews::{Count, Fate};
    let (name, ship) = r.names(&content.crews.names);
    let fate = match r.fate {
        Fate::Active => "flying".to_owned(),
        Fate::Lost { day, .. } => format!("lost on day {day}"),
        Fate::Dead { day, .. } => format!("dead on day {day}"),
    };
    format!(
        "{name} ({ship}), since day {}: contracts {} done / {} failed, tolls {} paid / {} refused, {} escapes, rescued {} / was rescued {}, knows {} ships; {fate}",
        r.founded,
        r.count(Count::ContractsDone),
        r.count(Count::ContractsFailed),
        r.count(Count::TollsPaid),
        r.count(Count::TollsRefused),
        r.count(Count::Escapes),
        r.count(Count::RescuesGiven),
        r.count(Count::RescuesReceived),
        sim.economy().crews.met_of((r.slot, r.crew)).len()
    )
}

/// One line per fleet of faction `owner`: its ships and where it stands.
fn print_fleets(sim: &Sim, owner: u8) {
    let m = sim.military();
    for fleet in m.fleets_of(owner) {
        let ships: Vec<&str> = fleet
            .ships
            .iter()
            .map(|s| m.classes[usize::from(s.class)].name.as_str())
            .collect();
        let at = fleet.system().map_or_else(
            || "under way".to_owned(),
            |s| sim.galaxy().systems[usize::from(s)].name.clone(),
        );
        let strength = fleet.strength(&m.classes);
        println!(
            "    fleet {}: {} (strength {strength}), at {at}",
            fleet.id,
            ships.join(", ")
        );
    }
    let building = m.yards.iter().filter(|y| y.owner == owner).count();
    if building > 0 {
        println!("    {building} ships being built");
    }
}

fn print_beliefs(sim: &Sim) {
    println!("\nWhat each faction believes now");
    let today = sim.economy().day;
    let worlds = sim.galaxy().worlds.len();
    for f in sim.factions() {
        let mut ages: Vec<u32> = (0..worlds)
            .filter_map(|w| f.beliefs.age(u16::try_from(w).ok()?, today))
            .collect();
        ages.sort_unstable();
        let median = ages.get(ages.len() / 2).copied().unwrap_or(0);
        println!(
            "  {}: knows {} of {worlds} worlds, median age {median} days, {} news items heard",
            f.name,
            ages.len(),
            f.beliefs.heard.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::kind_name;

    #[test]
    fn kind_name_every_compacted_code_is_named() {
        for code in 36..=80 {
            assert!(!kind_name(code).starts_with("event "), "code {code}");
        }
    }

    #[test]
    fn kind_name_stop_codes_are_named() {
        assert_eq!(kind_name(74), "escapes tried");
        assert_eq!(kind_name(75), "trade ships lost");
        assert_eq!(kind_name(76), "crews restarted");
    }

    #[test]
    fn kind_name_unknown_code_shows_the_number() {
        assert_eq!(kind_name(999), "event 999");
    }
}
