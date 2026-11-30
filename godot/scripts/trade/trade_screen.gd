class_name TradeScreen
extends VBoxContainer
## The player's screen (Stage 7): top bar (where you are, clock, pause and
## speeds, credits, hold) over the trade map or the market. Turns the
## views' requests into SimBridge orders, shows refusals and plays cues.
## Every rule lives in Rust; this only shows sim output.

const SPEED_ACTIONS: Array[StringName] = [
	&"sim_speed_1",
	&"sim_speed_2",
	&"sim_speed_3",
	&"sim_speed_4",
]
const SPEED_NAMES: Array[String] = ["x1", "x3", "x10", "FF"]
## Real seconds per game hour at x1 with no bubble (DESIGN.md §5e).
const SECONDS_PER_HOUR_AT_X1: float = 60.0

## The sim to show. Left empty (the scene on its own, or in tests), the
## screen makes its own bridge.
@export var bridge: SimBridge
## Real seconds between economy refreshes at most (fast-forward changes the
## economy every frame; x1-x10 change it once a game hour).
@export var economy_refresh_seconds: float = 0.1

var _bridge: SimBridge
var _galaxy_serial: int = -1
var _galaxy: Dictionary = { }
var _economy_serial: int = -1
var _goods: Array = []
var _hour: int = -1
var _since_hour: float = 0.0
var _player_trader: int = -1
var _since_economy: float = 0.0
var _economy_pending: bool = false

@onready var trade_map: TradeMap = %TradeMap
@onready var market: MarketView = %MarketView
@onready var audio: TradeAudio = %TradeAudio
@onready var raid_banner: RaidBanner = %RaidBanner
@onready var toll_card: TollCard = %TollCard
@onready var _map_button: Button = %MapButton
@onready var _market_button: Button = %MarketButton
@onready var _location: Label = %LocationLabel
@onready var _clock: Label = %TradeClockLabel
@onready var _pause_button: Button = %TradePauseButton
@onready var _speed_buttons: Array[Button] = [
	%TradeX1Button,
	%TradeX3Button,
	%TradeX10Button,
	%TradeFFButton,
]
@onready var _credits: Label = %CreditsLabel
@onready var _hold: Label = %HoldLabel
@onready var _error: Label = %TradeErrorLabel


func _ready() -> void:
	_bridge = bridge if bridge != null else _make_own_bridge()
	_bridge.snapshot_changed.connect(_on_snapshot_changed)
	_bridge.events_added.connect(_on_events_added)
	_bridge.command_failed.connect(_on_command_failed)
	_map_button.pressed.connect(show_map)
	_market_button.pressed.connect(show_market)
	_pause_button.pressed.connect(toggle_pause)
	toll_card.answered.connect(answer_toll)
	for i: int in _speed_buttons.size():
		_speed_buttons[i].pressed.connect(select_speed.bind(i))
	trade_map.travel_requested.connect(travel_to)
	trade_map.stop_requested.connect(
		func() -> void:
			_bridge.stop_travel(),
	)
	market.quote_fn = func(w: int, g: int, q: int, s: bool) -> Dictionary:
		return _bridge.quote(w, g, q, s)
	market.fly_requested.connect(
		func(w: int) -> void:
			travel_to(_bridge.player_state().get("docked", -1), w),
	)
	market.buy_requested.connect(
		func(w: int, g: int, q: int) -> void:
			_order(
				func() -> void:
					_bridge.buy(w, g, q),
			),
	)
	market.sell_requested.connect(
		func(w: int, g: int, q: int) -> void:
			_order(
				func() -> void:
					_bridge.sell(w, g, q),
			),
	)
	show_map()


func _make_own_bridge() -> SimBridge:
	var own: SimBridge = SimBridge.new()
	own.name = "SimBridge"
	add_child(own)
	return own


func _process(delta: float) -> void:
	_since_economy += delta
	if _economy_pending and _since_economy >= economy_refresh_seconds:
		_refresh_economy()
	if not is_visible_in_tree() or _bridge.is_paused():
		return
	var speed: int = _bridge.speed_index()
	var per_hour: float = SECONDS_PER_HOUR_AT_X1 / [1.0, 3.0, 10.0, 1000.0][speed]
	_since_hour += delta
	trade_map.canvas.hour_fraction = clampf(_since_hour / per_hour, 0.0, 1.0)


