class_name SpacePlot
extends Control
## Draws the fight from range and bearings: two ships, their shields, the
## arcs of their weapons, the range line and recent volleys. Positions are
## for display only (DESIGN.md §11, positioning model). Placeholder art.

@export var max_range_m: float = 6000.0
@export var ship_colours: Array[Color] = [Color("#c4cad3"), Color("#d98a3d")]
@export var shield_colour: Color = Color("#5b8fd6")
@export var arc_colour: Color = Color(0.36, 0.56, 0.84, 0.18)
@export var volley_colour: Color = Color("#ffd54a")
@export var text_colour: Color = Color("#c4cad3")
@export var volley_seconds: float = 0.35

var _combat: Dictionary = { }
var _arcs: Array = [[], []]
var _volleys: Array[float] = [0.0, 0.0]


## `arcs[side]` lists each weapon's arc name ("forward", "port", ...).
func set_state(combat: Dictionary, arcs: Array) -> void:
	_combat = combat
	_arcs = arcs
	queue_redraw()


## Flashes a volley from `side` toward the other ship.
func flash_volley(side: int) -> void:
	if side >= 0 and side < 2:
		_volleys[side] = volley_seconds
		queue_redraw()


func _process(delta: float) -> void:
	if _volleys[0] > 0.0 or _volleys[1] > 0.0:
		_volleys[0] = maxf(0.0, _volleys[0] - delta)
		_volleys[1] = maxf(0.0, _volleys[1] - delta)
		queue_redraw()


## Screen position of `side`'s ship at `range_m`.
func ship_position(side: int, range_m: float) -> Vector2:
	var span: float = size.x * 0.7 * clampf(range_m / max_range_m, 0.05, 1.0)
	var left: Vector2 = Vector2((size.x - span) / 2.0, size.y / 2.0)
	return left if side == 0 else left + Vector2(span, 0)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color("#0f1115"))
	var sides: Array = _combat.get("sides", [])
	if sides.size() < 2:
		return
	var range_m: float = _combat.get("range_m", 0.0)
	var a: Vector2 = ship_position(0, range_m)
	var b: Vector2 = ship_position(1, range_m)
	draw_dashed_line(a, b, Color("#4b5260"), 1.5, 8.0)
	draw_string(
		get_theme_default_font(),
		(a + b) / 2.0 + Vector2(-30, -10),
		CombatDebugFormat.range_text(range_m),
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		13,
		text_colour,
	)
	for side: int in 2:
		_draw_side(side, sides[side], a if side == 0 else b)
		if _volleys[side] > 0.0:
			draw_line(a if side == 0 else b, b if side == 0 else a, volley_colour, 3.0)


func _draw_side(side: int, data: Dictionary, at: Vector2) -> void:
	var heading: float = deg_to_rad(
		CombatDebugFormat.heading_deg(side, data.get("bearing_deg", 0.0))
	)
	var arcs: Array = _arcs[side] if side < _arcs.size() else []
	for arc: String in arcs:
		_draw_arc(at, heading + deg_to_rad(_arc_centre(arc)))
	var shield_max: float = maxf(data.get("shield_max", 0.0), 0.001)
	var shield: float = clampf(data.get("shield_hp", 0.0) / shield_max, 0.0, 1.0)
	if shield > 0.0:
		draw_arc(at, 46.0, 0.0, TAU, 48, Color(shield_colour, 0.35 + 0.65 * shield), 2.0)
	var hull: PackedVector2Array = PackedVector2Array(
		[Vector2(28, 0), Vector2(-20, -14), Vector2(-12, 0), Vector2(-20, 14)]
	)
	var shape: PackedVector2Array = Transform2D(heading, at) * hull
	draw_colored_polygon(shape, ship_colours[side])
	draw_string(
		get_theme_default_font(),
		at + Vector2(-40, 68),
		CombatDebugFormat.ship_name(side),
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		13,
		text_colour,
	)


func _draw_arc(at: Vector2, centre: float) -> void:
	var half: float = deg_to_rad(35.0)
	var points: PackedVector2Array = PackedVector2Array([at])
	for i: int in 9:
		points.append(at + Vector2.from_angle(centre - half + half * 2.0 * i / 8.0) * 160.0)
	draw_colored_polygon(points, arc_colour)


## Arc centre relative to the bow, degrees (port positive, as the sim uses).
static func _arc_centre(arc: String) -> float:
	match arc:
		"port":
			return 90.0
		"starboard":
			return -90.0
		"aft":
			return 180.0
	return 0.0
