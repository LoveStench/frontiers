//! All content, loaded and cross-checked. Files are routed by path under `data/`:
//! `ships/<id>.tmj`, `ship/systems.toml`, `ship/sim.toml`, `scenarios/<id>.toml`,
//! `galaxy/generation.toml`, `galaxy/world_types.toml`, `galaxy/names.csv`,
//! `economy/goods.toml`, `economy/industries.toml`, `economy/economy.toml`,
//! `factions/factions.toml`, `factions/reputation.toml`,
//! `history/history.toml`, `contracts/contracts.toml`, `crews/crews.toml`,
//! `crews/names.toml`.

mod economy_files;

use std::collections::BTreeMap;
use std::path::Path;

use crate::boarding::{self, BoardingTuning};
use crate::contracts::{self, CONTRACTS_FILE, ContractsContent};
use crate::crews::{self, CREW_NAMES_FILE, CREWS_FILE, CrewNames, CrewsContent, CrewsParts};
use crate::economy::EconomyContent;
use crate::error::{ContentError, Errors};
use crate::factions::{
    self, FACTION_TUNING_FILE, FACTIONS_FILE, FactionDef, FactionTuning, HISTORY_FILE,
    HistoryTuning,
};
use crate::fleets::{self, FLEETS_FILE, FleetsContent};
use crate::galaxy::{self, GalaxyContent, Generation, NameTables, WorldTypeDef};
use crate::reputation::{self, REPUTATION_FILE, ReputationContent};
use crate::scenario::{self, ScenarioDef};
use crate::systems::{self, SystemDef};
use crate::tiled::{self, ShipLayoutDef};
use crate::tuning::{self, ShipTuning};

const SYSTEMS_FILE: &str = "ship/systems.toml";
const TUNING_FILE: &str = "ship/sim.toml";
const BOARDING_FILE: &str = "ship/boarding.toml";
const GENERATION_FILE: &str = "galaxy/generation.toml";
const WORLD_TYPES_FILE: &str = "galaxy/world_types.toml";
const NAMES_FILE: &str = "galaxy/names.csv";

/// Every content definition the sim uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    pub ships: BTreeMap<String, ShipLayoutDef>,
    pub systems: BTreeMap<String, SystemDef>,
    pub ship_tuning: ShipTuning,
    pub boarding: BoardingTuning,
    pub scenarios: BTreeMap<String, ScenarioDef>,
    pub galaxy: GalaxyContent,
    pub economy: EconomyContent,
    pub factions: BTreeMap<String, FactionDef>,
    pub faction_tuning: FactionTuning,
    pub history: HistoryTuning,
    pub fleets: FleetsContent,
    pub reputation: ReputationContent,
    pub contracts: ContractsContent,
    pub crews: CrewsContent,
}

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_files.rs"));
}

impl Content {
    /// The content baked into this binary at build time.
    pub fn embedded() -> Result<Self, Vec<ContentError>> {
        Self::from_files(embedded::FILES.iter().map(|(p, t)| (*p, *t)))
    }

    /// Loads content files from a directory on disk (the lint uses this).
    pub fn from_dir(dir: &Path) -> Result<Self, Vec<ContentError>> {
        let files = crate::files::read_content_files(dir).map_err(|e| {
            vec![ContentError::new(
                "",
                format!("cannot read {}: {e}", dir.display()),
            )]
        })?;
        Self::from_files(files.iter().map(|(p, t)| (p.as_str(), t.as_str())))
    }

    /// Loads content from `(path under data/, text)` pairs.
    pub fn from_files<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, Vec<ContentError>> {
        let mut errors = Errors::default();
        let mut loaded = Loaded::default();
        for (path, text) in files {
            route(path, text, &mut loaded, &mut errors);
        }
        let Some((ship_tuning, boarding, fleets)) = loaded.ship_parts(&mut errors) else {
            return Err(errors.into_vec());
        };
        let Some(galaxy) = loaded.galaxy(&mut errors) else {
            return Err(errors.into_vec());
        };
        let Some(economy) = std::mem::take(&mut loaded.economy).finish(&mut errors) else {
            return Err(errors.into_vec());
        };
        let Some((factions, faction_tuning, history)) = loaded.factions_and_history(&mut errors)
        else {
            return Err(errors.into_vec());
        };
        let Some((reputation, contracts, crews)) = loaded.reputation_and_contracts(&mut errors)
        else {
            return Err(errors.into_vec());
        };
        let content = Self {
            ships: loaded.ships,
            systems: loaded.systems,
            ship_tuning,
            boarding,
            scenarios: loaded.scenarios,
            galaxy,
            economy,
            factions,
            faction_tuning,
            history,
            fleets,
            reputation,
            contracts,
            crews,
        };
        content.cross_check(&mut errors);
        errors.finish(content)
    }

