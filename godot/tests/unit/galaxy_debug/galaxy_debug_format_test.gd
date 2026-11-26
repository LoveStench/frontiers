extends GdUnitTestSuite
## Unit tests for scripts/galaxy_debug/galaxy_debug_format.gd.


func _galaxy() -> Dictionary:
	return {
		"regions": [{ "name": "Allon Wilds", "role": "home_central" }],
		"systems": [
			{ "name": "Allon", "region": 0, "chokepoint": false },
			{ "name": "Kessin", "region": -1, "chokepoint": true },
			{ "name": "Brask", "region": 0, "chokepoint": false },
		],
		"lanes": [{ "a": 0, "b": 1, "hours": 14 }, { "a": 1, "b": 2, "hours": 19 }],
		"worlds": [
			{ "system": 1, "name": "Kessin Station", "kind": "hub" },
			{ "system": 1, "name": "Kessin I", "kind": "mining" },
			{ "system": 0, "name": "Allon I", "kind": "water" },
		],
		"attempts": 3,
	}


func test_format_clock_pads_hour() -> void:
	assert_str(GalaxyDebugFormat.format_clock(12, 7)).is_equal("Day 12, 07:00")


func test_format_clock_zero() -> void:
	assert_str(GalaxyDebugFormat.format_clock(0, 0)).is_equal("Day 0, 00:00")


func test_role_text_known_and_unknown() -> void:
	assert_str(GalaxyDebugFormat.role_text("home_edge")).is_equal("home, edge")
	assert_str(GalaxyDebugFormat.role_text("mystery")).is_equal("mystery")


func test_system_subtitle_claimed_and_unclaimed() -> void:
	assert_str(GalaxyDebugFormat.system_subtitle(0, _galaxy())).is_equal(
		"Allon Wilds · home, central"
	)
	assert_str(GalaxyDebugFormat.system_subtitle(1, _galaxy())).is_equal(
		"Unclaimed (no-man's-land)"
	)


func test_world_lines_only_that_system_in_order() -> void:
	assert_array(GalaxyDebugFormat.world_lines(1, _galaxy())).is_equal(
		["Kessin Station — hub", "Kessin I — mining"]
	)


func test_lane_lines_both_directions() -> void:
	assert_array(GalaxyDebugFormat.lane_lines(1, _galaxy())).is_equal(
		["Allon (Allon Wilds) — 14 h", "Brask (Allon Wilds) — 19 h"]
	)


func test_lane_lines_system_without_lanes_is_empty() -> void:
	var galaxy: Dictionary = _galaxy()
	galaxy["lanes"] = []
	assert_array(GalaxyDebugFormat.lane_lines(0, galaxy)).is_empty()


func test_rules_summary_counts_passes() -> void:
	var rules: Array = [{ "pass": true }, { "pass": false }, { "pass": true }]
	assert_str(GalaxyDebugFormat.rules_summary(rules)).is_equal("2 / 3 pass")
	assert_str(GalaxyDebugFormat.rules_summary([])).is_equal("0 / 0 pass")


func test_rule_line_marks_failures() -> void:
	var rule: Dictionary = { "pass": false, "detail": "5 chokepoints (want 6–8)" }
	assert_str(GalaxyDebugFormat.rule_line(rule)).is_equal("FAIL  5 chokepoints (want 6–8)")


func test_region_lines_count_unclaimed_last() -> void:
	assert_array(GalaxyDebugFormat.region_lines(_galaxy())).is_equal(
		["Allon Wilds · home, central  (2)", "Unclaimed  (1)"]
	)


func test_galaxy_stats() -> void:
	assert_str(GalaxyDebugFormat.galaxy_stats(_galaxy())).is_equal(
		"3 systems · 3 worlds · 2 lanes · 3 tries"
	)


func _goods() -> Array:
	return [
		{ "id": "ore", "name": "Ore" },
		{ "id": "food", "name": "Food" },
		{ "id": "arms", "name": "Arms" },
	]


func _market() -> Dictionary:
	return {
		"people": 1_800_000,
		"stock": [8420, 310, 0],
		"prices": [11, 58, 90],
		"trend": [-1, 1, 0],
		"short": 0b010,
		"makes": 0b001,
		"uses": 0b010,
	}


func test_people_text_millions_and_thousands() -> void:
	assert_str(GalaxyDebugFormat.people_text(1_800_000)).is_equal("1.8 M")
	assert_str(GalaxyDebugFormat.people_text(350_000)).is_equal("350 k")


func test_trend_text() -> void:
	assert_str(GalaxyDebugFormat.trend_text(1)).is_equal("rising")
	assert_str(GalaxyDebugFormat.trend_text(-1)).is_equal("falling")
	assert_str(GalaxyDebugFormat.trend_text(0)).is_equal("steady")


func test_market_rows_show_made_and_used_goods_only() -> void:
	var rows: Array[Dictionary] = GalaxyDebugFormat.market_rows(_market(), _goods())
	assert_int(rows.size()).is_equal(2)
	assert_str(rows[0]["name"]).is_equal("Ore")
	assert_str(rows[0]["trend"]).is_equal("falling")
	assert_bool(rows[0]["short"]).is_false()
	assert_bool(rows[1]["short"]).is_true()


func test_market_summary_names_what_it_makes() -> void:
	assert_str(GalaxyDebugFormat.market_summary(_market(), _goods())).is_equal(
		"Population 1.8 M · makes ore"
	)


func test_health_lines() -> void:
	var economy: Dictionary = {
		"stats": {
			"traded_yesterday": 82,
			"peak_daily": 100,
			"shortage_worlds": 23,
			"worlds": 209,
			"traders_idle": 12,
			"traders": 400,
		},
	}
	assert_array(GalaxyDebugFormat.health_lines(economy)).is_equal(
		["Galaxy trade vs peak: 82%", "Worlds in shortage: 23 of 209", "Traders idle: 12 of 400"]
	)


func test_health_lines_before_any_trade() -> void:
	assert_str(GalaxyDebugFormat.health_lines({ })[0]).is_equal("Galaxy trade vs peak: 0%")


func test_trade_summary_counts_ships_under_way() -> void:
	var economy: Dictionary = {
		"stats": { "traded_yesterday": 41200 },
		"traders": [{ "from": 1, "to": 2 }, { "from": 3, "to": 3 }],
	}
	assert_str(GalaxyDebugFormat.trade_summary(economy)).is_equal(
		"Galaxy trade today: 41200 units · 1 ships under way"
	)


func test_trader_lines_carrying_with_a_remembered_price() -> void:
	var trader: Dictionary = {
		"from": 0,
		"to": 2,
		"dest": 2,
		"cargo": { "good": 0, "qty": 400, "paid": 11, "seen_price": 27, "seen_day": 205 },
	}
	assert_array(GalaxyDebugFormat.trader_lines(trader, _galaxy(), _goods())).is_equal(
		["Carrying 400 Ore to Brask", "Bought at 11, expects 27 (price seen day 205)"]
	)


func test_trader_lines_docked_and_empty() -> void:
	var trader: Dictionary = { "from": 1, "to": 1, "dest": 1, "cargo": { } }
	assert_array(GalaxyDebugFormat.trader_lines(trader, _galaxy(), _goods())).is_equal(
		["Docked at Kessin"]
	)


func test_trader_name_bulk_is_a_freighter() -> void:
	assert_str(GalaxyDebugFormat.trader_name(117, { "bulk": true })).is_equal("Freighter 117")
	assert_str(GalaxyDebugFormat.trader_name(3, { })).is_equal("Trader 3")
