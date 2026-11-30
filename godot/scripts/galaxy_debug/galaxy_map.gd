class_name GalaxyMap
extends Control
## Draws the galaxy (from SimBridge.galaxy_state) for the dev god view:
## regions, lanes, systems, chokepoints and water worlds; from Stage 6 the
## trade ships (SimBridge.economy_state) and shortages. Drag to pan, wheel to
## zoom, click a system or a ship to select it. Placeholder procedural art
## (see docs/art-bible.md).

signal system_selected(system: int)
signal trader_selected(trader: int)

## Region colours by region index (differ in lightness as well as hue).
const REGION_COLOURS: Array[Color] = [
	Color("#5b8fd6"),
	Color("#4fb3a9"),
	Color("#d6893a"),
	Color("#a98ad6"),
	Color("#a3b04a"),
	Color("#d67a9e"),
]
const ZOOM_STEP: float = 1.15
const ZOOM_RANGE: Vector2 = Vector2(0.5, 12.0)
## Pixels the mouse may move between press and release and still count as a click.
const CLICK_SLOP: float = 4.0

@export var unclaimed_colour: Color = Color("#9aa1ac")
@export var lane_colour: Color = Color("#3d434d")
@export var selected_colour: Color = Color("#ffd54a")
@export var water_colour: Color = Color("#8ec5ff")
@export var text_colour: Color = Color("#c4cad3")
@export var shortage_colour: Color = Color("#ff6b5a")
@export var trader_colour: Color = Color("#e6e8eb")
@export var freighter_colour: Color = Color("#9aa1ac")
@export var system_radius_px: float = 5.0
@export var pick_radius_px: float = 10.0

var show_regions: bool = true:
	set(value):
		show_regions = value
		queue_redraw()
var show_lane_hours: bool = false:
	set(value):
		show_lane_hours = value
		queue_redraw()
var show_world_types: bool = false:
	set(value):
		show_world_types = value
		queue_redraw()
var show_names: bool = true:
	set(value):
		show_names = value
		queue_redraw()
var show_traders: bool = true:
	set(value):
		show_traders = value
		queue_redraw()
var show_shortages: bool = false:
	set(value):
		show_shortages = value
		queue_redraw()
## Optional ring colour per system index (the Factions tab shades systems
## by how old a faction's news of them is).
var system_tints: Dictionary = { }:
	set(value):
		system_tints = value
		queue_redraw()
var selected: int = -1
var selected_trader: int = -1
## Map units to pixels: pixels = map * zoom + offset.
var zoom: float = 1.0
var offset: Vector2 = Vector2.ZERO

var _galaxy: Dictionary = { }
var _water_systems: Dictionary = { }
## World type colours per system index, worked out once per galaxy.
var _world_dots: Dictionary = { }
## How far each region's systems reach from its centre (map units).
var _region_reach: Array[float] = []
var _traders: Array = []
## Systems with a world short of something.
var _short_systems: Dictionary = { }
## Name label offsets per system, kept until the zoom or galaxy changes.
var _label_offsets: Array[Vector2] = []
var _label_zoom: float = -1.0
## Region label offsets from each region's centre (pixels), kept as above.
var _region_offsets: Array[Vector2] = []
var _press_at: Vector2 = Vector2.ZERO
var _dragging: bool = false


func _ready() -> void:
	resized.connect(fit_view)


## Shows a new galaxy, clears the selection and fits it to the view.
func set_galaxy(galaxy: Dictionary) -> void:
	_galaxy = galaxy
	_water_systems.clear()
	_world_dots.clear()
	for w: Dictionary in galaxy.get("worlds", []):
		var system: int = w.get("system", -1)
		if w.get("kind", "") == "water":
			_water_systems[system] = true
		if not _world_dots.has(system):
			_world_dots[system] = []
		_world_dots[system].append(GalaxyMap.world_colour(w.get("kind", "")))
	_region_reach = _reaches(galaxy)
	_label_zoom = -1.0
	_traders = []
	_short_systems.clear()
	selected = -1
	selected_trader = -1
	fit_view()


## Shows the latest markets and traders (from SimBridge.economy_state).
func set_economy(economy: Dictionary) -> void:
	_traders = economy.get("traders", [])
	_short_systems.clear()
	var markets: Array = economy.get("markets", [])
	var worlds: Array = _galaxy.get("worlds", [])
	for w: int in mini(markets.size(), worlds.size()):
		if int(markets[w].get("short", 0)) != 0:
			_short_systems[worlds[w].get("system", -1)] = true
	queue_redraw()


