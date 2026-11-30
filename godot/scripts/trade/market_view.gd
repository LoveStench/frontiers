class_name MarketView
extends HBoxContainer
## The market screen (approved mock: Market screen artboard): live prices
## for the planets of the system you are docked at, set against what you
## remember. You trade only at your own planet (DESIGN.md §5f): another
## planet's tab offers the flight there instead. A trade panel that previews the deal (quotes from Rust) before
## you confirm; and the system's recent traffic. Asks for trades through
## signals; the trade screen sends the orders.

signal buy_requested(world: int, good: int, qty: int)
signal sell_requested(world: int, good: int, qty: int)
signal fly_requested(world: int)

const COLUMNS: int = 7
## Trades a system's traffic list holds at most (RECENT_TRADES in Rust):
## a raid older than a full list is not shown in it.
const MAX_TRAFFIC: int = 8
const LIVE_COLOUR: Color = Color("#7fd08a")
const RISING_COLOUR: Color = Color("#f0a35e")
const FALLING_COLOUR: Color = Color("#8ec5ff")
const SHORT_COLOUR: Color = Color("#ff8a7a")
const MUTED_COLOUR: Color = Color("#a9b0bb")

## `(world, good, qty, sell) -> {ok, total, price_after}`; the trade
## screen sets it to SimBridge.quote.
var quote_fn: Callable = func(_w: int, _g: int, _q: int, _s: bool) -> Dictionary:
	return { }
var world: int = -1
var good: int = -1
var selling: bool = false

var _galaxy: Dictionary = { }
var _economy: Dictionary = { }
var _player: Dictionary = { }
var _goods: Array = []
var _rows: Array[Dictionary] = []
var _at: int = -1
var _cells: Array = []

@onready var _world_tabs: HFlowContainer = %WorldTabs
@onready var _live_badge: Label = %LiveBadge
@onready var _grid: GridContainer = %GoodsGrid
@onready var _traffic: Label = %TrafficLines
@onready var _trade_title: Label = %TradeGoodName
@onready var _trade_held: Label = %TradeHeld
@onready var _buy_button: Button = %BuyModeButton
@onready var _sell_button: Button = %SellModeButton
@onready var _qty: SpinBox = %QtySpin
@onready var _preview: Label = %PreviewLines
@onready var _confirm: Button = %ConfirmButton
@onready var _refusal: Label = %RefusalLabel
@onready var _trade_controls: Array[Control] = [%ModeRow, %QtyTitle, %QtyRow, %ImpactNote]


func _ready() -> void:
	_grid.columns = COLUMNS
	_buy_button.pressed.connect(set_selling.bind(false))
	_sell_button.pressed.connect(set_selling.bind(true))
	_qty.value_changed.connect(
		func(_v: float) -> void:
			_refresh_trade(),
	)
	%LessButton.pressed.connect(
		func() -> void:
			_qty.value -= 1,
	)
	%MoreButton.pressed.connect(
		func() -> void:
			_qty.value += 1,
	)
	%AllButton.pressed.connect(
		func() -> void:
			_qty.value = _max_qty(),
	)
	_confirm.pressed.connect(confirm)


## Shows the latest state. Picks your planet if none here is chosen, and
## again whenever you land on another.
func set_state(galaxy: Dictionary, economy: Dictionary, player: Dictionary, goods: Array) -> void:
	_galaxy = galaxy
	_economy = economy
	_player = player
	_goods = goods
	var here: int = player.get("docked", -1)
	var worlds: Array[int] = []
	if here >= 0:
		worlds = MarketRows.worlds_in(here, galaxy)
	var at: int = player.get("docked_world", -1)
	if not worlds.has(world) or (at != _at and at >= 0):
		world = at if worlds.has(at) else -1
		good = -1
	_at = at
	_live_badge.text = _badge(here)
	_live_badge.add_theme_color_override("font_color", LIVE_COLOUR if here >= 0 else MUTED_COLOUR)
	MarketWidgets.sync_world_tabs(_world_tabs, worlds, [world, at], galaxy, select_world)
	_rows.clear()
	if here >= 0:
		_rows = MarketRows.rows(world, economy, player, galaxy, goods)
	_show_rows()
	_traffic.text = _traffic_text()
	_refresh_trade()


## Whether the planet shown is the one you are at.
func is_here() -> bool:
	return world >= 0 and world == _at


func _badge(here: int) -> String:
	if here < 0:
		return "Under way: markets show when you dock"
	if is_here():
		return "● LIVE · you are docked here"
	return "● LIVE · %s is %d h away" % [TradeFormat.world_name(world, _galaxy), _flight_hours()]


func _flight_hours() -> int:
	return _player.get("flight_hours", 1)


