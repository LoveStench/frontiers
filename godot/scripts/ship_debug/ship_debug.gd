class_name ShipDebug
extends Control
## Dev-only deck-plan view of the ship bubble (Stage 2): pause and speeds,
## overlays, damage tools and crew orders. Every rule runs in Rust; this view
## sends commands through SimBridge and draws the snapshots it gets back.

enum Tool {
	SELECT,
	BREACH,
	FIRE,
	CONDUIT,
	DOOR,
	BREAKER,
}

const SPEED_ACTIONS: Array[StringName] = [&"sim_speed_1", &"sim_speed_2", &"sim_speed_3"]
const SPEED_NAMES: Array[String] = ["x1 (1:1, 20 ticks/s)", "x3", "x10", "FF"]

## The sim to show. Left empty (the scene on its own, or in tests), the view
## makes its own bridge.
@export var bridge: SimBridge
@export var scenario: String = "skiff_debug"
@export var max_events: int = 100

var tool: Tool = Tool.SELECT
var breach_size: int = 0
var pending_order: String = ""
var _bridge: SimBridge
var _layout_serial: int = -1
var _layout: Dictionary = { }
var _state: Dictionary = { }
var _crew_names: Array[String] = []
var _room_of_zone: Array[String] = []
var _open_requested: bool = false

@onready var _deck: DeckPlan = %DeckPlan
@onready var _inspector: ShipInspector = %Inspector
@onready var _clock_label: Label = %ShipClockLabel
@onready var _speed_label: Label = %ShipSpeedLabel
@onready var _hash_label: Label = %ShipHashLabel
@onready var _error_label: Label = %ShipErrorLabel
@onready var _event_list: ItemList = %ShipEventList
@onready var _legend: Label = %LegendLabel
@onready var _pause_button: Button = %ShipPauseButton


func _ready() -> void:
	_bridge = bridge if bridge != null else _make_own_bridge()
	_bridge.snapshot_changed.connect(_on_snapshot_changed)
	_bridge.events_added.connect(_on_events_added)
	_bridge.command_failed.connect(
		func(message: String) -> void:
			_error_label.text = message,
	)
	_connect_controls()
	visibility_changed.connect(_ensure_ship)
	_ensure_ship()


func _make_own_bridge() -> SimBridge:
	var own: SimBridge = SimBridge.new()
	own.name = "SimBridge"
	add_child(own)
	return own


