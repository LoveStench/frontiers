class_name GalaxyDebug
extends Control
## Dev-only galaxy god view (Stage 5): the generated galaxy with its regions,
## lanes, chokepoints and water worlds; a system inspector; the §14b rule
## checks; and the run controls (clock, pause and speeds, seed, reroll,
## save/load, state hash). Shows sim output only; every rule lives in Rust
## behind SimBridge.

const SPEED_NAMES: Array[String] = ["x1", "x3", "x10", "FF"]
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

var _last_seed: String = ""
var _galaxy_serial: int = -1
var _galaxy: Dictionary = { }
var _first_snapshot_seen: bool = false
var _bridge: SimBridge

@onready var _map: GalaxyMap = %GalaxyMap
@onready var _clock_label: Label = %ClockLabel
@onready var _speed_label: Label = %SpeedLabel
@onready var _hash_label: Label = %HashLabel
@onready var _seed_edit: LineEdit = %SeedEdit
@onready var _error_label: Label = %ErrorLabel
@onready var _status_label: Label = %StatusLabel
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
	_bridge.command_failed.connect(_on_command_failed)
	_bridge.game_saved.connect(_on_game_saved)
	_pause_button.pressed.connect(toggle_pause)
	for i: int in _speed_buttons.size():
		_speed_buttons[i].pressed.connect(select_speed.bind(i))
	%NewGameButton.pressed.connect(_on_new_game_pressed)
	%RerollButton.pressed.connect(reroll)
	%SaveButton.pressed.connect(_on_save_pressed)
	%LoadButton.pressed.connect(_on_load_pressed)
	_map.system_selected.connect(_show_system)
	%RegionsCheck.toggled.connect(
		func(on: bool) -> void:
			_map.show_regions = on,
	)
	%HoursCheck.toggled.connect(
		func(on: bool) -> void:
			_map.show_lane_hours = on,
	)
	%TypesCheck.toggled.connect(
		func(on: bool) -> void:
			_map.show_world_types = on,
	)
	%NamesCheck.toggled.connect(
		func(on: bool) -> void:
			_map.show_names = on,
	)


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


## Starts a new galaxy from a random seed number with the current shape.
func reroll() -> void:
	_error_label.text = ""
	var number: int = (randi() << 32) | randi()
	_bridge.new_game(_bridge.seed_for_number(number))


func _on_snapshot_changed() -> void:
	_clock_label.text = GalaxyDebugFormat.format_clock(_bridge.day(), _bridge.hour_of_day())
	_hash_label.text = "State hash: " + _bridge.state_hash_hex()
	var speed: String = SPEED_NAMES[_bridge.speed_index()]
	_speed_label.text = "paused" if _bridge.is_paused() else "speed: " + speed
	_pause_button.button_pressed = _bridge.is_paused()
	_sync_seed()
	if _bridge.galaxy_serial() != _galaxy_serial:
		_galaxy_serial = _bridge.galaxy_serial()
		_show_galaxy(_bridge.galaxy_state(), _bridge.galaxy_rules())
	if not _first_snapshot_seen:
		_first_snapshot_seen = true
		# The export smoke test runs with --verbose and looks for this line.
		print_verbose("GalaxyDebug: first snapshot, hash %s" % _bridge.state_hash_hex())


func _sync_seed() -> void:
	var seed_string: String = _bridge.seed_string()
	if seed_string != _last_seed and not _seed_edit.has_focus():
		_seed_edit.text = seed_string
	_last_seed = seed_string


func _show_galaxy(galaxy: Dictionary, rules: Array) -> void:
	_galaxy = galaxy
	_map.set_galaxy(galaxy)
	%StatsLabel.text = GalaxyDebugFormat.galaxy_stats(galaxy)
	%RulesSummary.text = GalaxyDebugFormat.rules_summary(rules)
	var lines: Array[String] = []
	for rule: Dictionary in rules:
		var colour: String = "#7fd08a" if rule.get("pass", false) else "#ff6b5a"
		lines.append("[color=%s]%s[/color]" % [colour, GalaxyDebugFormat.rule_line(rule)])
	(%RulesText as RichTextLabel).text = "\n".join(lines)
	%RegionsText.text = "\n".join(GalaxyDebugFormat.region_lines(galaxy))
	_show_system(-1)


## Fills the inspector for a system, or a hint when nothing is selected.
func _show_system(system: int) -> void:
	if system < 0 or system >= _galaxy.get("systems", []).size():
		%SystemName.text = "No system selected"
		%SystemInfo.text = "Click a system on the map."
		%SystemDetail.text = ""
		return
	var s: Dictionary = _galaxy["systems"][system]
	var title: String = s.get("name", "")
	if s.get("chokepoint", false):
		title += "  ·  chokepoint"
	%SystemName.text = title
	%SystemInfo.text = GalaxyDebugFormat.system_subtitle(system, _galaxy)
	var worlds: Array[String] = GalaxyDebugFormat.world_lines(system, _galaxy)
	var lanes: Array[String] = GalaxyDebugFormat.lane_lines(system, _galaxy)
	%SystemDetail.text = "Worlds\n%s\n\nLanes\n%s" % ["\n".join(worlds), "\n".join(lanes)]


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
