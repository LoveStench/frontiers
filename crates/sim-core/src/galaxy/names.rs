//! Generated names (§14b: names and world details are generated). Systems get
//! a two- or three-syllable name; a region is named after its capital; worlds
//! are numbered after their system, and a system's first hub is its Station.

use sim_data::galaxy::{HUB_TYPE, NameTables};

use super::Galaxy;
use super::geom;
use crate::rng::RngStream;

/// Draws before a clashing system name gets a numeral instead.
const NAME_TRIES: u32 = 16;

/// Names every system, region and world.
pub fn name_all(galaxy: &mut Galaxy, tables: &NameTables, rng: &mut RngStream) {
    let mut taken: Vec<String> = Vec::new();
    for s in 0..galaxy.systems.len() {
        let name = unique_name(tables, &taken, rng);
        taken.push(name.clone());
        galaxy.systems[s].name = name;
    }
    let mut suffixes = tables.region.clone();
    geom::shuffle(rng, &mut suffixes);
    for (r, region) in galaxy.regions.iter_mut().enumerate() {
        let capital = &galaxy.systems[usize::from(region.capital)].name;
        let suffix = suffixes
            .get(r % suffixes.len().max(1))
            .map_or("", String::as_str);
        region.name = format!("{capital} {suffix}").trim_end().to_owned();
    }
    name_worlds(galaxy);
}

fn unique_name(tables: &NameTables, taken: &[String], rng: &mut RngStream) -> String {
    let mut name = String::new();
    for _ in 0..NAME_TRIES {
        name = system_name(tables, rng);
        if !taken.contains(&name) {
            return name;
        }
    }
    let mut n = 2;
    while taken.contains(&format!("{name} {}", roman(n))) {
        n += 1;
    }
    format!("{name} {}", roman(n))
}

/// `start + end`, or `start + middle + end` one time in three, capitalised.
#[must_use]
pub fn system_name(tables: &NameTables, rng: &mut RngStream) -> String {
    let start = pick(rng, &tables.start);
    let middle = if rng.below(3) == 0 {
        pick(rng, &tables.middle)
    } else {
        String::new()
    };
    let end = pick(rng, &tables.end);
    capitalise(&format!("{start}{middle}{end}"))
}

fn pick(rng: &mut RngStream, list: &[String]) -> String {
    if list.is_empty() {
        String::new()
    } else {
        list[geom::index(rng, list.len())].clone()
    }
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn name_worlds(galaxy: &mut Galaxy) {
    let hub = galaxy.world_types.iter().position(|t| t == HUB_TYPE);
    let mut counters = vec![(0u32, false); galaxy.systems.len()];
    for w in &mut galaxy.worlds {
        let system = &galaxy.systems[usize::from(w.system)].name;
        let (count, has_station) = &mut counters[usize::from(w.system)];
        if hub == Some(usize::from(w.kind)) && !*has_station {
            *has_station = true;
            w.name = format!("{system} Station");
        } else {
            *count += 1;
            w.name = format!("{system} {}", roman(*count));
        }
    }
}

/// Roman numerals for world numbers (1..=39 covers any sensible system).
#[must_use]
pub fn roman(n: u32) -> String {
    const UNITS: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    let tens = "X".repeat(usize::try_from(n / 10).unwrap_or(0));
    format!("{tens}{}", UNITS[usize::try_from(n % 10).unwrap_or(0)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::StreamKey;

    fn tables() -> NameTables {
        NameTables {
            start: vec!["kes".into()],
            middle: vec!["a".into()],
            end: vec!["sin".into()],
            region: vec!["Reach".into()],
        }
    }

    fn rng() -> RngStream {
        RngStream::derive(
            1,
            StreamKey {
                subsystem: 99,
                index: 1,
            },
        )
    }

    #[test]
    fn roman_small_numbers() {
        assert_eq!(roman(1), "I");
        assert_eq!(roman(4), "IV");
        assert_eq!(roman(9), "IX");
        assert_eq!(roman(14), "XIV");
        assert_eq!(roman(0), "");
    }

    #[test]
    fn system_name_is_capitalised_syllables() {
        let name = system_name(&tables(), &mut rng());
        assert!(name == "Kessin" || name == "Kesasin", "{name}");
    }

    #[test]
    fn unique_name_adds_numeral_when_names_run_out() {
        let mut r = rng();
        let taken = vec!["Kessin".to_owned(), "Kesasin".to_owned()];
        let name = unique_name(&tables(), &taken, &mut r);
        assert!(name.ends_with(" II"), "{name}");
    }

    #[test]
    fn capitalise_empty_is_empty() {
        assert_eq!(capitalise(""), "");
    }
}
