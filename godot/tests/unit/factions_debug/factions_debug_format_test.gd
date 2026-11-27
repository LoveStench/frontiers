extends GdUnitTestSuite
## Unit tests for scripts/factions_debug/factions_debug_format.gd.

const NAMES: Array[String] = ["Federation of Sol", "Merchants of the Glacier"]


func _faction() -> Dictionary:
	return {
		"name": "Federation of Sol",
		"seen_day": PackedInt64Array([10, -1, 4]),
		"people": PackedInt64Array([2000000, 0, 500000]),
		"short": PackedInt64Array([0b10, 0, 0]),
		"ruler": PackedInt64Array([0, -1, -1]),
		"heard": [{ }],
		"held": 2,
		"peak": 3,
		"treasury": 12500,
		"leader": "Ines Varga, Cautious diplomat",
		"pacts": [{ "with": 1, "until_day": 3650 }],
		"influence": PackedInt64Array([700, 0, 100]),
	}


func _state() -> Dictionary:
	var other: Dictionary = {
		"name": "Merchants of the Glacier",
		"influence": PackedInt64Array([200, 0, 650]),
	}
	return { "factions": [_faction(), other], "control": PackedInt64Array([0, -1, 1]) }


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


func test_names_lists_factions_in_order() -> void:
	assert_array(FactionsDebugFormat.names(_state())).is_equal(NAMES)


func test_side_name_minus_one_is_independence() -> void:
	assert_str(FactionsDebugFormat.side_name(1, NAMES)).is_equal("Merchants of the Glacier")
	assert_str(FactionsDebugFormat.side_name(-1, NAMES)).is_equal("independence")


func test_summary_shows_holdings_pacts_and_knowledge() -> void:
	assert_str(FactionsDebugFormat.summary(_faction(), NAMES)).is_equal(
		"Federation of Sol: holds 2 worlds (peak 3); 12,500 cr; "
		+ "led by Ines Varga, Cautious diplomat\n"
		+ "Pacts: Merchants of the Glacier (to year 10)\n"
		+ "Knows 2 of 3 worlds; 1 news items heard",
	)


func test_summary_without_pacts_says_none() -> void:
	var f: Dictionary = _faction()
	f["pacts"] = []
	assert_str(FactionsDebugFormat.summary(f, NAMES)).contains("Pacts: none")


func test_goods_in_lists_names_or_none() -> void:
	assert_str(FactionsDebugFormat.goods_in(0b11, TradeFixtures.goods())).is_equal("Water, Ore")
	assert_str(FactionsDebugFormat.goods_in(0, TradeFixtures.goods())).is_equal("none")


func test_world_lines_belief_then_truth() -> void:
	var market: Dictionary = { "people": 2100000, "short": 0 }
	var lines: Array[String] = FactionsDebugFormat.world_lines(
		0,
		_faction(),
		market,
		TradeFixtures.galaxy(),
		TradeFixtures.goods(),
		12,
		_state(),
	)
	assert_array(lines).is_equal(
		[
			"Elsk Prime: seen 2 d ago; 2000 k people; short of Ore; held by Federation of Sol",
			"  truth: 2100 k people; short of none; held by Federation of Sol; influence 700 / 200",
		]
	)


func test_world_lines_unknown_world() -> void:
	var market: Dictionary = { "people": 0, "short": 0 }
	var lines: Array[String] = FactionsDebugFormat.world_lines(
		1,
		_faction(),
		market,
		TradeFixtures.galaxy(),
		TradeFixtures.goods(),
		12,
		_state(),
	)
	assert_str(lines[0]).is_equal("Elsk Station: nothing known")
	assert_str(lines[1]).contains("held by independence")


func test_chronicle_lines_read_as_sentences() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var began: Dictionary = { "day": 370, "kind": "famine_began", "world": 2, "days": 0 }
	var ended: Dictionary = { "day": 5, "kind": "famine_ended", "world": 0, "days": 30 }
	var start: Dictionary = { "day": 0, "kind": "galaxy_generated", "world": -1, "days": 0 }
	assert_str(FactionsDebugFormat.chronicle_line(began, g, NAMES)) \
			.is_equal("Year 1, day 5: Famine on Marmund II: people are dying of hunger and thirst.")
	assert_str(FactionsDebugFormat.chronicle_line(ended, g, NAMES)) \
			.is_equal("Year 0, day 5: The famine on Elsk Prime is over after 30 days.")
	assert_str(FactionsDebugFormat.chronicle_line(start, g, NAMES)) \
			.is_equal("Year 0, day 0: The galaxy takes shape.")


func _event(kind: String, a: int, b: int) -> Dictionary:
	return { "day": 40, "kind": kind, "world": 0, "days": 0, "a": a, "b": b, "note": "" }


func test_chronicle_lines_for_factions() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var leader: Dictionary = _event("leader_succeeded", 1, 1)
	leader["note"] = "Ylva Rimeholt, Careful broker"
	var lines: Array[String] = []
	for e: Dictionary in [
		_event("world_changed_hands", -1, 0),
		_event("pact_signed", 0, 1),
		_event("pact_lapsed", 0, 1),
		_event("pact_broken", 1, 0),
		leader,
	]:
		lines.append(FactionsDebugFormat.chronicle_line(e, g, NAMES))
	assert_array(lines).is_equal(
		[
			"Year 0, day 40: Elsk Prime passes from independence to Federation of Sol.",
			"Year 0, day 40: Federation of Sol and Merchants of the Glacier sign a pact.",
			"Year 0, day 40: The pact between Federation of Sol and Merchants of the Glacier lapses.",
			"Year 0, day 40: Merchants of the Glacier breaks its pact with Federation of Sol.",
			"Year 0, day 40: Merchants of the Glacier has a new leader in desperate times: "
			+ "Ylva Rimeholt, Careful broker.",
		]
	)
