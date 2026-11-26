class_name CombatDebug
extends Control
## Dev-only combat view (Stage 3): your Skiff against a bot-run raider.
## Orders for side 0 go through SimBridge like any input source; the mode
## button switches the bubble between full fidelity and abstract stepping
## mid-fight. Every rule runs in Rust.

const SPEED_ACTIONS: Array[StringName] = [&"sim_speed_1", &"sim_speed_2", &"sim_speed_3"]

## The sim to show. Left empty (the scene on its own, or in tests), the view
## makes its own bridge.
@export var bridge: SimBridge
@export var scenario: String = "skiff_duel"
@export var max_events: int = 100

var _bridge: SimBridge
var _layout_serial: int = -1
var _layouts: Array = []
var _crew_totals: Array[int] = [0, 0]
var _open_requested: bool = false

@onready var _plot: SpacePlot = %SpacePlot
@onready var _decks: Array[DeckPlan] = [%OurDeck, %EnemyDeck]
@onready var _panels: Array[CombatSidePanel] = [%OurPanel, %EnemyPanel]
@onready var _clock: Label = %CombatClockLabel
@onready var _speed: Label = %CombatSpeedLabel
@onready var _mode: Label = %ModeLabel
@onready var _mode_button: Button = %ModeButton
@onready var _hash: Label = %CombatHashLabel
@onready var _outcome: Label = %OutcomeLabel
@onready var _events: ItemList = %CombatEventList
@onready var _error: Label = %CombatErrorLabel


func _ready() -> void:
	_bridge = bridge if bridge != null else _make_own_bridge()
	_bridge.snapshot_changed.connect(_on_snapshot_changed)
	_bridge.events_added.connect(_on_events_added)
	_bridge.command_failed.connect(
		func(message: String) -> void:
			_error.text = message,
	)
	_connect_controls()
	visibility_changed.connect(_ensure_fight)
	_ensure_fight()


func _make_own_bridge() -> SimBridge:
	var own: SimBridge = SimBridge.new()
	own.name = "SimBridge"
	add_child(own)
	return own


func _connect_controls() -> void:
	%CombatPauseButton.pressed.connect(toggle_pause)
	for i: int in 3:
		(get_node("%%CombatSpeed%dButton" % i) as Button).pressed.connect(select_speed.bind(i))
	_mode_button.pressed.connect(toggle_mode)
	%RestartFightButton.pressed.connect(restart_fight)
	var ours: CombatSidePanel = _panels[0]
	ours.split_changed.connect(
		func(g: int, t: int, s: int) -> void:
			_bridge.set_split(0, g, t, s),
	)
	ours.range_chosen.connect(
		func(r: String) -> void:
			_bridge.set_range_order(0, r),
	)
	ours.facing_chosen.connect(
		func(f: String) -> void:
			_bridge.set_facing(0, f),
	)
	ours.fire_chosen.connect(
		func(f: bool) -> void:
			_bridge.set_fire(0, f),
	)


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


## Opens the duel if this view is showing and no fight is open.
func _ensure_fight() -> void:
	if is_visible_in_tree() and not _bridge.has_combat() and not _open_requested:
		_open_requested = true
		_bridge.open_scenario(scenario)


func restart_fight() -> void:
	_error.text = ""
	_bridge.open_scenario(scenario)


func toggle_pause() -> void:
	_bridge.set_paused(not _bridge.is_paused())


func select_speed(index: int) -> void:
	_bridge.set_speed(index)
	_bridge.set_paused(false)


func toggle_mode() -> void:
	_bridge.set_abstract(not _bridge.is_abstract())


func _on_snapshot_changed() -> void:
	_clock.text = ShipDebugFormat.format_clock(_bridge.tick(), _bridge.ticks_per_second())
	_speed.text = (
		"paused"
		if _bridge.is_paused()
		else "speed: " + ["x1", "x3", "x10", "FF"][_bridge.speed_index()]
	)
	_hash.text = "hash " + _bridge.state_hash_hex()
	var abstract_mode: bool = _bridge.is_abstract()
	_mode.text = "Abstract (1 s steps)" if abstract_mode else "Full fidelity (20 Hz)"
	_mode_button.text = "Switch to full fidelity" if abstract_mode else "Switch to abstract"
	if not _bridge.has_combat():
		return
	_open_requested = false
	if _bridge.ship_layout_serial() != _layout_serial:
		_load_layouts()
	_show_fight(_bridge.combat_state())


func _load_layouts() -> void:
	_layout_serial = _bridge.ship_layout_serial()
	_layouts = [_bridge.ship_layout_of(0), _bridge.ship_layout_of(1)]
	for i: int in 2:
		_decks[i].set_layout(_layouts[i])
	_events.clear()


func _show_fight(combat: Dictionary) -> void:
	var sides: Array = combat.get("sides", [])
	var arcs: Array = [[], []]
	for i: int in mini(2, sides.size()):
		var state: Dictionary = _bridge.ship_state_of(i)
		_decks[i].set_state(state)
		_crew_totals[i] = (state.get("crew", []) as Array).size()
		_panels[i].show_side(CombatDebugFormat.ship_name(i), sides[i], _layouts[i], _crew_totals[i])
		arcs[i] = _weapon_arcs(_layouts[i])
	_plot.set_state(combat, arcs)
	_outcome.text = CombatDebugFormat.outcome_text(combat.get("outcome", -1))


static func _weapon_arcs(layout: Dictionary) -> Array[String]:
	var out: Array[String] = []
	for s: Dictionary in layout.get("systems", []):
		if not String(s.get("arc", "")).is_empty():
			out.append(s.get("arc"))
	return out


func _on_events_added(events: Array) -> void:
	var lines: Array[String] = []
	for event: Dictionary in events:
		if event.get("kind", "") == "volley_fired":
			_plot.flash_volley(event.get("ship", 0))
		var line: String = CombatDebugFormat.format_event(event, _layouts)
		if not line.is_empty():
			lines.append(line)
	ItemFeed.prepend(_events, lines, max_events)
