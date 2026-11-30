extends GdUnitTestSuite
## Unit tests for scripts/trade/trade_map.gd and trade_map_canvas.gd, with
## fixture data (no sim).


func _make_map() -> TradeMap:
	var map: TradeMap = auto_free(load("res://scenes/trade/trade_map.tscn").instantiate()) as TradeMap
	map.size = Vector2(1200, 700)
	add_child(map)
	map.set_state(
		TradeFixtures.galaxy(),
		TradeFixtures.player(),
		TradeFixtures.economy(),
		TradeFixtures.goods(),
		0,
	)
	return map


func test_charted_systems_are_known_and_the_next_one_unknown() -> void:
	var canvas: TradeMapCanvas = _make_map().canvas
	assert_bool(canvas.is_known(2)).is_true()
	assert_bool(canvas.is_unknown(3)).is_true()
	assert_bool(canvas.is_known(3)).is_false()


func test_system_at_finds_a_drawn_system() -> void:
	var canvas: TradeMapCanvas = _make_map().canvas
	assert_int(canvas.system_at(canvas.pos_of(1))).is_equal(1)
	assert_int(canvas.system_at(canvas.pos_of(1) + Vector2(0, 40))).is_equal(-1)


func test_selecting_a_remembered_system_shows_its_prices() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(1)
	assert_str((map.get_node("%MapSystemName") as Label).text).is_equal("Marmund")
	assert_str((map.get_node("%MapPriceLines") as Label).text).contains("Water  13 → ~15")
	assert_str((map.get_node("%PlotButton") as Button).text).is_equal("Plot route · 10 h")


func test_a_system_where_you_were_raided_says_so() -> void:
	var map: TradeMap = _make_map()
	map.set_state(
		TradeFixtures.galaxy(),
		TradeFixtures.raided_player(),
		TradeFixtures.economy(),
		TradeFixtures.goods(),
		72,
	)
	map.canvas.select(1)
	assert_str((map.get_node("%MapSystemInfo") as Label).text).contains(
		"Pirates raided you leaving here 2 days ago."
	)


func test_selecting_an_unknown_system_offers_to_go_there() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(3)
	assert_str((map.get_node("%MapSystemName") as Label).text).is_equal("Unknown system")
	assert_bool((map.get_node("%PlotButton") as Button).disabled).is_false()


func test_selecting_where_you_are_cannot_plot() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(0)
	assert_bool((map.get_node("%PlotButton") as Button).disabled).is_true()


func test_plot_asks_to_travel() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(2)
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(map, false))
	(map.get_node("%PlotButton") as Button).pressed.emit()
	await monitor.is_emitted("travel_requested", [2, -1])


func test_plot_asks_for_the_planet_chosen() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(1)
	var pick: OptionButton = map.get_node("%PlanetPick") as OptionButton
	assert_int(pick.item_count).is_equal(2)
	pick.select(1)
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(map, false))
	(map.get_node("%PlotButton") as Button).pressed.emit()
	await monitor.is_emitted("travel_requested", [1, 2])


func test_choosing_another_planet_here_offers_the_flight() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(0)
	var pick: OptionButton = map.get_node("%PlanetPick") as OptionButton
	pick.select(1)
	pick.item_selected.emit(1)
	var plot: Button = map.get_node("%PlotButton") as Button
	assert_bool(plot.disabled).is_false()
	assert_str(plot.text).is_equal("Fly there · 1 h")


func test_the_planet_choice_survives_a_refresh() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(1)
	var pick: OptionButton = map.get_node("%PlanetPick") as OptionButton
	pick.select(1)
	map.set_state(
		TradeFixtures.galaxy(),
		TradeFixtures.player(),
		TradeFixtures.economy(),
		TradeFixtures.goods(),
		1,
	)
	assert_int(pick.selected).is_equal(1)


func test_an_unknown_system_offers_no_planets() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(3)
	assert_bool((map.get_node("%PlanetPick") as Control).visible).is_false()


func test_under_way_shows_the_route_and_allows_stop() -> void:
	var map: TradeMap = _make_map()
	map.set_state(
		TradeFixtures.galaxy(),
		TradeFixtures.travelling(),
		TradeFixtures.economy(),
		TradeFixtures.goods(),
		104,
	)
	assert_str((map.get_node("%RouteLines") as Label).text).is_equal(
		"Marmund · in 6 h\nFenovane · in 16 h"
	)
	assert_bool((map.get_node("%StopButton") as Button).disabled).is_false()


func test_ship_moves_along_the_lane_within_the_hour() -> void:
	var map: TradeMap = _make_map()
	map.set_state(
		TradeFixtures.galaxy(),
		TradeFixtures.travelling(),
		TradeFixtures.economy(),
		TradeFixtures.goods(),
		105,
	)
	var canvas: TradeMapCanvas = map.canvas
	var at_hour: Vector2 = canvas.ship_px()
	canvas.hour_fraction = 0.5
	var half_way: Vector2 = canvas.pos_of(0).lerp(canvas.pos_of(1), 0.55)
	assert_vector(canvas.ship_px()).is_equal_approx(half_way, Vector2(0.01, 0.01))
	assert_bool(canvas.ship_px().x > at_hour.x).is_true()


func test_hold_is_listed() -> void:
	assert_str((_make_map().get_node("%HoldLines") as Label).text).is_equal(
		"Ore  50  (paid 20 each)"
	)


func test_selecting_where_you_are_points_to_the_market() -> void:
	var map: TradeMap = _make_map()
	map.canvas.select(0)
	assert_str((map.get_node("%MapPriceLines") as Label).text) \
			.is_equal("Live prices are on the market screen (T).")
