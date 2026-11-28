"""Placeholder warship layouts and crews for fleet classes (Stage 8c).

Writes data/ships/<class>.tmj (Tiled JSON, docs/ship-layout-format.md) and
data/scenarios/<class>_crew.toml for the corvette, frigate and cruiser from
the compact descriptions below. Placeholders only: an artist or designer
replaces them. Run from the repository root:

    python tools/gen_warships.py

Then run the content lint and rebuild (content is baked into the build).

Each ship is rows of rooms (west is the bow). Rooms in a row sit side by
side, one wall apart; rows stack downward. Doors join neighbours in a row
and each room to the room above it; the last room of the last row is the
airlock, with an outer door on the stern. Conduits run from engineering to
every other room. Systems sit inside their rooms; weapons get a hardpoint
on the hull (forward on the bow wall, broadside on the top or bottom wall).
"""

import json
import os

TILE = 32
ROOM_H = 3  # interior tiles

# (room id, kind, label, interior width in tiles, [(system id, kind, arc)]),
# arc is None for a non-weapon system.
COMMON_LIFE = [
    ("electrolyser", "electrolyser_mk1", None),
    ("scrubber", "scrubber_mk1", None),
    ("vents", "vents_mk1", None),
]

SHIPS = {
    "corvette": {
        "label": "Corvette",
        "rows": [
            [
                ("bridge", "bridge", "Bridge", 4, [("helm", "helm_console", None), ("fore_gun", "mass_driver_s", "forward")]),
                ("gun_deck", "weapons", "Gun deck", 4, [("main_gun", "mass_driver_m", "broadside")]),
                ("quarters", "quarters", "Quarters", 4, [("quarters_sys", "quarters_systems", None)]),
                ("life_support", "life_support", "Life support", 4, COMMON_LIFE),
            ],
            [
                ("engineering", "engineering", "Engineering", 6, [
                    ("reactor", "reactor_mk2", None), ("battery", "battery_mk1", None),
                    ("radiator", "radiator_mk2", None), ("shield_gen", "shield_mk2", None),
                    ("engines", "engine_mk2", None),
                ]),
                ("turret_room", "weapons", "Turret", 3, [("aft_gun", "mass_driver_s", "turret")]),
                ("cargo", "cargo", "Cargo", 4, [("cargo_climate", "cargo_climate", None)]),
                ("medbay", "medbay", "Medbay", 3, []),
                ("airlock", "airlock", "Airlock", 2, []),
            ],
        ],
        "crew": [
            ("helm", "bridge", "helm"),
            ("engineering", "engineering", "reactor"),
            ("gunnery", "bridge", "fore_gun"),
            ("gunnery", "gun_deck", "main_gun"),
            ("gunnery", "turret_room", "aft_gun"),
            ("damage_control", "quarters", None),
        ],
    },
    "frigate": {
        "label": "Frigate",
        "rows": [
            [
                ("bridge", "bridge", "Bridge", 4, [("helm", "helm_console", None), ("fore_gun", "rail_l", "forward")]),
                ("port_battery", "weapons", "Port battery", 4, [("port_gun", "laser_m", "broadside")]),
                ("quarters", "quarters", "Quarters", 5, [("quarters_sys", "quarters_systems", None)]),
                ("life_support", "life_support", "Life support", 4, COMMON_LIFE),
            ],
            [
                ("engineering", "engineering", "Engineering", 6, [
                    ("reactor", "reactor_mk2", None), ("reactor_b", "reactor_mk2", None),
                    ("battery", "battery_mk1", None), ("radiator", "radiator_mk2", None),
                    ("radiator_b", "radiator_mk2", None),
                ]),
                ("shield_room", "shields", "Shields", 4, [("shield_gen", "shield_mk2", None), ("shield_gen_b", "shield_mk2", None)]),
                ("drive_room", "engines", "Drives", 4, [("engines", "engine_mk2", None)]),
                ("medbay", "medbay", "Medbay", 3, []),
            ],
            [
                ("starboard_battery", "weapons", "Starboard battery", 4, [("starboard_gun", "laser_m", "broadside")]),
                ("turret_room", "weapons", "Turret", 3, [("aft_gun", "mass_driver_s", "turret")]),
                ("armory", "armory", "Armory", 4, []),
                ("cargo", "cargo", "Cargo", 5, [("cargo_climate", "cargo_climate", None)]),
                ("airlock", "airlock", "Airlock", 2, []),
            ],
        ],
        "crew": [
            ("helm", "bridge", "helm"),
            ("engineering", "engineering", "reactor"),
            ("engineering", "engineering", "reactor_b"),
            ("gunnery", "bridge", "fore_gun"),
            ("gunnery", "port_battery", "port_gun"),
            ("gunnery", "starboard_battery", "starboard_gun"),
            ("gunnery", "turret_room", "aft_gun"),
            ("damage_control", "quarters", None),
            ("damage_control", "life_support", None),
            ("medical", "medbay", None),
        ],
    },
    "cruiser": {
        "label": "Cruiser",
        "rows": [
            [
                ("bridge", "bridge", "Bridge", 5, [("helm", "helm_console", None), ("fore_gun", "rail_l", "forward")]),
                ("port_battery", "weapons", "Port battery", 4, [("port_gun", "laser_l", "broadside")]),
                ("port_secondary", "weapons", "Port secondary", 3, [("port_light", "mass_driver_m", "broadside")]),
                ("quarters", "quarters", "Quarters", 6, [("quarters_sys", "quarters_systems", None)]),
                ("life_support", "life_support", "Life support", 4, COMMON_LIFE),
            ],
            [
                ("engineering", "engineering", "Engineering", 7, [
                    ("reactor", "reactor_mk3", None), ("battery", "battery_mk1", None),
                    ("battery_b", "battery_mk1", None), ("radiator", "radiator_mk2", None),
                    ("radiator_b", "radiator_mk2", None), ("radiator_c", "radiator_mk2", None),
                ]),
                ("shield_room", "shields", "Shields", 4, [("shield_gen", "shield_mk3", None)]),
                ("drive_room", "engines", "Drives", 5, [("engines", "engine_mk3", None)]),
                ("medbay", "medbay", "Medbay", 4, []),
                ("crew_deck", "quarters", "Crew deck", 4, [("crew_sys", "quarters_systems", None)]),
            ],
            [
                ("starboard_battery", "weapons", "Starboard battery", 4, [("starboard_gun", "laser_l", "broadside")]),
                ("starboard_secondary", "weapons", "Starboard secondary", 3, [("starboard_light", "mass_driver_m", "broadside")]),
                ("turret_room", "weapons", "Turret", 3, [("aft_gun", "laser_s", "turret")]),
                ("armory", "armory", "Armory", 4, []),
                ("cargo", "cargo", "Cargo", 6, [("cargo_climate", "cargo_climate", None)]),
                ("airlock", "airlock", "Airlock", 2, []),
            ],
        ],
        "crew": [
            ("helm", "bridge", "helm"),
            ("engineering", "engineering", "reactor"),
            ("gunnery", "bridge", "fore_gun"),
            ("gunnery", "port_battery", "port_gun"),
            ("gunnery", "port_secondary", "port_light"),
            ("gunnery", "starboard_battery", "starboard_gun"),
            ("gunnery", "starboard_secondary", "starboard_light"),
            ("gunnery", "turret_room", "aft_gun"),
            ("damage_control", "quarters", None),
            ("damage_control", "life_support", None),
            ("damage_control", "engineering", None),
            ("medical", "medbay", None),
            ("security", "armory", None),
            ("security", "crew_deck", None),
            ("damage_control", "cargo", None),
        ],
    },
}

