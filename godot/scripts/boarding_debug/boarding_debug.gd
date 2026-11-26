class_name BoardingDebug
extends Control
## The boarding toy (Stage 4): your Security Officer boards the raider.
## Each physics frame the view sends the officer's input (WASD, mouse aim,
## fire, reload, weapon, grenade, medkit, use) to the Rust sim, which runs
## the fight at 60 Hz with galaxy time stopped; the view draws what comes back.

## The sim to show. Left empty (the scene on its own, or in tests), the view
## makes its own bridge.
@export var bridge: SimBridge
@export var scenario: String = "skiff_boarding"
@export var max_events: int = 60

var _bridge: SimBridge
var _layout_serial: int = -1
var _layout: Dictionary = { }
var _state: Dictionary = { }
var _enemies: Array = []
var _open_requested: bool = false

@onready var _field: BoardingField = %BoardingField
@onready var _audio: BoardingAudio = %BoardingAudio
@onready var _time: Label = %ShipTimeLabel
@onready var _objective: Label = %ObjectiveLabel
@onready var _health: ProgressBar = %HealthBar
@onready var _shield: ProgressBar = %ShieldBar
@onready var _weapon: Label = %WeaponLabel
@onready var _kit: Label = %KitLabel
@onready var _prompt: Label = %PromptLabel
@onready var _roster: Label = %RosterLabel
@onready var _events: ItemList = %BoardingEventList


func _ready() -> void:
	_bridge = bridge if bridge != null else _make_own_bridge()
	_bridge.snapshot_changed.connect(_on_snapshot_changed)
	_bridge.events_added.connect(_on_events_added)
	%RestartBoardingButton.pressed.connect(restart)
	visibility_changed.connect(_ensure_boarding)
	_ensure_boarding()


func _make_own_bridge() -> SimBridge:
	var own: SimBridge = SimBridge.new()
	own.name = "SimBridge"
	add_child(own)
	return own


## Opens the boarding (running at real time) if this view is showing and none is open.
func _ensure_boarding() -> void:
	if is_visible_in_tree() and not _bridge.has_boarding() and not _open_requested:
		_open_requested = true
		restart()


func restart() -> void:
	_bridge.open_scenario(scenario)
	_bridge.set_speed(0)
	_bridge.set_paused(false)


func _unhandled_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed(&"sim_pause_toggle"):
		_bridge.set_paused(not _bridge.is_paused())
		get_viewport().set_input_as_handled()


func _physics_process(_delta: float) -> void:
	if is_visible_in_tree() and _bridge.has_boarding():
		send_input(read_input())


## The officer's input from the input map and the mouse.
func read_input() -> Dictionary:
	var move: Vector2 = Input.get_vector(
		&"board_move_left",
		&"board_move_right",
		&"board_move_up",
		&"board_move_down",
	)
	var officer: Vector2 = (_state.get("officer", { }) as Dictionary).get("pos", Vector2.ZERO)
	var mouse: Vector2 = _field.to_tiles(_field.get_local_mouse_position())
	var weapon: int = -1
	if Input.is_action_just_pressed(&"board_weapon_1"):
		weapon = 0
	elif Input.is_action_just_pressed(&"board_weapon_2"):
		weapon = 1
	return {
		"move": move,
		"aim": (mouse - officer).angle(),
		"fire": Input.is_action_pressed(&"board_fire"),
		"reload": Input.is_action_just_pressed(&"board_reload"),
		"grenade": Input.is_action_just_pressed(&"board_grenade"),
		"medkit": Input.is_action_just_pressed(&"board_medkit"),
		"use": Input.is_action_just_pressed(&"board_use"),
		"weapon": weapon,
	}


func send_input(input: Dictionary) -> void:
	_bridge.boarding_input(
		input.get("move", Vector2.ZERO),
		input.get("aim", 0.0),
		input.get("fire", false),
		input.get("reload", false),
		input.get("grenade", false),
		input.get("medkit", false),
		input.get("use", false),
		input.get("weapon", -1),
	)


func _on_snapshot_changed() -> void:
	if not _bridge.has_boarding():
		return
	_open_requested = false
	if _bridge.ship_layout_serial() != _layout_serial:
		_layout_serial = _bridge.ship_layout_serial()
		_layout = _bridge.ship_layout()
		_events.clear()
	_state = _bridge.boarding_state()
	_enemies = _state.get("enemies", [])
	var ship: Dictionary = _bridge.ship_state()
	_field.set_data(_layout, ship, _state)
	_show_hud(ship)


func _show_hud(ship: Dictionary) -> void:
	var o: Dictionary = _state.get("officer", { })
	var ticks: int = _bridge.ship_ticks()
	_time.text = "ship time " + ShipDebugFormat \
			.format_clock(ticks, _bridge.ticks_per_second()) \
			.substr(8)
	_objective.text = BoardingDebugFormat.outcome_text(_state.get("outcome", ""))
	_health.value = o.get("health", 0.0) / maxf(o.get("health_max", 1.0), 0.001) * 100.0
	_shield.value = o.get("shield", 0.0) / maxf(o.get("shield_max", 1.0), 0.001) * 100.0
	_weapon.text = BoardingDebugFormat.weapon_text(o)
	_kit.text = "Incendiary (G) %d   ·   Medkit (Q) %d" % [
		o.get("grenades", 0),
		o.get("medkits", 0),
	]
	var doors: PackedInt64Array = ship.get("doors", PackedInt64Array())
	_prompt.text = BoardingDebugFormat.usable_text(_state.get("usable", ""), _layout, doors)
	_roster.text = BoardingDebugFormat.roster_text(_enemies)


func _on_events_added(events: Array) -> void:
	if not _bridge.has_boarding():
		return
	_audio.play_events(events)
	var lines: Array[String] = []
	for event: Dictionary in events:
		var line: String = BoardingDebugFormat.format_event(event, _enemies)
		if not line.is_empty():
			lines.append(line)
	ItemFeed.prepend(_events, lines, max_events)
