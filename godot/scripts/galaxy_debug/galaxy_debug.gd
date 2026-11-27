class_name GalaxyDebug
extends Control
## Dev-only galaxy god view (Stages 5-6): the generated galaxy with its regions,
## lanes, chokepoints, water worlds and trade ships; a system inspector with
## each world's market; economy health; the §14b rule checks; and the run controls (clock, pause and speeds, seed, reroll,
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
var _economy_serial: int = -1
var _economy: Dictionary = { }
var _goods: Array = []
var _system: int = -1
var _world: int = -1
var _trader: int = -1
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
	visibility_changed.connect(
		func() -> void:
			if is_visible_in_tree() and _bridge.has_snapshot():
				_on_snapshot_changed(),
	)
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
	_map.trader_selected.connect(_show_trader)
	%TradersCheck.toggled.connect(
		func(on: bool) -> void:
			_map.show_traders = on,
	)
	%ShortagesCheck.toggled.connect(
		func(on: bool) -> void:
			_map.show_shortages = on,
	)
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
	# Hidden (behind the trade screen or another tab), skip the costly
	# economy rebuild; visibility_changed catches up when it is shown.
	if is_visible_in_tree() and _bridge.economy_serial() != _economy_serial:
		_economy_serial = _bridge.economy_serial()
		_show_economy(_bridge.economy_state())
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
	_goods = _bridge.goods()
	_economy_serial = -1
	_show_system(-1)
	_show_trader(-1)


## Refreshes everything that shows markets or traders.
func _show_economy(economy: Dictionary) -> void:
	_economy = economy
	_map.set_economy(economy)
	%TradeLabel.text = GalaxyDebugFormat.trade_summary(economy)
	%HealthText.text = "\n".join(GalaxyDebugFormat.health_lines(economy))
	_show_market()
	_show_trader(_trader)


## Fills the inspector for a system, or a hint when nothing is selected.
func _show_system(system: int) -> void:
	_system = system
	_world = _first_world(system)
	_fill_world_tabs()
	_show_market()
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


func _first_world(system: int) -> int:
	var worlds: Array = _galaxy.get("worlds", [])
	for w: int in worlds.size():
		if worlds[w].get("system", -1) == system:
			return w
	return -1


## One button per world in the selected system.
func _fill_world_tabs() -> void:
	var tabs: Container = %WorldTabs
	for child: Node in tabs.get_children():
		child.queue_free()
	var worlds: Array = _galaxy.get("worlds", [])
	for w: int in worlds.size():
		if worlds[w].get("system", -1) != _system:
			continue
		var button: Button = Button.new()
		button.text = GalaxyDebugFormat.world_label(w, _galaxy)
		button.toggle_mode = true
		button.button_pressed = w == _world
		button.set_meta(&"world", w)
		button.pressed.connect(_select_world.bind(w))
		tabs.add_child(button)


func _select_world(world: int) -> void:
	_world = world
	for child: Node in %WorldTabs.get_children():
		var button: Button = child as Button
		button.button_pressed = button.get_meta(&"world", -1) == world
	_show_market()


## The selected world's market table.
func _show_market() -> void:
	var markets: Array = _economy.get("markets", [])
	if _world < 0 or _world >= markets.size():
		%MarketInfo.text = ""
		(%MarketText as RichTextLabel).text = ""
		return
	var market: Dictionary = markets[_world]
	%MarketInfo.text = GalaxyDebugFormat.market_summary(market, _goods)
	var cells: Array[String] = ["Good", "Stock", "Price", "Trend"]
	for row: Dictionary in GalaxyDebugFormat.market_rows(market, _goods):
		var name: String = row["name"] + (" · short" if row["short"] else "")
		var colour: String = "#ff8a7a" if row["short"] else "#e6e8eb"
		for cell: String in [name, str(row["stock"]), str(row["price"]), row["trend"]]:
			cells.append("[color=%s]%s[/color]" % [colour, cell])
	var body: String = "".join(
		cells.map(
			func(c: String) -> String:
				return "[cell]%s[/cell]" % c,
		)
	)
	(%MarketText as RichTextLabel).text = "[table=4]%s[/table]" % body


## What the selected ship is doing, or a hint.
func _show_trader(trader: int) -> void:
	_trader = trader
	var traders: Array = _economy.get("traders", [])
	if trader < 0 or trader >= traders.size():
		%ShipTitle.text = "No ship selected"
		%ShipText.text = "Click a trade ship on the map."
		return
	%ShipTitle.text = GalaxyDebugFormat.trader_name(trader, traders[trader])
	%ShipText.text = "\n".join(GalaxyDebugFormat.trader_lines(traders[trader], _galaxy, _goods))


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