NAMES = ["Ash", "Bex", "Cal", "Dov", "Eli", "Fen", "Gil", "Hal", "Ira", "Jun",
         "Kit", "Lex", "Mo", "Nia", "Oz", "Pim"]


def place_rooms(rows):
    """Room rectangles in tiles: {id: (x, y, w, h)}, in row order."""
    rects = {}
    y = 2
    for row in rows:
        x = 2
        for rid, _kind, _label, w, _sys in row:
            rects[rid] = (x, y, w, ROOM_H)
            x += w + 1
        y += ROOM_H + 1
    return rects


def build_tiles(rects, width, height):
    tiles = [0] * (width * height)
    for x, y, w, h in rects.values():
        for ty in range(y - 1, y + h + 1):
            for tx in range(x - 1, x + w + 1):
                if tiles[ty * width + tx] != 1:
                    tiles[ty * width + tx] = 2
    for x, y, w, h in rects.values():
        for ty in range(y, y + h):
            for tx in range(x, x + w):
                tiles[ty * width + tx] = 1
    return tiles


def doors_for(rows, rects):
    """(name, a, b, kind, tile x, tile y) for every door."""
    doors = []
    for row in rows:
        for left, right in zip(row, row[1:]):
            x, y, w, _h = rects[left[0]]
            doors.append((f"door_{left[0]}_{right[0]}", left[0], right[0], "door", x + w, y + 1))
    for upper, lower in zip(rows, rows[1:]):
        for room in lower:
            lx, ly, lw, _ = rects[room[0]]
            cx = lx + lw // 2
            above = [r for r in upper if rects[r[0]][0] <= cx < rects[r[0]][0] + rects[r[0]][2]]
            if above:
                doors.append((f"door_{above[0][0]}_{room[0]}", above[0][0], room[0], "door", cx, ly - 1))
    ax, ay, aw, _ = rects["airlock"]
    doors.append(("door_airlock_outer", "airlock", "space", "airlock", ax + aw, ay + 1))
    return doors


def prop(name, value, kind="string"):
    return {"name": name, "type": kind, "value": value}


def point(oid, name, tx, ty, props):
    return {"id": oid, "name": name, "type": "", "point": True, "rotation": 0, "visible": True,
            "x": tx * TILE, "y": ty * TILE, "width": 0, "height": 0, "properties": props}


def hardpoint_pos(arc, rect):
    x, y, w, h = rect
    if arc == "forward":
        return (x - 0.5, y + h / 2)
    if arc == "broadside":
        return (x + w / 2, y - 0.5)
    return (x + w / 2, y + h + 0.5)


