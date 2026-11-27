class_name DeckPlan
extends Control
## Draws a ship's deck plan from a layout and state (dictionaries from
## SimBridge) and reports clicks on crew, doors, conduits and rooms.
## Placeholder procedural art (see docs/art-bible.md).

signal crew_clicked(crew: int)
signal door_clicked(door: int)
signal conduit_clicked(conduit: int)
signal zone_clicked(zone: int)

## The plan scales its tiles to fit the space it is given, between these
## sizes; below the smallest it asks for more room (its scroll scrolls).
@export var max_tile_px: float = 32.0
@export var min_tile_px: float = 16.0
@export var margin_px: Vector2 = Vector2(16, 16)
@export var wall_colour: Color = Color("#8c96a6")
@export var selected_colour: Color = Color("#ffd54a")
@export var conduit_colour: Color = Color("#e0b84a")
@export var cut_colour: Color = Color("#ff6b5a")
@export var crew_colour: Color = Color("#e6e8eb")
@export var text_colour: Color = Color("#e6e8eb")

var overlay: ShipDebugFormat.Overlay = ShipDebugFormat.Overlay.O2
var selected_zone: int = -1
var selected_crew: int = -1
var _layout: Dictionary = { }
var _state: Dictionary = { }
## Pixels per tile right now (see `max_tile_px`).
var tile_px: float = 32.0
var _size_tiles: Vector2 = Vector2.ZERO


func set_layout(layout: Dictionary) -> void:
	_layout = layout
	_size_tiles = Vector2(layout.get("width", 0), layout.get("height", 0))
	custom_minimum_size = _size_tiles * min_tile_px + margin_px * 2.0
	_fit()
	queue_redraw()


func _notification(what: int) -> void:
	if what == NOTIFICATION_RESIZED:
		_fit()
		queue_redraw()


## The largest tile size (within the limits) that shows the whole ship.
func _fit() -> void:
	if _size_tiles.x <= 0.0 or _size_tiles.y <= 0.0:
		tile_px = max_tile_px
		return
	var room: Vector2 = size - margin_px * 2.0
	var fit: float = minf(room.x / _size_tiles.x, room.y / _size_tiles.y)
	tile_px = clampf(fit, min_tile_px, max_tile_px)


func set_state(state: Dictionary) -> void:
	_state = state
	queue_redraw()


## Tile coordinates to local pixels.
func to_px(tiles: Vector2) -> Vector2:
	return margin_px + tiles * tile_px


## What is under a local point, as [kind, index]; kind is "crew", "door",
## "conduit", "zone" or "" (nothing). Crew win over doors over conduits over rooms.
func hit(point: Vector2) -> Array:
	var tiles: Vector2 = (point - margin_px) / tile_px
	var crew: Array = _state.get("crew", [])
	for i: int in crew.size():
		if crew[i].get("pos", Vector2.ZERO).distance_to(tiles) <= 0.45:
			return ["crew", i]
	var doors: Array = _layout.get("doors", [])
	for i: int in doors.size():
		if doors[i].get("pos", Vector2.ZERO).distance_to(tiles) <= 0.6:
			return ["door", i]
	var conduits: Array = _layout.get("conduits", [])
	for i: int in conduits.size():
		if _near_polyline(conduits[i].get("points", PackedVector2Array()), tiles, 0.3):
			return ["conduit", i]
	var zones: Array = _layout.get("zones", [])
	for i: int in zones.size():
		if (zones[i].get("rect", Rect2()) as Rect2).has_point(tiles):
			return ["zone", i]
	return ["", -1]


static func _near_polyline(points: PackedVector2Array, p: Vector2, reach: float) -> bool:
	for i: int in range(1, points.size()):
		var closest: Vector2 = Geometry2D.get_closest_point_to_segment(p, points[i - 1], points[i])
		if closest.distance_to(p) <= reach:
			return true
	return false


func _gui_input(event: InputEvent) -> void:
	var click: InputEventMouseButton = event as InputEventMouseButton
	if click == null or not click.pressed or click.button_index != MOUSE_BUTTON_LEFT:
		return
	var found: Array = hit(click.position)
	match found[0]:
		"crew":
			crew_clicked.emit(found[1])
		"door":
			door_clicked.emit(found[1])
		"conduit":
			conduit_clicked.emit(found[1])
		"zone":
			zone_clicked.emit(found[1])
	accept_event()


func _draw() -> void:
	if _layout.is_empty():
		return
	_draw_zones()
	_draw_rooms()
	_draw_conduits()
	_draw_doors()
	_draw_systems()
	_draw_crew()


