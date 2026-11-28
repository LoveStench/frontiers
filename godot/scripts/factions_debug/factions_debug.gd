class_name FactionsDebug
extends Control
## Dev-only Factions tab (Stage 8a): pick a faction to see the map shaded by
## how old its news of each system is (green fresh, red stale, no ring:
## unknown), what it believes about a clicked system's worlds next to the
## truth, and the chronicle. Shows sim output only.

## The sim to show. Left empty (the scene on its own, or in tests), the
## view makes its own bridge.
@export var bridge: SimBridge

## Real seconds between refreshes at most (the sim may change every frame
## at fast-forward; a dev view need not keep up with every hour).
@export var refresh_seconds: float = 0.25

var faction: int = 0
var _since_refresh: float = 0.0
var _pending: bool = false
var _chronicle_key: String = ""
var _bridge: SimBridge
var _galaxy_serial: int = -1
var _factions_serial: int = -1
var _galaxy: Dictionary = { }
var _state: Dictionary = { }
var _goods: Array = []

@onready var _map: GalaxyMap = %FactionsMap
@onready var _picker: OptionButton = %FactionPicker
@onready var _summary: Label = %FactionSummary
@onready var _world_lines: Label = %BeliefLines
@onready var _chronicle: RichTextLabel = %ChronicleList


func _ready() -> void:
	_bridge = bridge if bridge != null else _make_own_bridge()
	_bridge.snapshot_changed.connect(_on_snapshot_changed)
	_picker.item_selected.connect(select_faction)
	_map.system_selected.connect(
		func(_s: int) -> void:
			_show_selected(),
	)
	_map.show_traders = false


func _make_own_bridge() -> SimBridge:
	var own: SimBridge = SimBridge.new()
	own.name = "SimBridge"
	add_child(own)
	return own


func _unhandled_input(event: InputEvent) -> void:
	if not is_visible_in_tree():
		return
	if event.is_action_pressed(&"sim_pause_toggle"):
		_bridge.set_paused(not _bridge.is_paused())
		get_viewport().set_input_as_handled()
		return
	for i: int in GalaxyDebug.SPEED_ACTIONS.size():
		if event.is_action_pressed(GalaxyDebug.SPEED_ACTIONS[i]):
			_bridge.set_speed(i)
			_bridge.set_paused(false)
			get_viewport().set_input_as_handled()
			return


func select_faction(index: int) -> void:
	faction = index
	_show()


func _process(delta: float) -> void:
	_since_refresh += delta
	if _pending and _since_refresh >= refresh_seconds:
		_refresh()


func _on_snapshot_changed() -> void:
	if not is_visible_in_tree():
		return
	_pending = true
	if _since_refresh >= refresh_seconds:
		_refresh()


func _refresh() -> void:
	_pending = false
	_since_refresh = 0.0
	if _bridge.galaxy_serial() != _galaxy_serial:
		_galaxy_serial = _bridge.galaxy_serial()
		_galaxy = _bridge.galaxy_state()
		_goods = _bridge.goods()
		_map.set_galaxy(_galaxy)
		_factions_serial = -1
	if _bridge.factions_serial() != _factions_serial:
		_factions_serial = _bridge.factions_serial()
		_state = _bridge.factions_state()
		_sync_picker()
		_show()


func _sync_picker() -> void:
	var factions: Array = _state.get("factions", [])
	if _picker.item_count == factions.size():
		return
	_picker.clear()
	for f: Dictionary in factions:
		_picker.add_item(f.get("name", "?"))
	faction = clampi(faction, 0, maxi(factions.size() - 1, 0))
	if factions.size() > 0:
		_picker.select(faction)


func _show() -> void:
	var factions: Array = _state.get("factions", [])
	if factions.is_empty():
		return
	var f: Dictionary = factions[faction]
	var today: int = _bridge.day()
	var names: Array[String] = FactionsDebugFormat.names(_state)
	_summary.text = "\n".join(
		[
			FactionsDebugFormat.summary(f, names),
			FactionsDebugFormat.military(f, _galaxy, names),
			FactionsDebugFormat.pirates_line(_state.get("pirates", []), _galaxy),
		]
	)
	_map.system_tints = FactionsDebugFormat.tints(f, _galaxy, today)
	_show_selected()
	_show_chronicle(_state.get("chronicle", []))


## Rebuilds the chronicle list only when its entries changed.
func _show_chronicle(lines: Array) -> void:
	var key: String = "%d:%s" % [lines.size(), str(lines.back()) if not lines.is_empty() else ""]
	if key == _chronicle_key:
		return
	_chronicle_key = key
	var names: Array[String] = FactionsDebugFormat.names(_state)
	var shown: Array[String] = []
	for i: int in range(lines.size() - 1, -1, -1):
		shown.append(FactionsDebugFormat.chronicle_line(lines[i], _galaxy, names))
	# Newest first, one paragraph each, wrapped at words.
	_chronicle.text = "\n".join(shown)


func _show_selected() -> void:
	var factions: Array = _state.get("factions", [])
	if factions.is_empty() or _map.selected < 0:
		_world_lines.text = "Click a system to compare belief with truth."
		return
	var lines: Array[String] = []
	var worlds: Array = _galaxy.get("worlds", [])
	for w: int in worlds.size():
		if worlds[w].get("system", -1) == _map.selected:
			lines.append_array(
				FactionsDebugFormat.world_lines(
					w,
					factions[faction],
					_bridge.market_state(w),
					_galaxy,
					_goods,
					_bridge.day(),
					_state,
				)
			)
	_world_lines.text = "\n".join(lines)