    fn cross_check(&self, errors: &mut Errors) {
        for (id, ship) in &self.ships {
            for s in &ship.systems {
                if !self.systems.contains_key(&s.kind) {
                    let file = format!("ships/{id}.tmj");
                    errors.push(
                        &file,
                        format!("system `{}` has unknown kind `{}`", s.id, s.kind),
                    );
                }
            }
        }
        for (id, scenario) in &self.scenarios {
            self.check_scenario(&format!("scenarios/{id}.toml"), scenario, errors);
        }
        economy_files::check(&self.economy, &self.galaxy, errors);
        self.check_crew_values(errors);
        let scenarios: Vec<&String> = self.scenarios.keys().collect();
        let goods: Vec<&String> = self.economy.goods.keys().collect();
        fleets::check(&self.fleets, &scenarios, &goods, errors);
        for (id, f) in &self.factions {
            let what = format!("[factions.{id}]");
            reputation::check_values(
                factions::FACTIONS_FILE,
                &what,
                &f.values,
                &self.reputation,
                errors,
            );
            for good in f
                .banned
                .iter()
                .filter(|g| !self.economy.goods.contains_key(*g))
            {
                errors.push(
                    factions::FACTIONS_FILE,
                    format!("{what} bans unknown good `{good}`"),
                );
            }
        }
    }

    /// Every tag crews value must be a deed tag.
    fn check_crew_values(&self, errors: &mut Errors) {
        for tag in self.crews.values.keys() {
            if !self.reputation.tags.contains_key(tag) {
                errors.push(CREWS_FILE, format!("[values.{tag}] is not a deed tag"));
            }
        }
    }

    fn check_scenario(&self, file: &str, scenario: &ScenarioDef, errors: &mut Errors) {
        let Some(ship) = self.ships.get(&scenario.ship) else {
            errors.push(file, format!("unknown ship `{}`", scenario.ship));
            return;
        };
        for crew in &scenario.crew {
            if !ship.rooms.iter().any(|r| r.id == crew.room) {
                errors.push(
                    file,
                    format!(
                        "crew `{}` starts in unknown room `{}`",
                        crew.name, crew.room
                    ),
                );
            }
            if let Some(post) = &crew.post
                && !ship.systems.iter().any(|s| &s.id == post)
            {
                errors.push(
                    file,
                    format!("crew `{}` mans unknown system `{post}`", crew.name),
                );
            }
        }
        self.check_swaps(file, scenario, ship, errors);
        self.check_opponent(file, scenario, errors);
        check_boarding(file, scenario, ship, errors);
    }

    /// A swap must name a placed system and a known kind of the same category.
    fn check_swaps(
        &self,
        file: &str,
        scenario: &ScenarioDef,
        ship: &ShipLayoutDef,
        errors: &mut Errors,
    ) {
        for (system, kind) in &scenario.systems {
            let Some(placed) = ship.systems.iter().find(|s| &s.id == system) else {
                errors.push(file, format!("swap names unknown system `{system}`"));
                continue;
            };
            let (Some(old), Some(new)) = (self.systems.get(&placed.kind), self.systems.get(kind))
            else {
                errors.push(
                    file,
                    format!("swap for `{system}` names unknown kind `{kind}`"),
                );
                continue;
            };
            if old.category != new.category {
                errors.push(file, format!("swap for `{system}` changes its category"));
            }
        }
    }

