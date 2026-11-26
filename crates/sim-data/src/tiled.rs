//! Ship layouts from Tiled JSON maps (`data/ships/*.tmj`, DESIGN.md §16 item 7).
//! Layer schema: docs/ship-layout-format.md. Positions are converted to tiles.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::error::Errors;

mod raw;

use raw::{RawLayer, RawMap, RawObject};

/// The direction the ship's bow points on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bow {
    North,
    East,
    South,
    West,
}

/// One cell of the tile grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    Space,
    Floor,
    Wall,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShipLayoutDef {
    pub id: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    /// Map property `bow` (default east).
    pub bow: Bow,
    /// Row-major, `width * height` cells.
    pub tiles: Vec<TileKind>,
    pub rooms: Vec<RoomDef>,
    pub doors: Vec<DoorDef>,
    pub systems: Vec<SystemPlacement>,
    pub conduits: Vec<ConduitDef>,
    pub hardpoints: Vec<HardpointDef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomDef {
    pub id: String,
    pub label: String,
    pub kind: String,
    /// Rectangle in tiles.
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// Equal slices along the longer side, each its own gas volume.
    pub zones: u32,
}

/// The far side of a door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoorEnd {
    Room(String),
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorKind {
    Door,
    Airlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorStart {
    Open,
    Closed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DoorDef {
    pub id: String,
    pub a: String,
    pub b: DoorEnd,
    pub kind: DoorKind,
    pub start: DoorStart,
    /// Centre in tiles.
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemPlacement {
    pub id: String,
    /// Key into `systems.toml`.
    pub kind: String,
    pub room: String,
    /// The hardpoint a weapon is mounted on (property `hardpoint`).
    pub hardpoint: Option<String>,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConduitDef {
    pub id: String,
    pub from: String,
    pub to: String,
    /// Polyline in tiles, for drawing.
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardpointDef {
    pub id: String,
    pub size: String,
    pub arc: String,
    pub room: String,
    pub x: f64,
    pub y: f64,
}

/// Parses and checks one layout. `id` is the file stem.
pub fn parse(file: &str, id: &str, text: &str, errors: &mut Errors) -> Option<ShipLayoutDef> {
    let map: RawMap = match serde_json::from_str(text) {
        Ok(map) => map,
        Err(e) => {
            errors.push(file, format!("not valid Tiled JSON: {e}"));
            return None;
        }
    };
    let mut ctx = Ctx {
        file,
        errors,
        ids: BTreeSet::new(),
        tile: 0.0,
    };
    let layout = build(&mut ctx, id, &map)?;
    check_references(&mut ctx, &layout);
    Some(layout)
}

/// Shared state while reading one map.
struct Ctx<'a> {
    file: &'a str,
    errors: &'a mut Errors,
    ids: BTreeSet<String>,
    /// Tiled pixels per tile.
    tile: f64,
}

impl Ctx<'_> {
    fn err(&mut self, message: impl Into<String>) {
        self.errors.push(self.file, message);
    }

    fn unique(&mut self, id: &str) {
        if id.is_empty() {
            self.err("an object has no name; every object needs a unique name");
        } else if !self.ids.insert(id.to_owned()) {
            self.err(format!("object name `{id}` is used twice"));
        }
    }

    fn layer<'m>(&mut self, map: &'m RawMap, name: &str, kind: &str) -> Option<&'m RawLayer> {
        let found = map.layers.iter().find(|l| l.name == name);
        match found {
            Some(layer) if layer.kind == kind => Some(layer),
            Some(layer) => {
                self.err(format!(
                    "layer `{name}` must be a {kind}, found {}",
                    layer.kind
                ));
                None
            }
            None => {
                self.err(format!("missing layer `{name}` ({kind})"));
                None
            }
        }
    }
}

fn build(ctx: &mut Ctx<'_>, id: &str, map: &RawMap) -> Option<ShipLayoutDef> {
    if map.orientation != "orthogonal" || map.infinite || map.tilewidth != map.tileheight {
        ctx.err("map must be orthogonal, finite, with square tiles");
        return None;
    }
    ctx.tile = f64::from(map.tilewidth.max(1));
    let tiles = read_tiles(ctx, map);
    let rooms = objects(ctx, map, "rooms", room);
    let doors = objects(ctx, map, "doors", door);
    let systems = objects(ctx, map, "systems", system);
    let conduits = objects(ctx, map, "conduits", conduit);
    let hardpoints = objects(ctx, map, "hardpoints", hardpoint);
    let bow = match map.prop_str("bow").unwrap_or("east") {
        "north" => Bow::North,
        "south" => Bow::South,
        "west" => Bow::West,
        "east" => Bow::East,
        other => {
            ctx.err(format!(
                "map property `bow` must be north, east, south or west, not `{other}`"
            ));
            Bow::East
        }
    };
    Some(ShipLayoutDef {
        id: id.to_owned(),
        label: map.prop_str("label").unwrap_or(id).to_owned(),
        width: map.width,
        height: map.height,
        bow,
        tiles,
        rooms,
        doors,
        systems,
        conduits,
        hardpoints,
    })
}

fn read_tiles(ctx: &mut Ctx<'_>, map: &RawMap) -> Vec<TileKind> {
    let Some(layer) = ctx.layer(map, "tiles", "tilelayer") else {
        return Vec::new();
    };
    let expected = usize::try_from(u64::from(map.width) * u64::from(map.height)).unwrap_or(0);
    if layer.data.len() != expected {
        ctx.err(format!(
            "layer `tiles` has {} cells, expected {expected}",
            layer.data.len()
        ));
    }
    let mut out = Vec::with_capacity(layer.data.len());
    for gid in &layer.data {
        out.push(match gid {
            0 => TileKind::Space,
            1 => TileKind::Floor,
            2 => TileKind::Wall,
            other => {
                ctx.err(format!(
                    "layer `tiles`: unknown tile {other} (0 space, 1 floor, 2 wall)"
                ));
                TileKind::Space
            }
        });
    }
    out
}

/// Reads every object in an object layer with `read`, skipping bad ones.
fn objects<T>(
    ctx: &mut Ctx<'_>,
    map: &RawMap,
    layer: &str,
    read: fn(&mut Ctx<'_>, &RawObject) -> Result<T, String>,
) -> Vec<T> {
    let Some(found) = ctx.layer(map, layer, "objectgroup") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for object in &found.objects {
        ctx.unique(&object.name);
        match read(ctx, object) {
            Ok(value) => out.push(value),
            Err(message) => ctx.err(format!("layer `{layer}`, `{}`: {message}", object.name)),
        }
    }
    out
}

fn room(ctx: &mut Ctx<'_>, o: &RawObject) -> Result<RoomDef, String> {
    let to_tiles = |v: f64| -> Result<u32, String> {
        let t = v / ctx.tile;
        if t.fract() != 0.0 || t < 0.0 || t > f64::from(u16::MAX) {
            return Err("rectangle must snap to whole tiles".to_owned());
        }
        u32::try_from(t as i64).map_err(|e| e.to_string())
    };
    let (x, y, w, h) = (
        to_tiles(o.x)?,
        to_tiles(o.y)?,
        to_tiles(o.width)?,
        to_tiles(o.height)?,
    );
    if w == 0 || h == 0 {
        return Err("room needs a width and height".to_owned());
    }
    let zones = o.prop_int("zones").unwrap_or(1);
    let zones = u32::try_from(zones)
        .ok()
        .filter(|z| (1..=w.max(h)).contains(z));
    Ok(RoomDef {
        id: o.name.clone(),
        label: o.prop_str("label").unwrap_or(&o.name).to_owned(),
        kind: o.req_str("kind")?.to_owned(),
        x,
        y,
        w,
        h,
        zones: zones.ok_or("zones must be between 1 and the room's longer side")?,
    })
}

fn door(ctx: &mut Ctx<'_>, o: &RawObject) -> Result<DoorDef, String> {
    let b = match o.req_str("b")? {
        "space" => DoorEnd::Space,
        room => DoorEnd::Room(room.to_owned()),
    };
    Ok(DoorDef {
        id: o.name.clone(),
        a: o.req_str("a")?.to_owned(),
        b,
        kind: o.req_enum("kind")?,
        start: o.req_enum("state")?,
        x: o.x / ctx.tile,
        y: o.y / ctx.tile,
    })
}

fn system(ctx: &mut Ctx<'_>, o: &RawObject) -> Result<SystemPlacement, String> {
    Ok(SystemPlacement {
        id: o.name.clone(),
        kind: o.req_str("kind")?.to_owned(),
        room: o.req_str("room")?.to_owned(),
        hardpoint: o.prop_str("hardpoint").map(str::to_owned),
        x: o.x / ctx.tile,
        y: o.y / ctx.tile,
    })
}

fn conduit(ctx: &mut Ctx<'_>, o: &RawObject) -> Result<ConduitDef, String> {
    if o.polyline.len() < 2 {
        return Err("conduit must be a polyline with at least two points".to_owned());
    }
    let points = o
        .polyline
        .iter()
        .map(|p| ((o.x + p.x) / ctx.tile, (o.y + p.y) / ctx.tile))
        .collect();
    Ok(ConduitDef {
        id: o.name.clone(),
        from: o.req_str("from")?.to_owned(),
        to: o.req_str("to")?.to_owned(),
        points,
    })
}

fn hardpoint(ctx: &mut Ctx<'_>, o: &RawObject) -> Result<HardpointDef, String> {
    Ok(HardpointDef {
        id: o.name.clone(),
        size: o.req_str("size")?.to_owned(),
        arc: o.req_str("arc")?.to_owned(),
        room: o.req_str("room")?.to_owned(),
        x: o.x / ctx.tile,
        y: o.y / ctx.tile,
    })
}

/// Rooms named by doors, systems, conduits and hardpoints must exist.
fn check_references(ctx: &mut Ctx<'_>, layout: &ShipLayoutDef) {
    let rooms: BTreeSet<&str> = layout.rooms.iter().map(|r| r.id.as_str()).collect();
    let mut refs: Vec<(&str, &str)> = Vec::new();
    for d in &layout.doors {
        refs.push((&d.id, &d.a));
        if let DoorEnd::Room(b) = &d.b {
            refs.push((&d.id, b));
            if *b == d.a {
                ctx.err(format!("door `{}` joins room `{b}` to itself", d.id));
            }
        }
    }
    refs.extend(
        layout
            .systems
            .iter()
            .map(|s| (s.id.as_str(), s.room.as_str())),
    );
    for c in &layout.conduits {
        refs.push((&c.id, &c.from));
        refs.push((&c.id, &c.to));
    }
    refs.extend(
        layout
            .hardpoints
            .iter()
            .map(|h| (h.id.as_str(), h.room.as_str())),
    );
    for (owner, room) in refs {
        if !rooms.contains(room) {
            ctx.err(format!(
                "`{owner}` names room `{room}`, which is not in layer `rooms`"
            ));
        }
    }
    check_weapon_mounts(ctx, layout);
}

/// A system's `hardpoint` property must name a hardpoint.
fn check_weapon_mounts(ctx: &mut Ctx<'_>, layout: &ShipLayoutDef) {
    let hardpoints: BTreeSet<&str> = layout.hardpoints.iter().map(|h| h.id.as_str()).collect();
    for s in &layout.systems {
        if let Some(h) = &s.hardpoint
            && !hardpoints.contains(h.as_str())
        {
            ctx.err(format!(
                "system `{}` names hardpoint `{h}`, which is not in layer `hardpoints`",
                s.id
            ));
        }
    }
}

#[cfg(test)]
mod tests;