func _reaches(galaxy: Dictionary) -> Array[float]:
	var regions: Array = galaxy.get("regions", [])
	var out: Array[float] = []
	out.resize(regions.size())
	out.fill(0.0)
	for s: Dictionary in galaxy.get("systems", []):
		var r: int = s.get("region", -1)
		if r >= 0 and r < regions.size():
			var centre: Vector2 = regions[r].get("centre", Vector2.ZERO)
			out[r] = maxf(out[r], centre.distance_to(s.get("pos", Vector2.ZERO)))
	return out


## Zooms and centres so every system is on screen.
func fit_view() -> void:
	var systems: Array = _galaxy.get("systems", [])
	if systems.is_empty() or size.x <= 0.0 or size.y <= 0.0:
		queue_redraw()
		return
	var bounds: Rect2 = Rect2(systems[0].get("pos", Vector2.ZERO), Vector2.ZERO)
	for s: Dictionary in systems:
		bounds = bounds.expand(s.get("pos", Vector2.ZERO))
	bounds = bounds.grow(20.0)
	zoom = clampf(minf(size.x / bounds.size.x, size.y / bounds.size.y), ZOOM_RANGE.x, ZOOM_RANGE.y)
	offset = size / 2.0 - bounds.get_center() * zoom
	queue_redraw()


func to_px(map: Vector2) -> Vector2:
	return map * zoom + offset


func to_map(px: Vector2) -> Vector2:
	return (px - offset) / zoom


## The system nearest a local pixel within the pick radius, or -1.
func system_at(px: Vector2) -> int:
	var best: int = -1
	var best_d: float = pick_radius_px
	var systems: Array = _galaxy.get("systems", [])
	for i: int in systems.size():
		var d: float = to_px(systems[i].get("pos", Vector2.ZERO)).distance_to(px)
		if d <= best_d:
			best = i
			best_d = d
	return best


func select(system: int) -> void:
	selected = system
	queue_redraw()
	system_selected.emit(system)


func select_trader(trader: int) -> void:
	selected_trader = trader
	queue_redraw()
	trader_selected.emit(trader)


## Where a trader is on the map (map units): along its lane, or at its
## system while docked.
func trader_pos(trader: Dictionary) -> Vector2:
	var systems: Array = _galaxy.get("systems", [])
	var from: Vector2 = systems[trader.get("from", 0)].get("pos", Vector2.ZERO)
	var to: Vector2 = systems[trader.get("to", 0)].get("pos", Vector2.ZERO)
	return from.lerp(to, trader.get("progress", 0) / 1000.0)


## The moving trader nearest a local pixel within the pick radius, or -1.
func trader_at(px: Vector2) -> int:
	if not show_traders:
		return -1
	var best: int = -1
	var best_d: float = pick_radius_px
	for i: int in _traders.size():
		var t: Dictionary = _traders[i]
		if t.get("from", 0) == t.get("to", 0):
			continue
		var d: float = to_px(trader_pos(t)).distance_to(px)
		if d <= best_d:
			best = i
			best_d = d
	return best


## Zooms by `factor` keeping the map point under `px` still.
func zoom_at(px: Vector2, factor: float) -> void:
	var anchor: Vector2 = to_map(px)
	zoom = clampf(zoom * factor, ZOOM_RANGE.x, ZOOM_RANGE.y)
	offset = px - anchor * zoom
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	var button: InputEventMouseButton = event as InputEventMouseButton
	if button != null:
		_on_button(button)
		return
	var motion: InputEventMouseMotion = event as InputEventMouseMotion
	if motion != null and _dragging:
		offset += motion.relative
		queue_redraw()
		accept_event()


func _on_button(button: InputEventMouseButton) -> void:
	match button.button_index:
		MOUSE_BUTTON_WHEEL_UP:
			if button.pressed:
				zoom_at(button.position, ZOOM_STEP)
		MOUSE_BUTTON_WHEEL_DOWN:
			if button.pressed:
				zoom_at(button.position, 1.0 / ZOOM_STEP)
		MOUSE_BUTTON_LEFT:
			_dragging = button.pressed
			if button.pressed:
				_press_at = button.position
			elif button.position.distance_to(_press_at) <= CLICK_SLOP:
				_click(button.position)
		_:
			return
	accept_event()


