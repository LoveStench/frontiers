class_name SimDebug
extends Control
## Dev-only debug view of the Stage 1 toy sim: clock, pause and speeds, state
## hash, seed entry, save/load and an event feed. Shows sim output only; every
## rule lives in Rust behind SimBridge.

const SPEED_NAMES: Array[String] = ["x1", "x3", "x10", "FF"]
const TOY_KINDS: Array[String] = ["met", "border"]
const SPEED_ACTIONS: Array[StringName] = [
	&"sim_speed_1",
	&"sim_speed_2",
	&"sim_speed_3",
	&"sim_speed_4",
]

## The sim to show. Left empty (the scene on its own, or in tests), the view
## makes its own bridge.
@export var bridge: SimBridge
@export var save_path: String = "user://quicksave.frsave"
@export var max_events: int = 100

var _last_event_count: int = 0
var _last_seed: String = ""
var _first_snapshot_seen: bool = false
var _bridge: SimBridge

@onready var _clock_label: Label = %ClockLabel
@onready var _speed_label: Label = %SpeedLabel
@onready var _hash_label: Label = %HashLabel
@onready var _seed_edit: LineEdit = %SeedEdit
@onready var _error_label: Label = %ErrorLabel
@onready var _status_label: Label = %StatusLabel
@onready var _event_list: ItemList = %EventList
@onready var _pause_button: Button = %PauseButton
@onready var _speed_buttons: Array[Button] = [
	%SpeedX1Button,
	%SpeedX3Button,
	%SpeedX10Button,
	%SpeedFFButton,
]


func _ready() -> void:
	_bridge = bridge if bridge != null else _make_own_bridge()
	_bridge.snapshot_changed.connect(_on_snapshot_changed)
	_bridge.events_added.connect(_on_events_added)
	_bridge.command_failed.connect(_on_command_failed)
	_bridge.game_saved.connect(_on_game_saved)
	_pause_button.pressed.connect(toggle_pause)
	for i: int in _speed_buttons.size():
		_speed_buttons[i].pressed.connect(select_speed.bind(i))
	%NewGameButton.pressed.connect(_on_new_game_pressed)
	%SaveButton.pressed.connect(_on_save_pressed)
	%LoadButton.pressed.connect(_on_load_pressed)


func _make_own_bridge() -> SimBridge:
	var own: SimBridge = SimBridge.new()
	own.name = "SimBridge"
	add_child(own)
	return own


func _unhandled_input(event: InputEvent) -> void:
	if not is_visible_in_tree():
		return
	if event.is_action_pressed(&"sim_pause_toggle"):
		toggle_pause()
		get_viewport().set_input_as_handled()
		return
	for i: int in SPEED_ACTIONS.size():
		if event.is_action_pressed(SPEED_ACTIONS[i]):
			select_speed(i)
			get_viewport().set_input_as_handled()
			return


## Pauses a running sim or resumes a paused one.
func toggle_pause() -> void:
	_bridge.set_paused(not _bridge.is_paused())


## Sets speed `index` (0 = x1 ... 3 = fast-forward) and resumes.
func select_speed(index: int) -> void:
	_bridge.set_speed(index)
	_bridge.set_paused(false)


## "Day 12, 07:00"
static func format_clock(day: int, hour: int) -> String:
	return "Day %d, %02d:00" % [day, hour]


## One event line for the feed. Unknown kinds are shown raw.
static func format_event(event: Dictionary) -> String:
	var prefix: String = "#%d  %s  " % [
		event.get("id", 0),
		format_clock(event.get("day", 0), event.get("hour", 0)),
	]
	match event.get("kind", ""):
		"met":
			return prefix + "Drifter %d met Drifter %d" % [event.get("a", 0), event.get("b", 0)]
		"border":
			var direction: String = "east" if event.get("eastward", false) else "west"
			return prefix + "Drifter %d crossed the border heading %s" % [
				event.get("drifter", 0),
				direction,
			]
	return prefix + str(event.get("kind", "?"))


func _on_snapshot_changed() -> void:
	_clock_label.text = format_clock(_bridge.day(), _bridge.hour_of_day())
	_hash_label.text = "State hash: " + _bridge.state_hash_hex()
	var speed: String = SPEED_NAMES[_bridge.speed_index()]
	_speed_label.text = "paused" if _bridge.is_paused() else "speed: " + speed
	_pause_button.button_pressed = _bridge.is_paused()
	_sync_seed_and_feed()
	if not _first_snapshot_seen:
		_first_snapshot_seen = true
		# The export smoke test runs with --verbose and looks for this line.
		print_verbose("SimDebug: first snapshot, hash %s" % _bridge.state_hash_hex())


## Refreshes the seed box and clears the feed when a different run starts.
func _sync_seed_and_feed() -> void:
	var seed_string: String = _bridge.seed_string()
	var count: int = _bridge.event_count()
	if seed_string != _last_seed or count < _last_event_count:
		_event_list.clear()
	if seed_string != _last_seed and not _seed_edit.has_focus():
		_seed_edit.text = seed_string
	_last_seed = seed_string
	_last_event_count = count


## Toy-world events only; ship events belong to the Ship tab.
func _on_events_added(events: Array) -> void:
	var lines: Array[String] = []
	for event: Dictionary in events:
		if event.get("kind", "") in TOY_KINDS:
			lines.append(format_event(event))
	ItemFeed.prepend(_event_list, lines, max_events)


func _on_command_failed(message: String) -> void:
	_error_label.text = message


func _on_game_saved(path: String) -> void:
	_status_label.text = "Saved to " + path


func _on_new_game_pressed() -> void:
	_error_label.text = ""
	_bridge.new_game(_seed_edit.text)


func _on_save_pressed() -> void:
	_error_label.text = ""
	_bridge.save_game(ProjectSettings.globalize_path(save_path))


func _on_load_pressed() -> void:
	_error_label.text = ""
	_status_label.text = "Loaded " + save_path
	_bridge.load_game(ProjectSettings.globalize_path(save_path))
