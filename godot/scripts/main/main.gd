class_name Main
extends Control
## Root of the game. Owns the one SimBridge; the dev-only debug views (Galaxy,
## Ship and Combat tabs) share it. Menus and the player UI replace them from Stage 7.

const TAB_TITLES: Array[String] = ["Galaxy", "Ship", "Combat"]

@onready var _tabs: TabContainer = $Tabs


func _ready() -> void:
	for i: int in mini(TAB_TITLES.size(), _tabs.get_tab_count()):
		_tabs.set_tab_title(i, TAB_TITLES[i])
