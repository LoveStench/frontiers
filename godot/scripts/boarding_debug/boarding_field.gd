class_name BoardingField
extends Control
## Draws the boarded deck at large scale: floors (dark when unpowered,
## tinted when burning or airless), walls, doors, conduits, units, tracers
## and grenades. Placeholder procedural art (docs/art-bible.md).

@export var tile_px: float = 36.0
@export var margin_px: Vector2 = Vector2(20, 20)
@export var floor_colour: Color = Color("#262a31")
@export var dark_colour: Color = Color("#15171b")
@export var fire_colour: Color = Color("#3a2a22")
@export var vacuum_colour: Color = Color("#0b0c0f")
@export var wall_colour: Color = Color("#3a3f48")
@export var officer_colour: Color = Color("#5b8fd6")
@export var shield_colour: Color = Color("#8ab4f8")
@export var enemy_colours: Dictionary = {
	"captain": Color("#c0453a"),
	"elite": Color("#e0605a"),
	"engineer": Color("#d6a33a"),
	"crew": Color("#c0453a"),
}
@export var tracer_colours: Array[Color] = [Color("#ffd54a"), Color("#ff8a6a")]

var _layout: Dictionary = { }
var _ship: Dictionary = { }
var _boarding: Dictionary = { }


func set_data(layout: Dictionary, ship: Dictionary, boarding: Dictionary) -> void:
	if layout != _layout:
		_layout = layout
		var tiles: Vector2 = Vector2(layout.get("width", 0), layout.get("height", 0))
		custom_minimum_size = tiles * tile_px + margin_px * 2.0
	_ship = ship
	_boarding = boarding
	queue_redraw()


func to_px(tiles: Vector2) -> Vector2:
	return margin_px + tiles * tile_px


func to_tiles(local: Vector2) -> Vector2:
	return (local - margin_px) / tile_px


## Floor colour for a zone: vacuum, fire, no power, or normal.
func zone_colour(zone: Dictionary) -> Color:
	if zone.get("pressure_kpa", 101.0) < 30.0:
		return vacuum_colour
	if zone.get("fire", 0.0) > 0.0:
		return fire_colour
	return floor_colour if zone.get("powered", true) else dark_colour


func _draw() -> void:
	if _layout.is_empty():
		return
	draw_rect(Rect2(Vector2.ZERO, size), Color("#101216"))
	_draw_tiles()
	_draw_conduits()
	_draw_doors()
	_draw_tracers()
	_draw_grenades()
	_draw_enemies()
	_draw_officer()


func _draw_tiles() -> void:
	var w: int = _layout.get("width", 0)
	var h: int = _layout.get("height", 0)
	var zones: Array = _ship.get("zones", [])
	var zone_rects: Array = _layout.get("zones", [])
	for y: int in h:
		for x: int in w:
			var colour: Color = Color.TRANSPARENT
			for z: int in mini(zones.size(), zone_rects.size()):
				if (
					zone_rects[z].get("rect", Rect2()) as Rect2
				).has_point(Vector2(x + 0.5, y + 0.5)):
					colour = zone_colour(zones[z])
			var r: Rect2 = Rect2(to_px(Vector2(x, y)), Vector2.ONE * tile_px)
			if colour.a > 0.0:
				draw_rect(r, colour)
				draw_rect(r, colour.lightened(0.06), false, 1.0)
			elif _is_hull(x, y):
				draw_rect(r, wall_colour)


## A non-room tile next to a room tile is drawn as hull.
func _is_hull(x: int, y: int) -> bool:
	for room: Dictionary in _layout.get("rooms", []):
		var r: Rect2 = room.get("rect", Rect2())
		if r.grow(1.0).has_point(Vector2(x + 0.5, y + 0.5)):
			return true
	return false


func _draw_doors() -> void:
	var doors: Array = _layout.get("doors", [])
	var states: PackedInt64Array = _ship.get("doors", PackedInt64Array())
	for i: int in mini(doors.size(), states.size()):
		var tile: Vector2 = (doors[i].get("pos", Vector2.ZERO) as Vector2).floor()
		var r: Rect2 = Rect2(to_px(tile), Vector2.ONE * tile_px)
		match states[i]:
			0:
				draw_rect(r, floor_colour)
			1:
				draw_rect(r.grow(-4.0), Color("#6b7484"))
			_:
				draw_rect(r.grow(-4.0), Color("#6b4a3a"))
				draw_rect(r.grow(-4.0), Color("#ff6b5a"), false, 2.0)


func _draw_conduits() -> void:
	var conduits: Array = _layout.get("conduits", [])
	var states: Array = _ship.get("conduits", [])
	for i: int in mini(conduits.size(), states.size()):
		var pts: PackedVector2Array = conduits[i].get("points", PackedVector2Array())
		var colour: Color = Color("#e0b84a") if states[i].get("intact", true) else Color("#ff6b5a")
		for j: int in range(1, pts.size()):
			draw_dashed_line(to_px(pts[j - 1]), to_px(pts[j]), Color(colour, 0.6), 2.0, 6.0)


func _draw_tracers() -> void:
	for t: Dictionary in _boarding.get("tracers", []):
		var colour: Color = tracer_colours[0 if t.get("unit", 0) == 0 else 1]
		draw_line(to_px(t.get("from", Vector2.ZERO)), to_px(t.get("to", Vector2.ZERO)), colour, 2.0)


func _draw_grenades() -> void:
	for g: Vector2 in _boarding.get("grenades", []):
		draw_circle(to_px(g), 5.0, Color("#ffb27a"))


func _draw_enemies() -> void:
	for e: Dictionary in _boarding.get("enemies", []):
		var p: Vector2 = to_px(e.get("pos", Vector2.ZERO))
		var state: String = e.get("state", "")
		if state == "dead":
			draw_line(p - Vector2(8, 8), p + Vector2(8, 8), Color("#8f97a3"), 3.0)
			draw_line(p - Vector2(8, -8), p + Vector2(8, -8), Color("#8f97a3"), 3.0)
			continue
		var colour: Color = enemy_colours.get(e.get("kind", ""), Color.RED)
		if state == "surrendered":
			colour = Color("#6b7280")
		var radius: float = 13.0 if e.get("kind", "") in ["elite", "captain"] else 10.0
		draw_circle(p, radius, colour)
		draw_line(p, p + Vector2.from_angle(e.get("aim", 0.0)) * (radius + 6.0), colour, 2.0)
		if e.get("kind", "") == "captain":
			draw_arc(p, radius + 3.0, 0.0, TAU, 24, Color("#ffd54a"), 2.0)


func _draw_officer() -> void:
	var o: Dictionary = _boarding.get("officer", { })
	if o.is_empty():
		return
	var p: Vector2 = to_px(o.get("pos", Vector2.ZERO))
	var shield: float = o.get("shield", 0.0) / maxf(o.get("shield_max", 1.0), 0.001)
	if shield > 0.0:
		draw_arc(p, 17.0, 0.0, TAU, 32, Color(shield_colour, 0.3 + 0.7 * shield), 2.0)
	draw_circle(p, 10.0, officer_colour if o.get("health", 0.0) > 0.0 else Color("#3d4450"))
	draw_line(p, p + Vector2.from_angle(o.get("aim", 0.0)) * 22.0, shield_colour, 2.0)