    /// The opponent must be another scenario that has no opponent of its own.
    fn check_opponent(&self, file: &str, scenario: &ScenarioDef, errors: &mut Errors) {
        let Some(opponent) = &scenario.opponent else {
            return;
        };
        match self.scenarios.get(&opponent.scenario) {
            None => errors.push(
                file,
                format!("unknown opponent scenario `{}`", opponent.scenario),
            ),
            Some(other) if other.opponent.is_some() => {
                errors.push(
                    file,
                    format!(
                        "opponent `{}` has an opponent of its own",
                        opponent.scenario
                    ),
                );
            }
            Some(_) => {}
        }
    }
}

/// A boarding's entry and enemy rooms must exist and its enemy kinds be known.
fn check_boarding(file: &str, scenario: &ScenarioDef, ship: &ShipLayoutDef, errors: &mut Errors) {
    let Some(b) = &scenario.boarding else { return };
    let room_ok = |id: &str| ship.rooms.iter().any(|r| r.id == id);
    if !room_ok(&b.entry) {
        errors.push(
            file,
            format!("boarding entry room `{}` does not exist", b.entry),
        );
    }
    for e in &b.enemies {
        if !boarding::ENEMY_KINDS.contains(&e.kind.as_str()) {
            errors.push(file, format!("unknown enemy kind `{}`", e.kind));
        }
        if !room_ok(&e.room) {
            errors.push(
                file,
                format!("enemy `{}` starts in unknown room `{}`", e.kind, e.room),
            );
        }
    }
}

#[derive(Default)]
struct Loaded {
    ships: BTreeMap<String, ShipLayoutDef>,
    systems: BTreeMap<String, SystemDef>,
    saw_systems: bool,
    tuning: Option<ShipTuning>,
    boarding: Option<BoardingTuning>,
    scenarios: BTreeMap<String, ScenarioDef>,
    generation: Option<Generation>,
    world_types: Option<BTreeMap<String, WorldTypeDef>>,
    names: Option<NameTables>,
    economy: economy_files::EconomyParts,
    factions: Option<BTreeMap<String, FactionDef>>,
    faction_tuning: Option<FactionTuning>,
    history: Option<HistoryTuning>,
    fleets: Option<FleetsContent>,
    reputation: Option<ReputationContent>,
    contracts: Option<ContractsContent>,
    crews: Option<CrewsParts>,
    crew_names: Option<CrewNames>,
}

impl Loaded {
    /// Ship-sim and boarding tuning and the fleet classes, or an error for
    /// each missing file.
    fn ship_parts(
        &mut self,
        errors: &mut Errors,
    ) -> Option<(ShipTuning, BoardingTuning, FleetsContent)> {
        let (tuning, boarding, fleets) =
            (self.tuning.take(), self.boarding.take(), self.fleets.take());
        if !self.saw_systems {
            errors.push(SYSTEMS_FILE, "missing (ship systems are required)");
        }
        for (file, missing, what) in [
            (TUNING_FILE, tuning.is_none(), "ship-sim tuning"),
            (BOARDING_FILE, boarding.is_none(), "boarding tuning"),
            (FLEETS_FILE, fleets.is_none(), "fleets"),
        ] {
            if missing {
                errors.push(file, format!("missing ({what} is required)"));
            }
        }
        Some((tuning?, boarding?, fleets?))
    }

    /// The faction definitions and tuning and the history tuning, or an
    /// error for each missing file.
    fn factions_and_history(
        &mut self,
        errors: &mut Errors,
    ) -> Option<(BTreeMap<String, FactionDef>, FactionTuning, HistoryTuning)> {
        let factions = self.factions.take();
        let tuning = self.faction_tuning.take();
        let history = self.history.take();
        for (file, missing) in [
            (FACTIONS_FILE, factions.is_none()),
            (FACTION_TUNING_FILE, tuning.is_none()),
            (HISTORY_FILE, history.is_none()),
        ] {
            if missing {
                errors.push(file, "missing (factions and history need it)");
            }
        }
        Some((factions?, tuning?, history?))
    }