func _unhandled_input(event: InputEvent) -> void:
	if not is_visible_in_tree():
		return
	var handled: bool = true
	if event.is_action_pressed(&"sim_pause_toggle"):
		toggle_pause()
	elif event.is_action_pressed(&"trade_show_map"):
		show_map()
	elif event.is_action_pressed(&"trade_show_market"):
		show_market()
	else:
		handled = false
		for i: int in SPEED_ACTIONS.size():
			if event.is_action_pressed(SPEED_ACTIONS[i]):
				select_speed(i)
				handled = true
	if handled:
		get_viewport().set_input_as_handled()


func show_map() -> void:
	trade_map.visible = true
	market.visible = false
	_map_button.button_pressed = true
	_market_button.button_pressed = false


func show_market() -> void:
	trade_map.visible = false
	market.visible = true
	_map_button.button_pressed = false
	_market_button.button_pressed = true


func toggle_pause() -> void:
	_bridge.set_paused(not _bridge.is_paused())


func select_speed(index: int) -> void:
	_bridge.set_speed(index)
	_bridge.set_paused(false)


## Sets off for `system`, to planet `world` of it (-1: its port).
func travel_to(system: int, world: int = -1) -> void:
	_order(
		func() -> void:
			if world < 0:
				_bridge.travel_to(system)
			else:
				_bridge.travel_to_world(system, world),
	)


## Time cannot run while a toll demand waits for its answer.
func _allow_time(on: bool) -> void:
	_pause_button.disabled = not on
	for b: Button in _speed_buttons:
		b.disabled = not on


## Answers the pirates' toll demand.
func answer_toll(pay: bool) -> void:
	_order(
		func() -> void:
			_bridge.answer_toll(pay),
	)


func _order(send: Callable) -> void:
	_show_error("")
	market.show_refusal("")
	send.call()


func _on_snapshot_changed() -> void:
	toll_card.show_state(_bridge.toll_demand(), _galaxy)
	_allow_time(not toll_card.visible)
	_clock.text = TradeFormat.clock(_bridge.day(), _bridge.hour_of_day())
	_pause_button.text = "Paused" if _bridge.is_paused() else "Pause"
	_pause_button.button_pressed = _bridge.is_paused()
	for i: int in _speed_buttons.size():
		_speed_buttons[i].button_pressed = not _bridge.is_paused() and _bridge.speed_index() == i
	var hour: int = _bridge.day() * 24 + _bridge.hour_of_day()
	if hour != _hour:
		_hour = hour
		_since_hour = 0.0
	if _bridge.galaxy_serial() != _galaxy_serial:
		_galaxy_serial = _bridge.galaxy_serial()
		_galaxy = _bridge.galaxy_state()
		_goods = _bridge.goods()
		_economy_serial = -1
	if _bridge.economy_serial() != _economy_serial:
		_economy_pending = true
		if _since_economy >= economy_refresh_seconds:
			_refresh_economy()


## Shows the newest economy. At fast-forward it changes every frame; the
## screen catches up at most every `economy_refresh_seconds`.
func _refresh_economy() -> void:
	_economy_pending = false
	_since_economy = 0.0
	_economy_serial = _bridge.economy_serial()
	_show_economy()


func _show_economy() -> void:
	var player: Dictionary = _bridge.player_state()
	var economy: Dictionary = _bridge.economy_state()
	_player_trader = player.get("trader", -1)
	_location.text = TradeFormat.location(player, _galaxy)
	_credits.text = TradeFormat.credits(player.get("credits", 0))
	_hold.text = TradeFormat.hold(player.get("held", 0), player.get("capacity", 0))
	_market_button.disabled = player.get("docked", -1) < 0
	raid_banner.show_state(player, _galaxy, _goods)
	trade_map.set_state(_galaxy, player, economy, _goods, _hour)
	market.set_state(_galaxy, economy, player, _goods)


func _on_events_added(events: Array) -> void:
	audio.play_events(events, _player_trader)


## The refusal line under the top bar, shown only when there is one.
func _show_error(message: String) -> void:
	_error.text = message
	_error.visible = not message.is_empty()


func _on_command_failed(message: String) -> void:
	if not is_visible_in_tree():
		return
	_show_error(message)
	market.show_refusal(message)
	audio.play("trade_refused")