def objects(ship, rects, doors):
    oid = [1]

    def next_id():
        oid[0] += 1
        return oid[0] - 1

    rooms, systems, conduits, hardpoints, door_objs = [], [], [], [], []
    for row in ship["rows"]:
        for rid, kind, label, _w, syss in row:
            x, y, w, h = rects[rid]
            rooms.append({"id": next_id(), "name": rid, "type": "", "rotation": 0, "visible": True,
                          "x": x * TILE, "y": y * TILE, "width": w * TILE, "height": h * TILE,
                          "properties": [prop("kind", kind), prop("label", label), prop("zones", 1, "int")]})
            for i, (sid, skind, arc) in enumerate(syss):
                sx = x + 0.5 + (i * 2) % max(w, 1)
                sy = y + 0.5 + ((i * 2) // max(w, 1)) % h
                props = [prop("kind", skind), prop("room", rid)]
                if arc:
                    hp = f"hardpoint_{sid}"
                    hx, hy = hardpoint_pos(arc, rects[rid])
                    size = {"s": "small", "m": "medium", "l": "large"}[skind[-1]]
                    hardpoints.append(point(next_id(), hp, hx, hy,
                                            [prop("arc", arc), prop("room", rid), prop("size", size)]))
                    props.append(prop("hardpoint", hp))
                systems.append(point(next_id(), sid, sx, sy, props))
    for name, a, b, kind, tx, ty in doors:
        state = "closed" if kind == "airlock" else "open"
        door_objs.append(point(next_id(), name, tx + 0.5, ty + 0.5,
                               [prop("a", a), prop("b", b), prop("kind", kind), prop("state", state)]))
    ex, ey, ew, eh = rects["engineering"]
    start = (ex + ew / 2, ey + eh / 2)
    for rid, (x, y, w, h) in rects.items():
        if rid == "engineering":
            continue
        end = (x + w / 2, y + h / 2)
        conduits.append({"id": next_id(), "name": f"conduit_{rid}", "type": "", "rotation": 0,
                         "visible": True, "x": start[0] * TILE, "y": start[1] * TILE,
                         "width": 0, "height": 0,
                         "polyline": [{"x": 0, "y": 0},
                                      {"x": (end[0] - start[0]) * TILE, "y": (end[1] - start[1]) * TILE}],
                         "properties": [prop("from", "engineering"), prop("to", rid)]})
    return rooms, door_objs, systems, conduits, hardpoints, oid[0]


def layer(lid, name, objs):
    return {"id": lid, "name": name, "type": "objectgroup", "draworder": "topdown",
            "objects": objs, "opacity": 1, "visible": True, "x": 0, "y": 0}


def tmj(cid, ship):
    rects = place_rooms(ship["rows"])
    width = max(x + w for x, y, w, h in rects.values()) + 3
    height = max(y + h for x, y, w, h in rects.values()) + 2
    tiles = build_tiles(rects, width, height)
    doors = doors_for(ship["rows"], rects)
    for _n, _a, _b, _k, tx, ty in doors:
        tiles[ty * width + tx] = 1
    rooms, door_objs, systems, conduits, hardpoints, next_obj = objects(ship, rects, doors)
    return {
        "compressionlevel": -1, "height": height, "width": width, "infinite": False,
        "orientation": "orthogonal", "renderorder": "right-down", "tiledversion": "1.11.0",
        "version": "1.10", "type": "map", "tilewidth": TILE, "tileheight": TILE,
        "nextlayerid": 7, "nextobjectid": next_obj,
        "properties": [prop("bow", "west"), prop("class", cid), prop("label", ship["label"])],
        "tilesets": [{"firstgid": 1, "source": "ship_tiles.tsj"}],
        "layers": [
            {"id": 1, "name": "tiles", "type": "tilelayer", "width": width, "height": height,
             "data": tiles, "opacity": 1, "visible": True, "x": 0, "y": 0},
            layer(2, "rooms", rooms), layer(3, "doors", door_objs), layer(4, "systems", systems),
            layer(5, "conduits", conduits), layer(6, "hardpoints", hardpoints),
        ],
    }


def scenario(cid, ship):
    lines = [f"# {ship['label']} crew for fleets (Stage 8c placeholder, from tools/gen_warships.py).",
             f'ship = "{cid}"', ""]
    for i, (role, room, post) in enumerate(ship["crew"]):
        lines += ["[[crew]]", f'name = "{NAMES[i % len(NAMES)]}"', f'role = "{role}"', f'room = "{room}"']
        if post:
            lines.append(f'post = "{post}"')
        lines.append("")
    return "\n".join(lines)


def main():
    for cid, ship in SHIPS.items():
        with open(os.path.join("data", "ships", f"{cid}.tmj"), "w", encoding="utf-8", newline="\n") as f:
            json.dump(tmj(cid, ship), f, indent=1)
            f.write("\n")
        with open(os.path.join("data", "scenarios", f"{cid}_crew.toml"), "w", encoding="utf-8", newline="\n") as f:
            f.write(scenario(cid, ship))
        print(f"wrote {cid}")


if __name__ == "__main__":
    main()