## A click picks a system, else a ship, else clears the selection.
func _click(px: Vector2) -> void:
	var system: int = system_at(px)
	var trader: int = trader_at(px) if system < 0 else -1
	select_trader(trader)
	select(system)


func region_colour(region: int) -> Color:
	if region < 0:
		return unclaimed_colour
	return REGION_COLOURS[region % REGION_COLOURS.size()]


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color("#0b0c0f"))
	if _galaxy.is_empty():
		return
	if _label_zoom != zoom:
		_place_labels(get_theme_default_font(), _galaxy.get("systems", []))
	if show_regions:
		_draw_regions()
	_draw_lanes()
	_draw_systems()
	if show_traders:
		_draw_traders()
	if show_names:
		_draw_names()


func _draw_regions() -> void:
	var regions: Array = _galaxy.get("regions", [])
	for r: int in mini(regions.size(), _region_reach.size()):
		var centre: Vector2 = regions[r].get("centre", Vector2.ZERO)
		var radius: float = (_region_reach[r] + 8.0) * zoom
		var colour: Color = region_colour(r)
		draw_circle(to_px(centre), radius, Color(colour, 0.14))
		if regions[r].get("role", "") == "starter":
			_draw_dashed_circle(to_px(centre), radius, colour)
		var label: String = GalaxyDebugFormat.role_text(regions[r].get("role", "")).to_upper()
		var at: Vector2 = _region_label_at(r)
		draw_string(
			get_theme_default_font(),
			at,
			label,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			11,
			colour.lightened(0.3),
		)


## Where region `r`'s label starts (pixels).
func _region_label_at(r: int) -> Vector2:
	var centre: Vector2 = to_px(_galaxy["regions"][r].get("centre", Vector2.ZERO))
	return centre + _region_offsets[r]


func _draw_dashed_circle(centre: Vector2, radius: float, colour: Color) -> void:
	var dashes: int = 36
	for i: int in dashes:
		if i % 2 == 0:
			var a: float = TAU * i / dashes
			draw_arc(centre, radius, a, a + TAU / dashes, 4, colour, 1.5)


func _draw_lanes() -> void:
	var systems: Array = _galaxy.get("systems", [])
	var font: Font = get_theme_default_font()
	for lane: Dictionary in _galaxy.get("lanes", []):
		var a: int = lane.get("a", 0)
		var b: int = lane.get("b", 0)
		var from: Vector2 = to_px(systems[a].get("pos", Vector2.ZERO))
		var to: Vector2 = to_px(systems[b].get("pos", Vector2.ZERO))
		var picked: bool = selected >= 0 and (a == selected or b == selected)
		var crossing: bool = systems[a].get("region", -1) < 0 or systems[b].get("region", -1) < 0
		var colour: Color = (
			selected_colour
			if picked
			else (unclaimed_colour if crossing else lane_colour)
		)
		draw_line(from, to, colour, 3.0 if picked else 1.5, true)
		if picked or show_lane_hours:
			var text: String = "%d h" % lane.get("hours", 0)
			draw_string(font, (from + to) / 2.0, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, colour)


func _draw_systems() -> void:
	var systems: Array = _galaxy.get("systems", [])
	for i: int in systems.size():
		var s: Dictionary = systems[i]
		var at: Vector2 = to_px(s.get("pos", Vector2.ZERO))
		if s.get("chokepoint", false):
			_draw_diamond(at, system_radius_px * 1.4)
		else:
			draw_circle(at, system_radius_px, region_colour(s.get("region", -1)))
		if _water_systems.has(i):
			draw_arc(at, system_radius_px * 2.0, 0.0, TAU, 24, water_colour, 2.0, true)
		if show_world_types:
			_draw_world_dots(i, at)
		if system_tints.has(i):
			draw_arc(at, system_radius_px * 2.2, 0.0, TAU, 24, system_tints[i], 3.0, true)
		if show_shortages and _short_systems.has(i):
			draw_arc(at, system_radius_px * 2.6, 0.0, TAU, 24, shortage_colour, 2.0, true)
		if i == selected:
			draw_arc(at, system_radius_px * 3.0, 0.0, TAU, 32, selected_colour, 2.0, true)


func _draw_diamond(at: Vector2, r: float) -> void:
	var points: PackedVector2Array = [
		at + Vector2(0, -r),
		at + Vector2(r, 0),
		at + Vector2(0, r),
		at + Vector2(-r, 0),
	]
	draw_colored_polygon(points, unclaimed_colour)
	points.append(points[0])
	draw_polyline(points, Color("#e6e8eb"), 1.5, true)


