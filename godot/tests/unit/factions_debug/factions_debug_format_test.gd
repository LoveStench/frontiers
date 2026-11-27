extends GdUnitTestSuite
## Unit tests for scripts/factions_debug/factions_debug_format.gd.


func _faction() -> Dictionary:
	return {
		"name": "Federation of Sol",
		"seen_day": PackedInt64Array([10, -1, 4]),
		"people": PackedInt64Array([2000000, 0, 500000]),
		"short": PackedInt64Array([0b10, 0, 0]),
		"heard": [{ }],
	}


func test_age_colour_runs_fresh_to_stale() -> void:
	assert_object(FactionsDebugFormat.age_colour(0)).is_equal(FactionsDebugFormat.FRESH)
	assert_object(FactionsDebugFormat.age_colour(600)).is_equal(FactionsDebugFormat.STALE)


func test_system_age_is_the_freshest_known_world() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	assert_int(FactionsDebugFormat.system_age(0, _faction(), g, 12)).is_equal(2)
	assert_int(FactionsDebugFormat.system_age(1, _faction(), g, 12)).is_equal(8)
	assert_int(FactionsDebugFormat.system_age(3, _faction(), g, 12)).is_equal(-1)


func test_tints_only_known_systems() -> void:
	var t: Dictionary = FactionsDebugFormat.tints(_faction(), TradeFixtures.galaxy(), 12)
	assert_array(t.keys()).contains_exactly_in_any_order([0, 1])


func test_summary_counts_known_worlds_and_news() -> void:
	assert_str(FactionsDebugFormat.summary(_faction())) \
			.is_equal("Federation of Sol: knows 2 of 3 worlds; 1 news items heard")


func test_goods_in_lists_names_or_none() -> void:
	assert_str(FactionsDebugFormat.goods_in(0b11, TradeFixtures.goods())).is_equal("Water, Ore")
	assert_str(FactionsDebugFormat.goods_in(0, TradeFixtures.goods())).is_equal("none")


func test_world_lines_belief_then_truth() -> void:
	var economy: Dictionary = { "markets": [{ "people": 2100000, "short": 0 }, { }, { }] }
	var lines: Array[String] = FactionsDebugFormat.world_lines(
		0,
		_faction(),
		economy,
		TradeFixtures.galaxy(),
		TradeFixtures.goods(),
		12,
	)
	assert_array(lines).is_equal(
		[
			"Elsk Prime: seen 2 d ago; 2000 k people; short of Ore",
			"  truth: 2100 k people; short of none",
		]
	)


func test_world_lines_unknown_world() -> void:
	var economy: Dictionary = { "markets": [{ }, { "people": 0, "short": 0 }, { }] }
	var lines: Array[String] = FactionsDebugFormat.world_lines(
		1,
		_faction(),
		economy,
		TradeFixtures.galaxy(),
		TradeFixtures.goods(),
		12,
	)
	assert_str(lines[0]).is_equal("Elsk Station: nothing known")


func test_chronicle_lines_read_as_sentences() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var goods: Array = TradeFixtures.goods()
	var began: Dictionary = { "day": 370, "kind": "famine_began", "world": 2, "days": 0 }
	var ended: Dictionary = { "day": 5, "kind": "famine_ended", "world": 0, "days": 30 }
	var start: Dictionary = { "day": 0, "kind": "galaxy_generated", "world": -1, "days": 0 }
	assert_str(FactionsDebugFormat.chronicle_line(began, g, goods)) \
			.is_equal("Year 1, day 5: Famine on Marmund II: people are dying of hunger and thirst.")
	assert_str(FactionsDebugFormat.chronicle_line(ended, g, goods)) \
			.is_equal("Year 0, day 5: The famine on Elsk Prime is over after 30 days.")
	assert_str(FactionsDebugFormat.chronicle_line(start, g, goods)) \
			.is_equal("Year 0, day 0: The galaxy takes shape.")