func _connect_controls() -> void:
	_pause_button.pressed.connect(toggle_pause)
	for i: int in 3:
		(get_node("%%ShipSpeed%dButton" % i) as Button).pressed.connect(select_speed.bind(i))
	for i: int in ShipDebugFormat.OVERLAY_NAMES.size():
		(get_node("%%Overlay%dButton" % i) as Button).pressed.connect(set_overlay.bind(i))
	for i: int in Tool.size():
		(get_node("%%Tool%dButton" % i) as Button).pressed.connect(set_tool.bind(i))
	for i: int in ShipDebugFormat.BREACH_SIZES.size():
		(get_node("%%Breach%dButton" % i) as Button).pressed.connect(
			func() -> void:
				breach_size = i,
		)
	%RestartButton.pressed.connect(restart_scenario)
	_deck.zone_clicked.connect(on_zone_clicked)
	_deck.door_clicked.connect(on_door_clicked)
	_deck.conduit_clicked.connect(on_conduit_clicked)
	_deck.crew_clicked.connect(select_crew)
	_inspector.crew_selected.connect(select_crew)
	_inspector.order_chosen.connect(
		func(order: String) -> void:
			pending_order = order,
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


## Opens the scenario's bubble if this view is showing and no ship is open.
func _ensure_ship() -> void:
	if is_visible_in_tree() and not _bridge.has_ship() and not _open_requested:
		_open_requested = true
		_bridge.open_scenario(scenario)


func restart_scenario() -> void:
	_error_label.text = ""
	_bridge.open_scenario(scenario)


func toggle_pause() -> void:
	_bridge.set_paused(not _bridge.is_paused())


func select_speed(index: int) -> void:
	_bridge.set_speed(index)
	_bridge.set_paused(false)


func set_overlay(index: int) -> void:
	_deck.overlay = index as ShipDebugFormat.Overlay
	_deck.queue_redraw()
	_update_legend()


func set_tool(index: int) -> void:
	tool = index as Tool
	pending_order = ""


func select_crew(crew: int) -> void:
	_deck.selected_crew = crew
	_deck.queue_redraw()
	_refresh_inspector()


func on_zone_clicked(zone: int) -> void:
	_error_label.text = ""
	if not pending_order.is_empty():
		_issue_order(zone)
		return
	match tool:
		Tool.BREACH:
			_bridge.breach(zone, ShipDebugFormat.BREACH_SIZES[breach_size])
		Tool.FIRE:
			_bridge.start_fire(zone)
	_deck.selected_zone = zone
	_deck.queue_redraw()
	_refresh_inspector()


func on_door_clicked(door: int) -> void:
	var states: PackedInt64Array = _state.get("doors", PackedInt64Array())
	if tool == Tool.DOOR and door < states.size():
		_bridge.set_door(door, (states[door] + 1) % 3)


func on_conduit_clicked(conduit: int) -> void:
	var states: Array = _state.get("conduits", [])
	if conduit >= states.size():
		return
	if tool == Tool.CONDUIT:
		_bridge.set_conduit_intact(conduit, not states[conduit].get("intact", true))
	elif tool == Tool.BREAKER:
		_bridge.set_breaker(conduit, not states[conduit].get("breaker", true))


func _issue_order(zone: int) -> void:
	var order: String = pending_order
	pending_order = ""
	var target: int = zone
	var room: String = ShipDebugFormat.zone_name(_layout, zone)
	if order == "man_post":
		target = _post_in_zone(zone)
		if target < 0:
			_error_label.text = "No post to man in %s." % room
			return
	elif order == "repair":
		target = _damaged_in_zone(zone)
		if target < 0:
			_error_label.text = "Nothing to repair in %s." % room
			return
	_bridge.order_crew(_deck.selected_crew, order, target)


## The first damaged system in `zone`, or -1.
func _damaged_in_zone(zone: int) -> int:
	var systems: Array = _layout.get("systems", [])
	var states: Array = _state.get("systems", [])
	for i: int in mini(systems.size(), states.size()):
		var damaged: bool = states[i].get("health", 0.0) < systems[i].get("health", 0.0)
		if systems[i].get("zone", -1) == zone and damaged:
			return i
	return -1


## The first system with a crew post in `zone`, or -1.
func _post_in_zone(zone: int) -> int:
	var systems: Array = _layout.get("systems", [])
	for i: int in systems.size():
		if systems[i].get("zone", -1) == zone and not String(systems[i].get("post", "")).is_empty():
			return i
	return -1


func _on_snapshot_changed() -> void:
	var per_second: int = _bridge.ticks_per_second()
	_clock_label.text = ShipDebugFormat.format_clock(_bridge.tick(), per_second)
	_speed_label.text = (
		"paused"
		if _bridge.is_paused()
		else "speed: " + SPEED_NAMES[_bridge.speed_index()]
	)
	_pause_button.button_pressed = _bridge.is_paused()
	_hash_label.text = "hash " + _bridge.state_hash_hex()
	if not _bridge.has_ship():
		return
	_open_requested = false
	if _bridge.ship_layout_serial() != _layout_serial:
		_load_layout()
	_state = _bridge.ship_state()
	_deck.set_state(_state)
	_refresh_inspector()


func _load_layout() -> void:
	_layout_serial = _bridge.ship_layout_serial()
	_layout = _bridge.ship_layout()
	_deck.set_layout(_layout)
	_room_of_zone.clear()
	for z: int in (_layout.get("zones", []) as Array).size():
		_room_of_zone.append(ShipDebugFormat.zone_name(_layout, z))
	_event_list.clear()
	_update_legend()


func _refresh_inspector() -> void:
	var zones: Array = _state.get("zones", [])
	var z: int = _deck.selected_zone
	var zone: Dictionary = zones[z] if z >= 0 and z < zones.size() else { }
	_inspector.show_room(_room_of_zone[z] if not zone.is_empty() else "No room selected", zone)
	var crew: Array = _state.get("crew", [])
	_crew_names.clear()
	for c: Dictionary in crew:
		_crew_names.append(c.get("name", "?"))
	_inspector.show_crew(crew, _room_of_zone, _deck.selected_crew)


func _update_legend() -> void:
	var labels: Array[String] = ShipDebugFormat.legend(_deck.overlay)
	_legend.text = "   ".join(
		labels.filter(
			func(s: String) -> bool:
				return not s.is_empty(),
		)
	)


func _on_events_added(events: Array) -> void:
	var per_second: int = _bridge.ticks_per_second()
	var lines: Array[String] = []
	for event: Dictionary in events:
		if int(event.get("ship", 0)) != 0:
			continue
		var line: String = ShipDebugFormat.format_event(event, _layout, _crew_names, per_second)
		if not line.is_empty():
			lines.append(line)
	ItemFeed.prepend(_event_list, lines, max_events)
