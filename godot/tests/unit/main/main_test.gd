extends GdUnitTestSuite
## Unit tests for scripts/main/main.gd.


func _make_main() -> Main:
	var main: Main = auto_free(load("res://scenes/main/main.tscn").instantiate()) as Main
	add_child(main)
	return main


func test_main_hosts_galaxy_debug_view() -> void:
	var main: Main = _make_main()
	assert_object(main.get_node_or_null("Tabs/GalaxyDebug")).is_instanceof(GalaxyDebug)


func test_main_hosts_ship_debug_view() -> void:
	var main: Main = _make_main()
	assert_object(main.get_node_or_null("Tabs/ShipDebug")).is_instanceof(ShipDebug)


func test_tabs_are_titled_galaxy_and_ship() -> void:
	var tabs: TabContainer = _make_main().get_node("Tabs") as TabContainer
	assert_str(tabs.get_tab_title(0)).is_equal("Galaxy")
	assert_str(tabs.get_tab_title(1)).is_equal("Ship")
	assert_str(tabs.get_tab_title(2)).is_equal("Combat")
	assert_str(tabs.get_tab_title(3)).is_equal("Boarding")


func test_debug_views_share_one_bridge() -> void:
	var main: Main = _make_main()
	var bridge: SimBridge = main.get_node("SimBridge") as SimBridge
	assert_object((main.get_node("Tabs/GalaxyDebug") as GalaxyDebug).bridge).is_same(bridge)
	assert_object((main.get_node("Tabs/ShipDebug") as ShipDebug).bridge).is_same(bridge)


func test_main_opens_on_the_trade_screen_with_dev_views_hidden() -> void:
	var main: Main = _make_main()
	assert_bool((main.get_node("TradeScreen") as Control).visible).is_true()
	assert_bool(main.dev_views_shown()).is_false()


func test_toggling_dev_views_swaps_screens_and_back() -> void:
	var main: Main = _make_main()
	main.toggle_dev_views()
	assert_bool(main.dev_views_shown()).is_true()
	assert_bool((main.get_node("TradeScreen") as Control).visible).is_false()
	main.toggle_dev_views()
	assert_bool(main.dev_views_shown()).is_false()


func test_trade_screen_shares_the_bridge() -> void:
	var main: Main = _make_main()
	var bridge: SimBridge = main.get_node("SimBridge") as SimBridge
	assert_object((main.get_node("TradeScreen") as TradeScreen).bridge).is_same(bridge)


func test_dev_views_include_a_factions_tab() -> void:
	var main: Main = _make_main()
	var tabs: TabContainer = main.get_node("Tabs") as TabContainer
	assert_str(tabs.get_tab_title(4)).is_equal("Factions")
	assert_object(main.get_node_or_null("Tabs/FactionsDebug")).is_instanceof(FactionsDebug)
