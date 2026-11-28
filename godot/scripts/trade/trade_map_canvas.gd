class_name TradeMapCanvas
extends Control
## Draws the player's map: charted systems and lanes, dashed lanes to
## unknown systems one hop past the charts, the route, the player's ship and
## the trade ships at the player's system. Fog hides everything else (the
## dev god view shows it all). Placeholder procedural art (docs/art-bible.md).

signal system_selected(system: int)

const ZOOM_STEP: float = 1.15
const ZOOM_RANGE: Vector2 = Vector2(0.4, 8.0)
const CLICK_SLOP: float = 4.0

@export var region_colour: Color = Color("#d67a9e")
@export var lane_colour: Color = Color("#3d434d")
@export var unknown_colour: Color = Color("#6b7280")
@export var route_colour: Color = Color("#ffd54a")
@export var ship_colour: Color = Color("#ffffff")
@export var other_ship_colour: Color = Color("#9aa1ac")
@export var name_colour: Color = Color("#e6e8eb")
@export var live_colour: Color = Color("#7fd08a")
@export var memory_colour: Color = Color("#a9b0bb")
@export var faded_colour: Color = Color("#6b7280")
## Systems where pirates raided you (ring and chip).
@export var pirate_colour: Color = Color("#ff6b5a")
@export var system_radius_px: float = 6.0
@export var pick_radius_px: float = 12.0

var selected: int = -1
var zoom: float = 1.0
var offset: Vector2 = Vector2.ZERO
## How far the current game hour has run, 0..1 (smooths the ship's motion).
var hour_fraction: float = 0.0:
	set(value):
		hour_fraction = value
		queue_redraw()

var _galaxy: Dictionary = { }
var _player: Dictionary = { }
var _ships: Array = []
var _hour: int = 0
var _known: Dictionary = { }
var _unknown: Dictionary = { }
var _press_at: Vector2 = Vector2.ZERO
var _dragging: bool = false
var _fitted: bool = false
var _fit_zoom: float = 1.0


func _ready() -> void:
	resized.connect(fit_view)


## Shows the latest state. `ships` are the economy's traders; `hour` is the
## game hour now.
func set_state(galaxy: Dictionary, player: Dictionary, ships: Array, hour: int) -> void:
	var galaxy_changed: bool = galaxy != _galaxy
	_galaxy = galaxy
	_player = player
	_ships = ships
	_hour = hour
	_known = _charted(player)
	_unknown = _frontier()
	if galaxy_changed or not _fitted:
		fit_view()
	queue_redraw()


func is_known(system: int) -> bool:
	return _known.has(system)


func is_unknown(system: int) -> bool:
	return _unknown.has(system)


func _charted(player: Dictionary) -> Dictionary:
	var out: Dictionary = { }
	var charted: PackedInt64Array = player.get("charted", PackedInt64Array())
	for s: int in charted.size():
		if charted[s] == 1:
			out[s] = true
	return out


## Uncharted systems one lane from a charted one.
func _frontier() -> Dictionary:
	var out: Dictionary = { }
	for lane: Dictionary in _galaxy.get("lanes", []):
		var a: int = lane["a"]
		var b: int = lane["b"]
		if _known.has(a) and not _known.has(b):
			out[b] = true
		elif _known.has(b) and not _known.has(a):
			out[a] = true
	return out


## Fits the charted area (and its frontier) to the view.
func fit_view() -> void:
	var systems: Array = _galaxy.get("systems", [])
	var bounds: Rect2 = Rect2()
	var first: bool = true
	for s: int in systems.size():
		if not (_known.has(s) or _unknown.has(s)):
			continue
		var p: Vector2 = systems[s]["pos"]
		bounds = Rect2(p, Vector2.ZERO) if first else bounds.expand(p)
		first = false
	if first or size.x <= 0.0:
		return
	var span: Vector2 = bounds.size.max(Vector2(1.0, 1.0))
	zoom = minf(size.x / span.x, size.y / span.y) * 0.8
	offset = size / 2.0 - bounds.get_center() * zoom
	_fit_zoom = zoom
	_fitted = true
	queue_redraw()


func to_px(map_pos: Vector2) -> Vector2:
	return map_pos * zoom + offset


func pos_of(system: int) -> Vector2:
	return to_px(_galaxy["systems"][system]["pos"])


func zoom_at(at_px: Vector2, factor: float) -> void:
	var new_zoom: float = clampf(zoom * factor, ZOOM_RANGE.x * _fit_zoom, ZOOM_RANGE.y * _fit_zoom)
	offset = at_px - (at_px - offset) * (new_zoom / zoom)
	zoom = new_zoom
	queue_redraw()


## The known or unknown system under `at_px`, or -1.
func system_at(at_px: Vector2) -> int:
	var best: int = -1
	var best_d: float = pick_radius_px
	for s: int in _known.keys() + _unknown.keys():
		var d: float = pos_of(s).distance_to(at_px)
		if d <= best_d:
			best = s
			best_d = d
	return best


func select(system: int) -> void:
	selected = system
	queue_redraw()
	system_selected.emit(system)


func _gui_input(event: InputEvent) -> void:
	var button: InputEventMouseButton = event as InputEventMouseButton
	if button != null:
		_on_button(button)
		return
	var motion: InputEventMouseMotion = event as InputEventMouseMotion
	if motion != null and (motion.button_mask & MOUSE_BUTTON_MASK_LEFT) != 0:
		if _dragging or motion.position.distance_to(_press_at) > CLICK_SLOP:
			_dragging = true
			offset += motion.relative
			queue_redraw()


func _on_button(button: InputEventMouseButton) -> void:
	match button.button_index:
		MOUSE_BUTTON_WHEEL_UP:
			zoom_at(button.position, ZOOM_STEP)
		MOUSE_BUTTON_WHEEL_DOWN:
			zoom_at(button.position, 1.0 / ZOOM_STEP)
		MOUSE_BUTTON_LEFT:
			if button.pressed:
				_press_at = button.position
				_dragging = false
			elif not _dragging:
				var s: int = system_at(button.position)
				if s >= 0:
					select(s)


func _draw() -> void:
	if _galaxy.is_empty() or _player.is_empty():
		return
	TradeMapPainter.draw_map(self)


## Where the player's ship is now, in pixels (smoothed within the hour).
func ship_px() -> Vector2:
	var from: int = _player.get("from", 0)
	var to: int = _player.get("to", 0)
	if from == to:
		return pos_of(from)
	var span: float = maxf(float(_player["arrive"] - _player["depart"]), 1.0)
	var done: float = clampf((_hour + hour_fraction - _player["depart"]) / span, 0.0, 1.0)
	return pos_of(from).lerp(pos_of(to), done)


## The game day now (from the last state's hour).
func today() -> int:
	return _hour / 24


func galaxy() -> Dictionary:
	return _galaxy


func player() -> Dictionary:
	return _player


func ships() -> Array:
	return _ships


func known() -> Dictionary:
	return _known


func unknown() -> Dictionary:
	return _unknown