func _draw_zones() -> void:
	var zones: Array = _layout.get("zones", [])
	var states: Array = _state.get("zones", [])
	for i: int in mini(zones.size(), states.size()):
		var r: Rect2 = zones[i].get("rect", Rect2())
		var px: Rect2 = Rect2(to_px(r.position), r.size * tile_px)
		draw_rect(px, ShipDebugFormat.BAND_COLOURS[ShipDebugFormat.band(overlay, states[i])])
		if states[i].get("fire", 0.0) > 0.0:
			_draw_fire(px, states[i].get("fire", 0.0))
		if states[i].get("breach_m2", 0.0) > 0.0:
			draw_string(
				get_theme_default_font(),
				px.position + Vector2(6, px.size.y - 8),
				"BREACH",
				HORIZONTAL_ALIGNMENT_LEFT,
				-1,
				13,
				cut_colour,
			)


func _draw_fire(px: Rect2, intensity: float) -> void:
	var centre: Vector2 = px.get_center()
	var radius: float = lerpf(6.0, minf(px.size.x, px.size.y) * 0.3, clampf(intensity, 0.0, 1.0))
	draw_circle(centre, radius, Color(1.0, 0.45, 0.2, 0.85))
	draw_string(
		get_theme_default_font(),
		centre + Vector2(-26, radius + 14),
		"FIRE %.1f" % intensity,
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		13,
		text_colour,
	)


func _draw_rooms() -> void:
	var rooms: Array = _layout.get("rooms", [])
	var zones: Array = _layout.get("zones", [])
	var selected_room: int = (
		zones[selected_zone].get("room", -1)
		if (selected_zone >= 0 and selected_zone < zones.size())
		else -1
	)
	for i: int in rooms.size():
		var r: Rect2 = rooms[i].get("rect", Rect2())
		var px: Rect2 = Rect2(to_px(r.position), r.size * tile_px)
		draw_rect(px, selected_colour if i == selected_room else wall_colour, false, 3.0)
		draw_string(
			get_theme_default_font(),
			px.position + Vector2(6, 18),
			rooms[i].get("label", ""),
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			14,
			text_colour,
		)


func _draw_conduits() -> void:
	var conduits: Array = _layout.get("conduits", [])
	var states: Array = _state.get("conduits", [])
	for i: int in mini(conduits.size(), states.size()):
		var points: PackedVector2Array = conduits[i].get("points", PackedVector2Array())
		var intact: bool = states[i].get("intact", true)
		var closed: bool = states[i].get("breaker", true)
		for j: int in range(1, points.size()):
			draw_dashed_line(
				to_px(points[j - 1]),
				to_px(points[j]),
				conduit_colour if intact else cut_colour,
				2.0,
				6.0,
			)
		var start: Vector2 = to_px(points[0]) if points.size() > 0 else Vector2.ZERO
		draw_circle(start, 5.0, conduit_colour if closed else cut_colour)
		if not intact and points.size() > 1:
			draw_string(
				get_theme_default_font(),
				to_px((points[0] + points[points.size() - 1]) / 2.0),
				"✕",
				HORIZONTAL_ALIGNMENT_CENTER,
				-1,
				18,
				cut_colour,
			)


func _draw_doors() -> void:
	var doors: Array = _layout.get("doors", [])
	var states: PackedInt64Array = _state.get("doors", PackedInt64Array())
	for i: int in mini(doors.size(), states.size()):
		var centre: Vector2 = to_px(doors[i].get("pos", Vector2.ZERO))
		var box: Rect2 = Rect2(centre - Vector2(10, 10), Vector2(20, 20))
		match states[i]:
			0:
				draw_rect(box, Color("#14161a"))
				draw_rect(box, wall_colour, false, 2.0)
			1:
				draw_rect(box, Color("#6b7484"))
			_:
				draw_rect(box, Color("#6b7484"))
				draw_rect(box, selected_colour, false, 2.0)


func _draw_systems() -> void:
	var systems: Array = _layout.get("systems", [])
	var states: Array = _state.get("systems", [])
	for i: int in mini(systems.size(), states.size()):
		var p: Vector2 = to_px(systems[i].get("pos", Vector2.ZERO))
		var on: bool = states[i].get("powered", false) and not states[i].get("tripped", false)
		draw_rect(
			Rect2(p - Vector2(5, 5), Vector2(10, 10)),
			conduit_colour if on else Color("#555b66"),
		)


func _draw_crew() -> void:
	var crew: Array = _state.get("crew", [])
	for i: int in crew.size():
		var p: Vector2 = to_px(crew[i].get("pos", Vector2.ZERO))
		var alive: bool = crew[i].get("alive", true)
		if i == selected_crew:
			draw_circle(p, 17.0, selected_colour)
		draw_circle(p, 13.0, crew_colour if alive else Color("#555b66"))
		var initial: String = String(crew[i].get("name", "?")).left(1)
		draw_string(
			get_theme_default_font(),
			p + Vector2(-5, 5),
			initial,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			15,
			Color("#1b1d22"),
		)
