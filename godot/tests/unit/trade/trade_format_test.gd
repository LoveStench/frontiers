extends GdUnitTestSuite
## Unit tests for scripts/trade/trade_format.gd.


func test_thousands_groups_digits() -> void:
	assert_str(TradeFormat.thousands(0)).is_equal("0")
	assert_str(TradeFormat.thousands(999)).is_equal("999")
	assert_str(TradeFormat.thousands(1000)).is_equal("1,000")
	assert_str(TradeFormat.thousands(1234567)).is_equal("1,234,567")


func test_thousands_negative_keeps_sign() -> void:
	assert_str(TradeFormat.thousands(-24310)).is_equal("-24,310")


func test_credits_and_hold() -> void:
	assert_str(TradeFormat.credits(24310)).is_equal("24,310 cr")
	assert_str(TradeFormat.hold(340, 400)).is_equal("Hold 340 / 400")


func test_clock_pads_hour() -> void:
	assert_str(TradeFormat.clock(212, 7)).is_equal("Day 212, 07:00")


func test_location_docked_and_under_way() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	assert_str(TradeFormat.location(TradeFixtures.player(), g)).is_equal("Docked at Elsk Prime")
	assert_str(TradeFormat.location(TradeFixtures.travelling(), g)).is_equal(
		"Under way: Elsk → Marmund"
	)


func test_location_flying_between_planets_names_the_planet() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	assert_str(TradeFormat.location(TradeFixtures.flying(), g)).is_equal("Flying to Elsk Station")


func test_route_lines_flying_between_planets_names_the_planet() -> void:
	assert_array(TradeFormat.route_lines(TradeFixtures.flying(), TradeFixtures.galaxy(), 100)).is_equal(
		["Elsk Station · in 1 h"]
	)


func test_location_without_player_is_empty() -> void:
	assert_str(TradeFormat.location({ }, TradeFixtures.galaxy())).is_empty()


func test_names_out_of_range_are_question_marks() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	assert_str(TradeFormat.system_name(-1, g)).is_equal("?")
	assert_str(TradeFormat.world_name(9, g)).is_equal("?")
	assert_str(TradeFormat.good_name(5, TradeFixtures.goods())).is_equal("?")


func test_eta_hours_and_days() -> void:
	assert_str(TradeFormat.eta(7)).is_equal("in 7 h")
	assert_str(TradeFormat.eta(51)).is_equal("in 2 d 3 h")
	assert_str(TradeFormat.eta(-3)).is_equal("in 0 h")


func test_route_lines_docked_is_empty() -> void:
	assert_array(TradeFormat.route_lines(TradeFixtures.player(), TradeFixtures.galaxy(), 0)).is_empty()


func test_route_lines_under_way_add_up_lane_hours() -> void:
	var lines: Array[String] = TradeFormat.route_lines(
		TradeFixtures.travelling(),
		TradeFixtures.galaxy(),
		104,
	)
	assert_array(lines).is_equal(["Marmund · in 6 h", "Fenovane · in 16 h"])


func test_age_today_and_days() -> void:
	assert_str(TradeFormat.age(0)).is_equal("seen today")
	assert_str(TradeFormat.age(4)).is_equal("seen 4 d")


func test_change_against_last_visit() -> void:
	assert_str(TradeFormat.change(19, -1)).is_equal("first visit")
	assert_str(TradeFormat.change(19, 19)).is_equal("steady")
	assert_str(TradeFormat.change(19, 16)).is_equal("▲ 3 (was 16)")
	assert_str(TradeFormat.change(74, 81)).is_equal("▼ 7 (was 81)")


func test_trader_name_marks_you() -> void:
	assert_str(TradeFormat.trader_name(7, 7)).is_equal("You")
	assert_str(TradeFormat.trader_name(117, 7)).is_equal("Ship 117")


func test_traffic_line_reads_as_a_sentence() -> void:
	var note: Dictionary = TradeFixtures.player()["traffic"][0]
	assert_str(TradeFormat.traffic_line(note, TradeFixtures.goods(), 7)) \
			.is_equal("22:00  Ship 117 sold 1,500 Water · Water 13 → 10")


func test_preview_lines_buy() -> void:
	var lines: Array[String] = TradeFormat.preview_lines(
		{ "ok": true, "total": 2460, "price_after": 13 },
		200,
		false,
		0,
		340,
		400,
	)
	assert_array(lines).is_equal(
		[
			"You pay 2,460 cr",
			"Average per unit 12.3",
			"Price here after: 13",
			"Hold after: 540 / 400",
		]
	)


func test_preview_lines_sell_shows_profit() -> void:
	var lines: Array[String] = TradeFormat.preview_lines(
		{ "ok": true, "total": 3960, "price_after": 17 },
		220,
		true,
		12,
		340,
		400,
	)
	assert_array(lines).contains(
		["You get 3,960 cr", "Profit on what you paid: +1,320 cr", "Hold after: 120 / 400"]
	)


func test_preview_lines_without_quote_or_quantity_are_empty() -> void:
	assert_array(TradeFormat.preview_lines({ "ok": false }, 10, false, 0, 0, 400)).is_empty()
	assert_array(
		TradeFormat.preview_lines({ "ok": true, "total": 0, "price_after": 0 }, 0, false, 0, 0, 400)
	).is_empty()


func test_map_chip_live_remembered_and_none() -> void:
	var p: Dictionary = TradeFixtures.player()
	p["memory"].append(TradeFixtures.memory(2, 1, 1))
	assert_str(TradeFormat.map_chip(0, p)).is_equal("live")
	assert_str(TradeFormat.map_chip(1, p)).is_equal("seen 1 d")
	assert_str(TradeFormat.map_chip(2, p)).is_equal("no prices")


func test_memory_lines_list_bought_and_spare_goods() -> void:
	var lines: Array[String] = TradeFormat.memory_lines(
		TradeFixtures.memory(2, 1, 4),
		TradeFixtures.goods(),
		TradeFixtures.galaxy(),
	)
	assert_array(lines).is_equal(
		["Marmund II · seen 4 d · trusted 92%", "  Water  13 → ~15", "  Ore (sells)  5 → ~5"]
	)
