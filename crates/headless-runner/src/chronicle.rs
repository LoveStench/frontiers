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

/// Runs the seed and prints its chronicle.
pub fn chronicle(run_args: &RunArgs, build: &BuildId) -> Result<(), String> {
    let config = run_args.config(build)?;
    let content = Content::embedded().map_err(|e| format!("{e:?}"))?;
    let mut sim = Sim::new(config, &content).map_err(|e| e.to_string())?;
    sim.set_parallel_planning(true);
    sim.step_hours(run_args.years * HOURS_PER_YEAR);
    println!("seed   {}", seed::encode(&config, build));
    println!("years  {}\n", run_args.years);
    print_headlines(&sim);
    print_decades(&sim.history().decades);
    print_beliefs(&sim);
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
        ref other => format!("{other:?}"),
    }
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
        other => format!("event {other}"),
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
