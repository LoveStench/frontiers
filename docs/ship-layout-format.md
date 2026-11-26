# Ship layout format (Tiled JSON)

Ship layouts are Tiled maps saved as JSON (`.tmj`) in `data/ships/`; the file stem is the ship id (`skiff.tmj` → `skiff`). DESIGN.md §16 item 7 decides the format; this page is the schema. `cargo run -p headless-runner -- lint` checks every rule below and names the file and object for each error.

## Map
- Orthogonal, finite, square tiles. **One tile = one metre** (`[atmosphere] tile_size_m` in `data/ship/sim.toml`); room volume = floor area × `deck_height_m`.
- Tileset: `ship_tiles.tsj` (placeholder image from `tools/gen_ship_tiles.ps1`). Editing aid only; the sim does not read it.
- Optional map property `label` (string): the ship's display name.
- Every object needs a **unique name** across all layers; other content refers to objects by name.

## Layers
All six are required, with these exact names.

| Layer | Type | Objects | Custom properties |
|---|---|---|---|
| `tiles` | tile layer | gid 0 space, 1 floor, 2 wall/hull | — |
| `rooms` | object layer | rectangles snapped to whole tiles | `kind` (string, required), `label` (string), `zones` (int, default 1) |
| `doors` | object layer | points at the door's centre | `a` (room, required), `b` (room or `space`, required), `kind` (`door` or `airlock`), `state` (`open` or `closed`) |
| `systems` | object layer | points | `kind` (a key in `data/ship/systems.toml`), `room` |
| `conduits` | object layer | polylines (for drawing) | `from` (room), `to` (room) |
| `hardpoints` | object layer | points | `size` (`small`/`medium`/`large`), `arc` (`forward`/`broadside`/`turret`), `room` |

## Meaning
- **Rooms and zones:** each zone is one gas volume (O₂, CO₂, N₂, temperature, fire, breach). A room with `zones = n` is cut into `n` equal slices along its longer side, joined by always-open links. A door joins the zones nearest to its position.
- **Doors:** start open or closed. A door with `b = space` vents the room while open (an airlock's outer door). Sealed doors (set in play) block crew; closed doors let crew through and block air.
- **Conduits:** power travels from a room with a reactor or battery along intact conduits with closed breakers. Every conduit has a breaker. The polyline is only for drawing; the sim uses `from` and `to`.
- **Systems:** placed in a room; the system's zone is the zone nearest its point. Its numbers (power, heat, life support, crew post) come from `systems.toml`.
- **Hardpoints:** recorded for ship combat (Stage 3); not simulated yet.

## Adding a ship
1. Copy `skiff.tmj`, open it in Tiled with the tileset, and edit.
2. Add a scenario in `data/scenarios/` if it needs a debug crew.
3. Run the lint, then rebuild (content is baked into the build).
