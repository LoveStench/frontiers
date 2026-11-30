class_name TradeMapPainter
extends RefCounted
## Draw calls for TradeMapCanvas, split out to keep the canvas short.
## Placeholder procedural art (docs/art-bible.md, "Trade map").

const FONT_SIZE: int = 12
const CHIP_SIZE: int = 10


static func draw_map(c: TradeMapCanvas) -> void:
	_draw_lanes(c)
	_draw_route(c)
	_draw_systems(c)
	_draw_unknown(c)
	_draw_other_ships(c)
	_draw_ship(c)


static func _draw_lanes(c: TradeMapCanvas) -> void:
	for lane: Dictionary in c.galaxy().get("lanes", []):
		var a: int = lane["a"]
		var b: int = lane["b"]
		if c.is_known(a) and c.is_known(b):
			c.draw_line(c.pos_of(a), c.pos_of(b), c.lane_colour, 1.5, true)
		elif (c.is_known(a) and c.is_unknown(b)) or (c.is_known(b) and c.is_unknown(a)):
			c.draw_dashed_line(c.pos_of(a), c.pos_of(b), c.unknown_colour, 1.5, 5.0)


static func _draw_route(c: TradeMapCanvas) -> void:
	var p: Dictionary = c.player()
	if p.get("docked", -1) >= 0:
		return
	c.draw_line(c.ship_px(), c.pos_of(p["to"]), c.route_colour, 3.0, true)
	var at: int = p["to"]
	for next: int in p.get("rest", PackedInt64Array()):
		c.draw_line(c.pos_of(at), c.pos_of(next), c.route_colour, 3.0, true)
		at = next
	c.draw_arc(c.pos_of(at), c.system_radius_px + 9.0, 0.0, TAU, 32, c.route_colour, 2.0, true)


static func _draw_systems(c: TradeMapCanvas) -> void:
	var font: Font = c.get_theme_default_font()
	var p: Dictionary = c.player()
	var visited: Dictionary = _visited(p)
	for s: int in c.known().keys():
		var at: Vector2 = c.pos_of(s)
		var colour: Color = c.region_colour if visited.has(s) else c.region_colour.darkened(0.5)
		c.draw_circle(at, c.system_radius_px, colour)
		if s == c.selected:
			c.draw_arc(at, c.system_radius_px + 5.0, 0.0, TAU, 32, c.name_colour, 1.5, true)
		var seen: Dictionary = RaidFormat.seen_at(s, p)
		if not seen.is_empty():
			c.draw_arc(at, c.system_radius_px + 9.0, 0.0, TAU, 32, c.pirate_colour, 2.5, true)
		var name: String = TradeFormat.system_name(s, c.galaxy())
		# Clear of the ring and the ships drawn around where you are.
		var beside: float = 28.0 if s == _here(p) else (18.0 if not seen.is_empty() else 10.0)
		c.draw_string(
			font,
			at + Vector2(beside, 4),
			name,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			c.name_colour,
		)
		var chip: String = TradeFormat.map_chip(s, p)
		var chip_colour: Color = _chip_colour(c, chip)
		if not seen.is_empty() and chip != "live":
			chip = RaidFormat.chip(seen, c.today())
			chip_colour = c.pirate_colour
		c.draw_string(
			font,
			at + Vector2(beside, 17),
			chip,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			CHIP_SIZE,
			chip_colour,
		)


## The system the player is docked at, or -1.
static func _here(p: Dictionary) -> int:
	return p.get("docked", -1)


## Systems the player has docked at or remembers prices for.
static func _visited(p: Dictionary) -> Dictionary:
	var out: Dictionary = { }
	for m: Dictionary in p.get("memory", []):
		out[m["system"]] = true
	if p.get("docked", -1) >= 0:
		out[p["docked"]] = true
	return out


static func _chip_colour(c: TradeMapCanvas, chip: String) -> Color:
	if chip == "live":
		return c.live_colour
	return c.faded_colour if chip == "no prices" else c.memory_colour


static func _draw_unknown(c: TradeMapCanvas) -> void:
	var font: Font = c.get_theme_default_font()
	var hours: PackedInt64Array = c.player().get("hours_to", PackedInt64Array())
	for s: int in c.unknown().keys():
		var at: Vector2 = c.pos_of(s)
		c.draw_arc(at, c.system_radius_px + 3.0, 0.0, TAU, 24, c.unknown_colour, 1.5, true)
		c.draw_string(
			font,
			at + Vector2(-3, 4),
			"?",
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			c.unknown_colour,
		)
		var h: int = hours[s] if s < hours.size() else -1
		var text: String = "Unknown" if h < 0 else "Unknown · %d h" % h
		if s == c.selected:
			c.draw_arc(at, c.system_radius_px + 7.0, 0.0, TAU, 32, c.name_colour, 1.5, true)
		c.draw_string(
			font,
			at + Vector2(12, 4),
			text,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			CHIP_SIZE,
			c.unknown_colour,
		)


## Trade ships docked at, leaving or heading for the player's system.
static func _draw_other_ships(c: TradeMapCanvas) -> void:
	var p: Dictionary = c.player()
	var here: int = p["docked"] if p.get("docked", -1) >= 0 else p.get("to", -1)
	var n: int = 0
	for t: Dictionary in c.ships():
		if t["from"] != here and t["to"] != here:
			continue
		var at: Vector2 = c.pos_of(here) + Vector2.from_angle(n * 0.9) * 18.0
		if t["from"] != t["to"]:
			at = c.pos_of(t["from"]).lerp(c.pos_of(t["to"]), t["progress"] / 1000.0)
		_triangle(c, at, 5.0, c.other_ship_colour)
		n += 1


static func _draw_ship(c: TradeMapCanvas) -> void:
	var p: Dictionary = c.player()
	var at: Vector2 = c.ship_px()
	var heading: float = 0.0
	if p.get("docked", -1) < 0:
		heading = (c.pos_of(p["to"]) - c.pos_of(p["from"])).angle()
	var points: PackedVector2Array = PackedVector2Array(
		[Vector2(11, 0), Vector2(-7, -7), Vector2(-3, 0), Vector2(-7, 7)]
	)
	var xf: Transform2D = Transform2D(heading, at)
	c.draw_colored_polygon(xf * points, c.ship_colour)
	c.draw_arc(at, 15.0, 0.0, TAU, 32, c.ship_colour.darkened(0.4), 1.0, true)


static func _triangle(c: TradeMapCanvas, at: Vector2, r: float, colour: Color) -> void:
	var points: PackedVector2Array = PackedVector2Array(
		[at + Vector2(r, 0), at + Vector2(-r, -r * 0.8), at + Vector2(-r, r * 0.8)]
	)
	c.draw_colored_polygon(points, colour)