## One small dot per world, coloured by type, in a row under the system.
func _draw_world_dots(system: int, at: Vector2) -> void:
	var colours: Array = _world_dots.get(system, [])
	for n: int in colours.size():
		var dot: Vector2 = at + Vector2(-8.0 + n * 4.0, system_radius_px + 5.0)
		draw_circle(dot, 1.6, colours[n])


## A small triangle per moving trader, pointing the way it travels.
func _draw_traders() -> void:
	var systems: Array = _galaxy.get("systems", [])
	for i: int in _traders.size():
		var t: Dictionary = _traders[i]
		if t.get("from", 0) == t.get("to", 0):
			continue
		var to: Vector2 = to_px(systems[t.get("to", 0)].get("pos", Vector2.ZERO))
		var at: Vector2 = to_px(trader_pos(t))
		var ahead: Vector2 = (to - at).normalized() if to != at else Vector2.RIGHT
		var side: Vector2 = ahead.orthogonal() * 3.0
		var colour: Color = freighter_colour if t.get("bulk", false) else trader_colour
		if i == selected_trader:
			colour = selected_colour
		var tip: Vector2 = at + ahead * 5.0
		draw_colored_polygon(
			PackedVector2Array([tip, at - ahead * 3.0 + side, at - ahead * 3.0 - side]),
			colour,
		)


static func world_colour(kind: String) -> Color:
	match kind:
		"industrial":
			return Color("#c4cad3")
		"agricultural":
			return Color("#7fd08a")
		"mining":
			return Color("#d6a33a")
		"hub":
			return Color("#ffffff")
		"water":
			return Color("#8ec5ff")
		"wasteland":
			return Color("#8a6f5a")
	return Color("#6b7280")


func _draw_names() -> void:
	var font: Font = get_theme_default_font()
	var systems: Array = _galaxy.get("systems", [])
	for i: int in systems.size():
		var at: Vector2 = to_px(systems[i].get("pos", Vector2.ZERO)) + _label_offsets[i]
		var colour: Color = selected_colour if i == selected else text_colour
		draw_string(font, at, systems[i].get("name", ""), HORIZONTAL_ALIGNMENT_LEFT, -1, 11, colour)


## Works out where each name goes at this zoom, clear of the others, the
## systems and the region labels.
func _place_labels(font: Font, systems: Array) -> void:
	var anchors: Array[Vector2] = []
	var sizes: Array[Vector2] = []
	for s: Dictionary in systems:
		anchors.append(to_px(s.get("pos", Vector2.ZERO)))
		sizes.append(_text_size(font, s.get("name", "")))
	var taken: Array[Rect2] = _place_region_labels(font, anchors)
	_label_offsets = LabelPlacer.place(anchors, sizes, system_radius_px, taken)
	_label_zoom = zoom


func _text_size(font: Font, text: String) -> Vector2:
	return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 11)


## Puts each region's label above its circle, or below it, clear of every
## system dot if it can; returns the rectangles they cover.
func _place_region_labels(font: Font, anchors: Array[Vector2]) -> Array[Rect2]:
	var out: Array[Rect2] = []
	_region_offsets.clear()
	for r: int in _region_reach.size():
		var role: String = _galaxy["regions"][r].get("role", "")
		var text: Vector2 = _text_size(font, GalaxyDebugFormat.role_text(role).to_upper())
		var radius: float = (_region_reach[r] + 8.0) * zoom
		var centre: Vector2 = to_px(_galaxy["regions"][r].get("centre", Vector2.ZERO))
		var pick: Vector2 = Vector2(-radius * 0.6, -radius - 4.0)
		for option: Vector2 in [
			pick,
			Vector2(radius * 0.1, -radius - 4.0),
			Vector2(-radius * 0.6, radius + 14.0),
			Vector2(radius * 0.1, radius + 14.0),
		]:
			var rect: Rect2 = Rect2(centre + option - Vector2(0.0, text.y * 0.8), text).grow(3.0)
			if not anchors.any(
				func(at: Vector2) -> bool:
					return rect.grow(6.0).has_point(at),
			):
				pick = option
				break
		_region_offsets.append(pick)
		out.append(Rect2(centre + pick - Vector2(0.0, text.y * 0.8), text))
	return out
