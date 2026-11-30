class_name TradeMap
extends HBoxContainer
## The player's trade map (approved mock: Trade map artboard): the charted
## map, the route, the hold and the selected system's remembered prices.
## Asks for travel through signals; the trade screen sends the orders.

## `world` is the planet to arrive at, or -1 for the system's port.
signal travel_requested(system: int, world: int)
signal stop_requested

var _galaxy: Dictionary = { }
var _player: Dictionary = { }
var _goods: Array = []
## Planets offered for the selected system (-1 first: its port).
var _planets: Array[int] = []
var _planets_for: int = -1

@onready var canvas: TradeMapCanvas = %TradeMapCanvas
@onready var _route_lines: Label = %RouteLines
@onready var _stop_button: Button = %StopButton
@onready var _hold_title: Label = %HoldTitle
@onready var _hold_lines: Label = %HoldLines
@onready var _system_name: Label = %MapSystemName
@onready var _system_info: Label = %MapSystemInfo
@onready var _price_lines: Label = %MapPriceLines
@onready var _plot_button: Button = %PlotButton
@onready var _planet_pick: OptionButton = %PlanetPick


func _ready() -> void:
	canvas.system_selected.connect(show_system)
	_plot_button.pressed.connect(_on_plot_pressed)
	_planet_pick.item_selected.connect(
		func(_i: int) -> void:
			show_system(canvas.selected),
	)
	_stop_button.pressed.connect(stop_requested.emit)


## Shows the latest state; `hour` is the game hour now.
func set_state(
	galaxy: Dictionary,
	player: Dictionary,
	economy: Dictionary,
	goods: Array,
	hour: int,
) -> void:
	_galaxy = galaxy
	_player = player
	_goods = goods
	canvas.set_state(galaxy, player, economy.get("traders", []), hour)
	var route: Array[String] = TradeFormat.route_lines(player, galaxy, hour)
	_route_lines.text = "Docked" if route.is_empty() else "\n".join(route)
	_stop_button.disabled = route.size() < 2
	_hold_title.text = TradeFormat.hold(player.get("held", 0), player.get("capacity", 0))
	_hold_lines.text = _hold_text(player)
	if canvas.selected >= 0:
		show_system(canvas.selected)


func _hold_text(player: Dictionary) -> String:
	var lines: Array[String] = []
	for lot: Dictionary in player.get("hold", []):
		lines.append(
			"%s  %d  (paid %d each)"
			% [TradeFormat.good_name(lot["good"], _goods), lot["qty"], lot["paid"]]
		)
	return "Empty" if lines.is_empty() else "\n".join(lines)


## Fills the system card for `system` (charted or unknown).
func show_system(system: int) -> void:
	if _galaxy.is_empty() or system < 0:
		return
	var hours: PackedInt64Array = _player.get("hours_to", PackedInt64Array())
	var h: int = hours[system] if system < hours.size() else -1
	var docked_here: bool = _player.get("docked", -1) == system
	if canvas.is_unknown(system):
		_system_name.text = "Unknown system"
		_system_info.text = "Off your charts. Go there to chart it."
		_price_lines.text = ""
	else:
		_system_name.text = TradeFormat.system_name(system, _galaxy)
		_system_info.text = (
			"You are docked here: prices are live."
			if docked_here
			else TradeFormat.map_chip(system, _player)
		)
		var seen: Dictionary = RaidFormat.seen_at(system, _player)
		if not seen.is_empty():
			_system_info.text += "\n" + RaidFormat.info(seen, canvas.today())
		_price_lines.text = (
			"Live prices are on the market screen (T)." if docked_here else _memory_text(system)
		)
	_offer_planets(system, docked_here)
	if docked_here:
		var other: bool = _planet() >= 0
		_plot_button.disabled = not other
		_plot_button.text = "Fly there · %d h" % _player.get("flight_hours", 1) if other else "You are here"
		return
	_plot_button.disabled = h < 0
	_plot_button.text = "Plot route · %d h" % h if h >= 0 else "Plot route"


## Fills the planet list for `system`: its port first (or where you are),
## then each planet you could arrive at. Hidden for an unknown system.
func _offer_planets(system: int, docked_here: bool) -> void:
	_planet_pick.visible = not canvas.is_unknown(system)
	var at: int = _player.get("docked_world", -1)
	var offered: Array[int] = [-1]
	for w: int in MarketRows.worlds_in(system, _galaxy):
		if w != at:
			offered.append(w)
	if offered == _planets and _planets_for == system:
		return
	_planets = offered
	_planets_for = system
	_planet_pick.clear()
	for w: int in _planets:
		var first: String = TradeFormat.world_name(at, _galaxy) if docked_here else "Arrive at the main port"
		_planet_pick.add_item(first if w < 0 else TradeFormat.world_name(w, _galaxy))
	_planet_pick.select(0)


## The planet chosen in the list, or -1.
func _planet() -> int:
	var i: int = _planet_pick.selected
	return _planets[i] if i >= 0 and i < _planets.size() else -1


func _memory_text(system: int) -> String:
	var lines: Array[String] = []
	for mem: Dictionary in _player.get("memory", []):
		if mem["system"] == system:
			lines.append_array(TradeFormat.memory_lines(mem, _goods, _galaxy))
	if lines.is_empty():
		return "No prices: you have never docked here."
	lines.append("Estimates assume the markets kept using stock since.")
	return "\n".join(lines)


func _on_plot_pressed() -> void:
	if canvas.selected >= 0:
		travel_requested.emit(canvas.selected, _planet() if _planet_pick.visible else -1)