    /// The reputation and contracts content, or an error for each missing
    /// file.
    fn reputation_and_contracts(
        &mut self,
        errors: &mut Errors,
    ) -> Option<(ReputationContent, ContractsContent, CrewsContent)> {
        let (r, c) = (self.reputation.take(), self.contracts.take());
        let (crews, names) = (self.crews.take(), self.crew_names.take());
        for (file, missing) in [
            (REPUTATION_FILE, r.is_none()),
            (CONTRACTS_FILE, c.is_none()),
            (CREWS_FILE, crews.is_none()),
            (CREW_NAMES_FILE, names.is_none()),
        ] {
            if missing {
                errors.push(file, "missing (reputation, contracts and crews need it)");
            }
        }
        Some((r?, c?, crews?.with_names(names?)))
    }

    fn galaxy(&mut self, errors: &mut Errors) -> Option<GalaxyContent> {
        let generation = self.generation.take();
        let world_types = self.world_types.take();
        let names = self.names.take();
        for (file, missing) in [
            (GENERATION_FILE, generation.is_none()),
            (WORLD_TYPES_FILE, world_types.is_none()),
            (NAMES_FILE, names.is_none()),
        ] {
            if missing {
                errors.push(file, "missing (galaxy generation needs it)");
            }
        }
        Some(GalaxyContent {
            generation: generation?,
            world_types: world_types?,
            names: names?,
        })
    }
}

/// Routes the faction, fleet, reputation, contract and history files;
/// false if `path` is none of them.
fn route_galaxy_rules(path: &str, text: &str, loaded: &mut Loaded, errors: &mut Errors) -> bool {
    if path == FACTIONS_FILE {
        loaded.factions = Some(factions::parse_factions(path, text, errors));
    } else if path == FLEETS_FILE {
        loaded.fleets = fleets::parse(path, text, errors);
    } else if path == FACTION_TUNING_FILE {
        loaded.faction_tuning = factions::parse_tuning(path, text, errors);
    } else if path == REPUTATION_FILE {
        loaded.reputation = reputation::parse(path, text, errors);
    } else if path == CONTRACTS_FILE {
        loaded.contracts = contracts::parse(path, text, errors);
    } else if path == CREWS_FILE {
        loaded.crews = crews::parse(path, text, errors);
    } else if path == CREW_NAMES_FILE {
        loaded.crew_names = crews::parse_names(path, text, errors);
    } else if path == HISTORY_FILE {
        loaded.history = factions::parse_history(path, text, errors);
    } else {
        return false;
    }
    true
}

fn route(path: &str, text: &str, loaded: &mut Loaded, errors: &mut Errors) {
    if loaded.economy.route(path, text, errors) || route_galaxy_rules(path, text, loaded, errors) {
        return;
    }
    if path == SYSTEMS_FILE {
        loaded.saw_systems = true;
        loaded.systems = systems::parse(path, text, errors);
    } else if path == TUNING_FILE {
        loaded.tuning = tuning::parse(path, text, errors);
    } else if path == BOARDING_FILE {
        loaded.boarding = boarding::parse(path, text, errors);
    } else if path == GENERATION_FILE {
        loaded.generation = galaxy::parse_generation(path, text, errors);
    } else if path == WORLD_TYPES_FILE {
        loaded.world_types = Some(galaxy::parse_world_types(path, text, errors));
    } else if path == NAMES_FILE {
        loaded.names = Some(galaxy::parse_names(path, text, errors));
    } else if let Some(id) = stem_in(path, "ships/", ".tmj") {
        if let Some(layout) = tiled::parse(path, id, text, errors) {
            loaded.ships.insert(id.to_owned(), layout);
        }
    } else if let Some(id) = stem_in(path, "scenarios/", ".toml") {
        if let Some(def) = scenario::parse(path, text, errors) {
            loaded.scenarios.insert(id.to_owned(), def);
        }
    } else {
        errors.push(
            path,
            "not a known content file (see docs/ship-layout-format.md and data/)",
        );
    }
}

/// `ships/skiff.tmj` with prefix `ships/` and suffix `.tmj` gives `skiff`.
fn stem_in<'a>(path: &'a str, prefix: &str, suffix: &str) -> Option<&'a str> {
    let stem = path.strip_prefix(prefix)?.strip_suffix(suffix)?;
    (!stem.is_empty() && !stem.contains('/')).then_some(stem)
}

#[cfg(test)]
mod tests;
