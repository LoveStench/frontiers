class_name CombatSidePanel
extends VBoxContainer
## One ship's side of the fight: hull, shield, crew, weapons, and (when
## `editable`) the energy split and order buttons. The enemy's panel is the
## same scene with `editable` off, showing the bot's orders instead.

signal split_changed(guns: int, thrusters: int, shields: int)
signal range_chosen(order: String)
signal facing_chosen(facing: String)
signal fire_chosen(at_will: bool)

const RANGES: Array[String] = ["close", "hold", "open"]
const FACINGS: Array[String] = ["bow", "port", "starboard", "stern"]

@export var editable: bool = true

@onready var _title: Label = %SideTitle
@onready var _controller: Label = %ControllerLabel
@onready var _hull_bar: ProgressBar = %HullBar
@onready var _shield_bar: ProgressBar = %ShieldBar
@onready var _crew: Label = %CrewLabel
@onready var _weapons: Label = %WeaponsLabel
@onready var _orders_summary: Label = %OrdersSummary
@onready var _controls: VBoxContainer = %Controls
@onready var _sliders: Array[HSlider] = [%GunsSlider, %ThrustersSlider, %ShieldsSlider]
@onready var _range_buttons: Array[Button] = [%CloseButton, %HoldButton, %OpenButton]
@onready var _facing_buttons: Array[Button] = [
	%BowButton,
	%PortButton,
	%StarboardButton,
	%SternButton,
]
@onready var _fire_buttons: Array[Button] = [%AtWillButton, %HoldFireButton]


func _ready() -> void:
	_controls.visible = editable
	_orders_summary.visible = not editable
	for slider: HSlider in _sliders:
		slider.value_changed.connect(
			func(_v: float) -> void:
				_emit_split(),
		)
	for i: int in RANGES.size():
		_range_buttons[i].pressed.connect(
			func() -> void:
				range_chosen.emit(RANGES[i]),
		)
	for i: int in FACINGS.size():
		_facing_buttons[i].pressed.connect(
			func() -> void:
				facing_chosen.emit(FACINGS[i]),
		)
	_fire_buttons[0].pressed.connect(
		func() -> void:
			fire_chosen.emit(true),
	)
	_fire_buttons[1].pressed.connect(
		func() -> void:
			fire_chosen.emit(false),
	)


func _emit_split() -> void:
	split_changed.emit(int(_sliders[0].value), int(_sliders[1].value), int(_sliders[2].value))


## "Split 40 / 20 / 40 · range: close · facing: bow · fire at will".
static func orders_text(side: Dictionary) -> String:
	var split: PackedInt64Array = side.get("split", PackedInt64Array([0, 0, 0]))
	var fire: String = "fire at will" if side.get("fire", true) else "hold fire"
	return "Split %d / %d / %d · range: %s · facing: %s · %s" % [
		split[0],
		split[1],
		split[2],
		side.get("range", ""),
		side.get("facing", ""),
		fire,
	]


## "Mass driver: 70% · ammo 14" lines, one per weapon.
static func weapons_text(side: Dictionary, layout: Dictionary) -> String:
	var lines: Array[String] = []
	for w: Dictionary in side.get("weapons", []):
		var name: String = ShipDebugFormat.item_id(layout, "systems", w.get("system", -1))
		var ammo: int = w.get("ammo", -1)
		var ammo_text: String = "" if ammo < 0 else " · ammo %d" % ammo
		lines.append("%s: %d%% charged%s" % [name, roundi(w.get("charge", 0.0) * 100.0), ammo_text])
	return "\n".join(lines) if not lines.is_empty() else "No weapons"


func show_side(title: String, side: Dictionary, layout: Dictionary, crew_total: int) -> void:
	_title.text = title
	_controller.text = "input: %s" % CombatDebugFormat.CONTROLLER_NAMES.get(
		side.get("controller", ""),
		"?",
	)
	_hull_bar.value = side.get("hull", 0.0) * 100.0
	var shield_max: float = maxf(side.get("shield_max", 0.0), 0.001)
	_shield_bar.value = side.get("shield_hp", 0.0) / shield_max * 100.0
	_crew.text = "Crew %d/%d" % [side.get("crew_alive", 0), crew_total]
	_weapons.text = weapons_text(side, layout)
	_orders_summary.text = orders_text(side)
	_sync_controls(side)


## Shows the current orders on the controls without re-sending them.
func _sync_controls(side: Dictionary) -> void:
	var split: PackedInt64Array = side.get("split", PackedInt64Array([0, 0, 0]))
	for i: int in _sliders.size():
		if not _sliders[i].has_focus():
			_sliders[i].set_value_no_signal(split[i])
	for i: int in RANGES.size():
		_range_buttons[i].set_pressed_no_signal(RANGES[i] == side.get("range", ""))
	for i: int in FACINGS.size():
		_facing_buttons[i].set_pressed_no_signal(FACINGS[i] == side.get("facing", ""))
	_fire_buttons[0].set_pressed_no_signal(side.get("fire", true))
	_fire_buttons[1].set_pressed_no_signal(not side.get("fire", true))
