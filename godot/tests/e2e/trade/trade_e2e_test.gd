extends GdUnitTestSuite
## End-to-end: the game opens on the player's trade screen; buying and
## selling through the market panel moves credits and the hold; plotting a
## route on the map sets off and docks at the destination; a refused order
## shows why; F12 swaps to the dev views. Sound cues fire for each.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"

var _runner: GdUnitSceneRunner


func before_test() -> void:
	_runner = scene_runner(MAIN_SCENE)
	await _runner.await_func_on(_bridge(), "has_snapshot").wait_until(3000).is_true()
	await _runner.await_func_on(self, "_has_player").wait_until(3000).is_true()
	await _runner.simulate_frames(2)


func _has_player() -> bool:
	return not _bridge().player_state().is_empty()


func _bridge() -> SimBridge:
	return _runner.find_child("SimBridge") as SimBridge


func _screen() -> TradeScreen:
	return _runner.find_child("TradeScreen") as TradeScreen


func _label(name: String) -> Label:
	return _runner.find_child(name) as Label


func _docked() -> int:
	return _bridge().player_state().get("docked", -1)


func test_game_opens_docked_on_the_trade_screen() -> void:
	assert_bool(_screen().visible).is_true()
	assert_str(_label("LocationLabel").text).starts_with("Docked at")
	assert_str(_label("CreditsLabel").text).ends_with(" cr")


func test_buy_then_sell_through_the_market_panel() -> void:
	_runner.simulate_action_pressed("trade_show_market")
	await _runner.simulate_frames(2)
	var market: MarketView = _screen().market
	assert_bool(market.visible).is_true()
	var good: int = _good_on_sale(market.world)
	assert_int(good).is_not_negative()
	var credits_before: String = _label("CreditsLabel").text
	market.select_good(good)
	(_runner.find_child("ConfirmButton") as Button).pressed.emit()
	await _runner.await_func_on(_label("CreditsLabel"), "get_text").wait_until(3000).is_not_equal(
		credits_before
	)
	assert_int(_bridge().player_state()["held"]).is_greater(0)
	assert_array(_screen().audio.played).contains(["trade_buy"])


func _good_on_sale(world: int) -> int:
	var rows: Array[Dictionary] = MarketRows.rows(
		world,
		_bridge().economy_state(),
		_bridge().player_state(),
		_bridge().galaxy_state(),
		_bridge().goods(),
	)
	for row: Dictionary in rows:
		if row["for_sale"] > 0:
			return row["good"]
	return -1


func test_plot_route_sets_off_and_docks_there() -> void:
	var here: int = _docked()
	var to: int = _charted_neighbour(here)
	var map: TradeMap = _screen().trade_map
	map.canvas.select(to)
	(_runner.find_child("PlotButton") as Button).pressed.emit()
	await _runner.await_func_on(self, "_docked").wait_until(3000).is_equal(-1)
	await _runner.simulate_frames(2)
	assert_str(_label("LocationLabel").text).starts_with("Under way")
	assert_array(_screen().audio.played).contains(["depart"])
	_runner.simulate_action_pressed("sim_speed_4")
	await _runner.await_func_on(self, "_docked").wait_until(10000).is_equal(to)
	await _runner.simulate_frames(2)
	assert_array(_screen().audio.played).contains(["arrive"])


func _docked_world() -> int:
	return _bridge().player_state().get("docked_world", -1)


func test_flying_to_another_planet_from_the_market_lands_there() -> void:
	_runner.simulate_action_pressed("trade_show_market")
	await _runner.simulate_frames(2)
	var other: int = -1
	for w: int in MarketRows.worlds_in(_docked(), _bridge().galaxy_state()):
		if w != _docked_world():
			other = w
	assert_int(other).is_not_negative()
	_screen().market.select_world(other)
	(_runner.find_child("ConfirmButton") as Button).pressed.emit()
	await _runner.await_func_on(self, "_docked").wait_until(3000).is_equal(-1)
	await _runner.simulate_frames(2)
	assert_str(_label("LocationLabel").text).starts_with("Flying to")
	assert_array(_screen().audio.played).contains(["depart"])
	_runner.simulate_action_pressed("sim_speed_4")
	await _runner.await_func_on(self, "_docked_world").wait_until(10000).is_equal(other)
	await _runner.simulate_frames(2)
	assert_array(_screen().audio.played).contains(["arrive"])


func _charted_neighbour(here: int) -> int:
	var charted: PackedInt64Array = _bridge().player_state()["charted"]
	for lane: Dictionary in _bridge().galaxy_state()["lanes"]:
		var other: int = (
			lane["b"]
			if lane["a"] == here
			else (lane["a"] if lane["b"] == here else -1)
		)
		if other >= 0 and charted[other] == 1:
			return other
	return -1


func test_refused_order_shows_why_and_sounds() -> void:
	_screen().travel_to(_docked())
	await _runner.await_func_on(_label("TradeErrorLabel"), "get_text").wait_until(3000).is_not_equal(
		""
	)
	assert_str(_label("TradeErrorLabel").text).is_equal("You're already there.")
	assert_array(_screen().audio.played).contains(["trade_refused"])


func test_dev_views_action_swaps_screens() -> void:
	_runner.simulate_action_pressed("dev_views_toggle")
	await _runner.simulate_frames(2)
	assert_bool(_screen().visible).is_false()
	assert_bool((_runner.find_child("Tabs") as Control).visible).is_true()


## The screen's minimum size, which must fit the 1280x720 base window.
func _needed() -> Vector2:
	return _screen().get_combined_minimum_size()


func _assert_fits(where: String) -> void:
	var needed: Vector2 = _needed()
	assert_bool(needed.x <= 1280.0 and needed.y <= 720.0) \
			.override_failure_message("%s needs %s, more than 1280x720" % [where, needed]) \
			.is_true()


func test_screen_fits_the_base_window_on_the_map_and_the_market() -> void:
	var map: TradeMap = _runner.find_child("TradeMap") as TradeMap
	map.canvas.select(_docked())
	await _runner.simulate_frames(2)
	_assert_fits("the map, docked system selected")
	_runner.simulate_action_pressed("trade_show_market")
	await _runner.simulate_frames(2)
	_assert_fits("the market")