func select_world(w: int) -> void:
	world = w
	good = -1
	_refusal.text = ""
	set_state(_galaxy, _economy, _player, _goods)


func select_good(g: int) -> void:
	good = g
	_refusal.text = ""
	var row: Dictionary = _row(g)
	set_selling(row.get("held", 0) > 0 and row.get("buys", false))
	_qty.max_value = maxi(_max_qty(), 0)
	_qty.value = _max_qty() if selling else mini(_max_qty(), 10)
	_refresh_trade()


func set_selling(on: bool) -> void:
	selling = on
	_buy_button.button_pressed = not on
	_sell_button.button_pressed = on
	_refresh_trade()


## Sends the trade shown in the panel, or asks for the flight.
func confirm() -> void:
	if world >= 0 and not is_here():
		fly_requested.emit(world)
		return
	var qty: int = int(_qty.value)
	if world < 0 or good < 0 or qty <= 0:
		return
	if selling:
		sell_requested.emit(world, good, qty)
	else:
		buy_requested.emit(world, good, qty)


func show_refusal(message: String) -> void:
	_refusal.text = message


func _row(g: int) -> Dictionary:
	for r: Dictionary in _rows:
		if r["good"] == g:
			return r
	return { }


## Most units the panel offers: what you hold (selling), or what is for
## sale and fits in the hold (buying). The order still checks credits.
func _max_qty() -> int:
	var row: Dictionary = _row(good)
	if row.is_empty():
		return 0
	if selling:
		return row["held"] if row["buys"] else 0
	var room: int = int(_player.get("capacity", 0)) - int(_player.get("held", 0))
	return mini(row["for_sale"], room)


func _show_rows() -> void:
	_cells = MarketWidgets.sync_grid(_grid, _cells, _rows.size() + 1, COLUMNS)
	MarketWidgets.fill_header(_cells[0])
	for i: int in _rows.size():
		MarketWidgets.fill_row(_cells[i + 1], _rows[i], _rows[i]["good"] == good, select_good)


func _traffic_text() -> String:
	var lines: Array[String] = []
	var me: int = _player.get("trader", -1)
	# Only the planet shown; a raid is listed at your own.
	var traffic: Array = _player.get("traffic", []).filter(
		func(n: Dictionary) -> bool:
			return n.get("world", -1) == world,
	)
	var raid: Dictionary = _player.get("last_raid", { }) if is_here() else { }
	var raid_shown: bool = raid.is_empty()
	for i: int in range(traffic.size() - 1, -1, -1):
		if not raid_shown and int(raid["hour"]) >= int(traffic[i].get("hour", 0)):
			lines.append(RaidFormat.traffic_line(raid, _goods, _galaxy))
			raid_shown = true
		lines.append(TradeFormat.traffic_line(traffic[i], _goods, me))
	if not raid_shown and traffic.size() < MAX_TRAFFIC:
		lines.append(RaidFormat.traffic_line(raid, _goods, _galaxy))
	return "No trades seen here yet." if lines.is_empty() else "\n".join(lines)


## The panel for a planet you are not at: the flight there.
func _show_flight() -> void:
	_trade_title.text = TradeFormat.world_name(world, _galaxy)
	_trade_held.text = ""
	_preview.text = "You trade only at the planet you are at. Prices at %s may move before you arrive." \
			% TradeFormat.world_name(world, _galaxy)
	_confirm.disabled = false
	_confirm.text = "Fly here · %d h" % _flight_hours()


func _refresh_trade() -> void:
	var elsewhere: bool = world >= 0 and not is_here()
	for control: Control in _trade_controls:
		control.visible = not elsewhere
	_trade_held.visible = not elsewhere
	if elsewhere:
		_show_flight()
		return
	var row: Dictionary = _row(good)
	_qty.max_value = maxi(_max_qty(), 0)
	var qty: int = int(_qty.value)
	if row.is_empty():
		_trade_title.text = "Choose a good"
		_trade_held.text = ""
		_preview.text = ""
		_confirm.disabled = true
		_confirm.text = "Trade"
		return
	_trade_title.text = row["name"]
	var paid: int = MarketRows.paid(good, _player)
	_trade_held.text = "%d in hold · paid %d each" % [row["held"], paid] if row["held"] > 0 else "None in hold"
	var quote: Dictionary = quote_fn.call(world, good, qty, selling) if qty > 0 else { }
	var lines: Array[String] = TradeFormat.preview_lines(
		quote,
		qty,
		selling,
		paid,
		_player.get("held", 0),
		_player.get("capacity", 0),
	)
	_preview.text = "\n".join(lines)
	_confirm.disabled = qty <= 0
	_confirm.text = "%s %d %s" % ["Sell" if selling else "Buy", qty, row["name"]]
