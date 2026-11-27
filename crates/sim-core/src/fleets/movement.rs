//! Fleet movement: a fleet away from its station sets off along the
//! quickest route; each lane takes the trader's time times its slowest
//! ship's `speed_pct`.

use super::{FleetPlace, Military};
use crate::economy::Economy;

impl Military {
    /// One strategic hour of movement for every fleet.
    pub fn move_hour(&mut self, economy: &Economy, hour: u64) {
        for f in 0..self.fleets.len() {
            match &self.fleets[f].place {
                FleetPlace::Moving {
                    to, arrive, rest, ..
                } if hour >= *arrive => {
                    let (at, rest) = (*to, rest.clone());
                    self.fleets[f].place = FleetPlace::At { system: at };
                    self.depart(f, economy, at, rest, hour);
                }
                FleetPlace::At { system } if *system != self.fleets[f].station => {
                    let at = *system;
                    let path = economy.routes().path(at, self.fleets[f].station);
                    self.depart(f, economy, at, path, hour);
                }
                _ => {}
            }
        }
    }

    /// Sets fleet `f` off from `at` along `path` (nothing if it is empty).
    fn depart(&mut self, f: usize, economy: &Economy, at: u16, path: Vec<u16>, hour: u64) {
        let Some((&next, rest)) = path.split_first() else {
            return;
        };
        let hours = u64::from(economy.lane_hours(at, next)) * u64::from(self.slowest(f)) / 100;
        self.fleets[f].place = FleetPlace::Moving {
            from: at,
            to: next,
            depart: hour,
            arrive: hour + hours.max(1),
            rest: rest.to_vec(),
        };
    }

    /// The slowest ship's `speed_pct` in fleet `f` (100 if it has none).
    fn slowest(&self, f: usize) -> u32 {
        self.fleets[f]
            .ships
            .iter()
            .map(|s| {
                self.classes
                    .get(usize::from(s.class))
                    .map_or(100, |c| c.speed_pct)
            })
            .max()
            .unwrap_or(100)
    }
}
