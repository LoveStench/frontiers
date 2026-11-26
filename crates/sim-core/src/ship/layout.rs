//! A ship's fixed structure, resolved from content into indices: rooms split
//! into zones (each one gas volume), doors and links between zones, conduits
//! between rooms, and placed systems. Stored in the ship state so saves are
//! self-contained.

use serde::{Deserialize, Serialize};
use sim_data::Content;
use sim_data::systems::SystemDef;
use sim_data::tiled::{DoorEnd, DoorKind, DoorStart, RoomDef, ShipLayoutDef};
use sim_data::tuning::ShipTuning;

/// Why a ship could not be built from content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildError(pub String);

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BuildError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub id: String,
    pub label: String,
    pub kind: String,
    /// Rectangle in tiles.
    pub rect: [f64; 4],
    pub zones: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub room: usize,
    pub volume_m3: f64,
    /// Rectangle in tiles.
    pub rect: [f64; 4],
    pub centre: (f64, f64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Door {
    pub id: String,
    pub a: usize,
    /// `None` opens to space.
    pub b: Option<usize>,
    pub airlock: bool,
    pub start_open: bool,
    pub pos: (f64, f64),
}

/// An always-open passage between two zones of the same room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneLink {
    pub a: usize,
    pub b: usize,
    pub pos: (f64, f64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conduit {
    pub id: String,
    pub from: usize,
    pub to: usize,
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct System {
    pub id: String,
    pub kind: String,
    pub def: SystemDef,
    pub room: usize,
    pub zone: usize,
    pub pos: (f64, f64),
}

/// The whole fixed structure of one ship.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub id: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub rooms: Vec<Room>,
    pub zones: Vec<Zone>,
    pub doors: Vec<Door>,
    pub links: Vec<ZoneLink>,
    pub conduits: Vec<Conduit>,
    pub systems: Vec<System>,
    pub tuning: ShipTuning,
}

impl Layout {
    /// Resolves the ship layout `ship_id` from content.
    pub fn build(content: &Content, ship_id: &str) -> Result<Self, BuildError> {
        let def = content
            .ships
            .get(ship_id)
            .ok_or_else(|| BuildError(format!("unknown ship `{ship_id}`")))?;
        let tuning = content.ship_tuning.clone();
        let (rooms, zones, links) = build_rooms(def, &tuning);
        let mut layout = Self {
            id: def.id.clone(),
            label: def.label.clone(),
            width: def.width,
            height: def.height,
            rooms,
            zones,
            doors: Vec::new(),
            links,
            conduits: Vec::new(),
            systems: Vec::new(),
            tuning,
        };
        layout.doors = build_doors(def, &layout)?;
        layout.conduits = build_conduits(def, &layout)?;
        layout.systems = build_systems(def, content, &layout)?;
        Ok(layout)
    }

    /// Index of the room with id `id`.
    pub fn room_index(&self, id: &str) -> Result<usize, BuildError> {
        self.rooms
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| BuildError(format!("unknown room `{id}`")))
    }

    /// The zone of `room` nearest to `pos`.
    #[must_use]
    pub fn nearest_zone(&self, room: usize, pos: (f64, f64)) -> usize {
        let zones = &self.rooms[room].zones;
        let mut best = zones[0];
        let mut best_d = f64::INFINITY;
        for &z in zones {
            let (cx, cy) = self.zones[z].centre;
            let d = (cx - pos.0) * (cx - pos.0) + (cy - pos.1) * (cy - pos.1);
            if d < best_d {
                best = z;
                best_d = d;
            }
        }
        best
    }
}

fn build_rooms(def: &ShipLayoutDef, tuning: &ShipTuning) -> (Vec<Room>, Vec<Zone>, Vec<ZoneLink>) {
    let mut rooms = Vec::new();
    let mut zones = Vec::new();
    let mut links = Vec::new();
    for (index, r) in def.rooms.iter().enumerate() {
        let first = zones.len();
        let slices = slice_room(r);
        for rect in &slices {
            let area_m2 =
                rect[2] * rect[3] * tuning.atmosphere.tile_size_m * tuning.atmosphere.tile_size_m;
            zones.push(Zone {
                room: index,
                volume_m3: area_m2 * tuning.atmosphere.deck_height_m,
                rect: *rect,
                centre: (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0),
            });
        }
        for z in first + 1..zones.len() {
            let pos = shared_edge_midpoint(&zones[z - 1].rect, &zones[z].rect);
            links.push(ZoneLink {
                a: z - 1,
                b: z,
                pos,
            });
        }
        rooms.push(Room {
            id: r.id.clone(),
            label: r.label.clone(),
            kind: r.kind.clone(),
            rect: [
                f64::from(r.x),
                f64::from(r.y),
                f64::from(r.w),
                f64::from(r.h),
            ],
            zones: (first..zones.len()).collect(),
        });
    }
    (rooms, zones, links)
}

/// Splits a room into `zones` equal slices along its longer side.
fn slice_room(r: &RoomDef) -> Vec<[f64; 4]> {
    let (x, y, w, h) = (
        f64::from(r.x),
        f64::from(r.y),
        f64::from(r.w),
        f64::from(r.h),
    );
    let n = f64::from(r.zones.max(1));
    (0..r.zones.max(1))
        .map(|i| {
            let i = f64::from(i);
            if w >= h {
                [x + w * i / n, y, w / n, h]
            } else {
                [x, y + h * i / n, w, h / n]
            }
        })
        .collect()
}

fn shared_edge_midpoint(a: &[f64; 4], b: &[f64; 4]) -> (f64, f64) {
    if (a[0] + a[2] - b[0]).abs() < 1e-9 {
        (b[0], a[1] + a[3] / 2.0)
    } else {
        (a[0] + a[2] / 2.0, b[1])
    }
}

fn build_doors(def: &ShipLayoutDef, layout: &Layout) -> Result<Vec<Door>, BuildError> {
    def.doors
        .iter()
        .map(|d| {
            let pos = (d.x, d.y);
            let a = layout.nearest_zone(layout.room_index(&d.a)?, pos);
            let b = match &d.b {
                DoorEnd::Room(id) => Some(layout.nearest_zone(layout.room_index(id)?, pos)),
                DoorEnd::Space => None,
            };
            Ok(Door {
                id: d.id.clone(),
                a,
                b,
                airlock: d.kind == DoorKind::Airlock,
                start_open: d.start == DoorStart::Open,
                pos,
            })
        })
        .collect()
}

fn build_conduits(def: &ShipLayoutDef, layout: &Layout) -> Result<Vec<Conduit>, BuildError> {
    def.conduits
        .iter()
        .map(|c| {
            Ok(Conduit {
                id: c.id.clone(),
                from: layout.room_index(&c.from)?,
                to: layout.room_index(&c.to)?,
                points: c.points.clone(),
            })
        })
        .collect()
}

fn build_systems(
    def: &ShipLayoutDef,
    content: &Content,
    layout: &Layout,
) -> Result<Vec<System>, BuildError> {
    def.systems
        .iter()
        .map(|s| {
            let system_def = content
                .systems
                .get(&s.kind)
                .ok_or_else(|| BuildError(format!("unknown system kind `{}`", s.kind)))?;
            let room = layout.room_index(&s.room)?;
            Ok(System {
                id: s.id.clone(),
                kind: s.kind.clone(),
                def: system_def.clone(),
                room,
                zone: layout.nearest_zone(room, (s.x, s.y)),
                pos: (s.x, s.y),
            })
        })
        .collect()
}
