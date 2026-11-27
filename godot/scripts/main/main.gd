class_name Main
extends Control
## Root of the game. Owns the one SimBridge, shared by the player's trade
## screen and the dev-only views (Galaxy god view, Ship, Combat, Boarding,
## Factions),
## which sit behind the dev_views_toggle action (F12).

const TAB_TITLES: Array[String] = ["Galaxy", "Ship", "Combat", "Boarding", "Factions"]

@onready var _tabs: TabContainer = $Tabs
@onready var _trade: TradeScreen = $TradeScreen


func _ready() -> void:
	for i: int in mini(TAB_TITLES.size(), _tabs.get_tab_count()):
		_tabs.set_tab_title(i, TAB_TITLES[i])


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"dev_views_toggle"):
		toggle_dev_views()
		get_viewport().set_input_as_handled()


## Swaps between the player's screen and the dev views.
func toggle_dev_views() -> void:
	_tabs.visible = not _tabs.visible
	_trade.visible = not _tabs.visible


func dev_views_shown() -> bool:
	return _tabs.visible
