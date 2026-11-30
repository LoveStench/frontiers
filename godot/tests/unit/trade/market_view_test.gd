extends GdUnitTestSuite
## Unit tests for scripts/trade/market_view.gd, with fixture data and a fake
## quote source (no sim).


func _make_view() -> MarketView:
	var view: MarketView = auto_free(load("res://scenes/trade/market_view.tscn").instantiate()) as MarketView
	add_child(view)
	view.quote_fn = func(_w: int, _g: int, q: int, sell: bool) -> Dictionary:
		return { "ok": true, "total": q * (9 if sell else 10), "price_after": 11 }
	view.set_state(
		TradeFixtures.galaxy(),
		TradeFixtures.economy(),
		TradeFixtures.player(),
		TradeFixtures.goods(),
	)
	return view


func test_docked_view_picks_the_planet_you_are_at() -> void:
	assert_int(_make_view().world).is_equal(0)


func test_another_planet_shows_prices_but_offers_the_flight() -> void:
	var view: MarketView = _make_view()
	view.select_world(1)
	assert_bool(view.is_here()).is_false()
	assert_str((view.get_node("%ConfirmButton") as Button).text).is_equal("Fly here · 1 h")
	assert_bool((view.get_node("%ConfirmButton") as Button).disabled).is_false()
	assert_bool((view.get_node("%QtyRow") as Control).visible).is_false()
	assert_str((view.get_node("%LiveBadge") as Label).text).is_equal(
		"● LIVE · Elsk Station is 1 h away"
	)


func test_confirm_at_another_planet_asks_to_fly() -> void:
	var view: MarketView = _make_view()
	view.select_world(1)
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(view, false))
	view.confirm()
	await monitor.is_emitted("fly_requested", [1])


func test_landing_shows_the_planet_you_landed_on() -> void:
	var view: MarketView = _make_view()
	var p: Dictionary = TradeFixtures.player()
	p["docked_world"] = 1
	view.set_state(TradeFixtures.galaxy(), TradeFixtures.economy(), p, TradeFixtures.goods())
	assert_int(view.world).is_equal(1)
	assert_bool((view.get_node("%QtyRow") as Control).visible).is_true()


func test_traffic_is_only_the_planet_shown() -> void:
	var view: MarketView = _make_view()
	view.select_world(1)
	assert_str((view.get_node("%TrafficLines") as Label).text).is_equal("No trades seen here yet.")


func test_your_planet_is_marked_on_its_tab() -> void:
	var tabs: Container = _make_view().get_node("%WorldTabs") as Container
	assert_str((tabs.get_child(0) as Button).text).is_equal("Elsk Prime · agricultural · here")


func test_world_tabs_list_the_worlds_here() -> void:
	var tabs: Container = _make_view().get_node("%WorldTabs") as Container
	assert_int(tabs.get_child_count()).is_equal(2)
	assert_str((tabs.get_child(1) as Button).text).is_equal("Elsk Station · hub")


func test_under_way_shows_no_rows() -> void:
	var view: MarketView = _make_view()
	view.set_state(
		TradeFixtures.galaxy(),
		TradeFixtures.economy(),
		TradeFixtures.travelling(),
		TradeFixtures.goods(),
	)
	assert_int(view.world).is_equal(-1)
	assert_str((view.get_node("%LiveBadge") as Label).text).starts_with("Under way")


func test_choosing_a_good_you_hold_that_they_buy_selects_sell() -> void:
	var view: MarketView = _make_view()
	view.select_good(1)
	assert_bool(view.selling).is_true()
	assert_float((view.get_node("%QtySpin") as SpinBox).value).is_equal(50.0)


func test_choosing_a_good_on_sale_selects_buy_with_ten() -> void:
	var view: MarketView = _make_view()
	view.select_good(0)
	assert_bool(view.selling).is_false()
	assert_float((view.get_node("%QtySpin") as SpinBox).value).is_equal(10.0)


func test_preview_comes_from_the_quote() -> void:
	var view: MarketView = _make_view()
	view.select_good(0)
	assert_str((view.get_node("%PreviewLines") as Label).text).contains("You pay 100 cr")
	assert_str((view.get_node("%ConfirmButton") as Button).text).is_equal("Buy 10 Water")


func test_buy_quantity_is_capped_at_what_is_for_sale() -> void:
	var view: MarketView = _make_view()
	view.select_good(0)
	var spin: SpinBox = view.get_node("%QtySpin") as SpinBox
	spin.value = 10000
	assert_float(spin.value).is_equal(300.0)


func test_confirm_asks_to_buy() -> void:
	var view: MarketView = _make_view()
	view.select_good(0)
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(view, false))
	view.confirm()
	await monitor.is_emitted("buy_requested", [0, 0, 10])


func test_confirm_asks_to_sell() -> void:
	var view: MarketView = _make_view()
	view.select_good(1)
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(view, false))
	view.confirm()
	await monitor.is_emitted("sell_requested", [0, 1, 50])


func test_confirm_with_nothing_chosen_sends_nothing() -> void:
	var view: MarketView = _make_view()
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(view, false))
	view.confirm()
	await monitor.wait_until(50).is_not_emitted("buy_requested")


func test_refusal_is_shown() -> void:
	var view: MarketView = _make_view()
	view.show_refusal("They don't buy that good.")
	assert_str((view.get_node("%RefusalLabel") as Label).text).is_equal("They don't buy that good.")


func test_traffic_lists_newest_first() -> void:
	assert_str((_make_view().get_node("%TrafficLines") as Label).text).starts_with(
		"22:00  Ship 117 sold"
	)


func test_many_worlds_here_still_fit_the_window() -> void:
	var view: MarketView = _make_view()
	var galaxy: Dictionary = TradeFixtures.galaxy()
	for n: int in 4:
		galaxy["worlds"].append(
			{ "system": 0, "name": "Elsk Outer Reach %d" % n, "kind": "industrial" },
		)
	view.set_state(galaxy, TradeFixtures.economy(), TradeFixtures.player(), TradeFixtures.goods())
	await await_idle_frame()
	# The trade screen gives the market the base width less its margins.
	assert_float(view.get_combined_minimum_size().x).is_less_equal(1248.0)


func test_a_raid_shows_in_the_traffic_by_its_hour() -> void:
	var view: MarketView = _make_view()
	var p: Dictionary = TradeFixtures.raided_player()
	view.set_state(TradeFixtures.galaxy(), TradeFixtures.economy(), p, TradeFixtures.goods())
	var lines: PackedStringArray = (view.get_node("%TrafficLines") as Label).text.split("\n")
	assert_str(lines[0]).starts_with("Day 1, 22:00  Pirates raided you leaving Marmund")
	assert_str(lines[1]).starts_with("22:00  Ship 117 sold")
