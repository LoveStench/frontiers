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
		"hegemony": 57,
		"hegemon": false,
		"coalition_against": -1,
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
		"Federation of Sol: holds 2 worlds (peak 3); hegemony 57%; 12,500 cr; "
		+ "led by Ines Varga, Cautious diplomat\n"
		+ "Pacts: Merchants of the Glacier (to year 10)\n"
		+ "Coalition: none\n" + "Knows 2 of 3 worlds; 1 news items heard",
	)


func test_summary_marks_the_hegemon() -> void:
	var f: Dictionary = _faction()
	f["hegemon"] = true
	assert_str(FactionsDebugFormat.summary(f, NAMES)).contains("hegemony 57% (the hegemon);")


func test_summary_names_the_power_its_coalition_stands_against() -> void:
	var f: Dictionary = _faction()
	f["coalition_against"] = 1
	assert_str(FactionsDebugFormat.summary(f, NAMES)).contains(
		"Coalition: against Merchants of the Glacier"
	)


func test_chronicle_lines_for_coalitions() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var left: Dictionary = _event("coalition_left", 0, 1)
	left["days"] = 900
	assert_str(FactionsDebugFormat.chronicle_line(_event("coalition_joined", 0, 1), g, NAMES)).is_equal(
		"Year 0, day 40: Federation of Sol joins the coalition against Merchants of the Glacier."
	)
	assert_str(FactionsDebugFormat.chronicle_line(left, g, NAMES)).is_equal(
		"Year 0, day 40: Federation of Sol leaves the coalition against "
		+ "Merchants of the Glacier after 900 days."
	)


func test_chronicle_lines_for_fates() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var back: Dictionary = _event("faction_returned", 1, -1)
	back["world"] = 2
	assert_str(FactionsDebugFormat.chronicle_line(_event("faction_absorbed", 1, 0), g, NAMES)).is_equal(
		"Year 0, day 40: Merchants of the Glacier is beaten; its survivors join Federation of Sol."
	)
	assert_str(FactionsDebugFormat.chronicle_line(_event("faction_collapsed", 1, -1), g, NAMES)).is_equal(
		"Year 0, day 40: Merchants of the Glacier is beaten; its survivors turn pirate."
	)
	assert_str(FactionsDebugFormat.chronicle_line(back, g, NAMES)).is_equal(
		"Year 0, day 40: Merchants of the Glacier is back, holding Marmund II."
	)


func test_chronicle_lines_for_favours() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	assert_str(FactionsDebugFormat.chronicle_line(_event("favours_began", 1, -1), g, NAMES)).is_equal(
		"Year 0, day 40: Merchants of the Glacier pays to hold the loyalty of its far worlds."
	)
	assert_str(FactionsDebugFormat.chronicle_line(_event("favours_failed", 1, 9000), g, NAMES)).is_equal(
		"Year 0, day 40: Merchants of the Glacier can no longer buy its far worlds' loyalty "
		+ "(9000 credits spent)."
	)


func test_chronicle_lines_for_hegemony() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var began: Dictionary = _event("hegemony_began", 1, 70)
	var ended: Dictionary = _event("hegemony_ended", 1, -1)
	ended["days"] = 400
	assert_str(FactionsDebugFormat.chronicle_line(began, g, NAMES)).is_equal(
		"Year 0, day 40: Merchants of the Glacier becomes the galaxy's hegemon, "
		+ "with 70% of its power."
	)
	assert_str(FactionsDebugFormat.chronicle_line(ended, g, NAMES)).is_equal(
		"Year 0, day 40: Merchants of the Glacier's hegemony ends after 400 days."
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


func test_chronicle_line_for_an_overthrown_leader() -> void:
	var e: Dictionary = _event("leader_succeeded", 0, 2)
	e["note"] = "Vorr Ironjaw, Warlord"
	var line: String = FactionsDebugFormat.chronicle_line(e, TradeFixtures.galaxy(), NAMES)
	assert_str(line).is_equal(
		"Year 0, day 40: Federation of Sol's leader is overthrown by Vorr Ironjaw, Warlord."
	)


func test_military_lists_wars_fleets_and_building() -> void:
	var f: Dictionary = _faction()
	f["wars"] = [{ "with": 1, "days": 120 }]
	f["fleets"] = [
		{ "id": 3, "ships": 5, "strength": 14, "system": 1, "hungry_days": 0 },
		{ "id": 4, "ships": 2, "strength": 4, "system": -1, "hungry_days": 3 },
	]
	f["building"] = 1
	var lines: PackedStringArray = (
		FactionsDebugFormat.military(f, TradeFixtures.galaxy(), NAMES).split("\n")
	)
	assert_array(Array(lines)).is_equal(
		[
			"Wars: Merchants of the Glacier (120 days)",
			"Fleets: #3 5 ships, strength 14, at Marmund; "
			+ "#4 2 ships, strength 4, under way, hungry 3 d; 1 building",
		]
	)


func test_military_at_peace_without_fleets_says_none() -> void:
	assert_str(FactionsDebugFormat.military(_faction(), TradeFixtures.galaxy(), NAMES)) \
			.is_equal("Wars: none\nFleets: none")


func test_pirates_line_lists_cells_or_none() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var cells: Array = [{ "id": 1, "clan": "Red Talon", "haven": 2, "system": 0, "ships": 4 }]
	assert_str(FactionsDebugFormat.pirates_line(cells, g)) \
			.is_equal("Pirates: Red Talon at Elsk (haven Marmund II), 4 ships")
	assert_str(FactionsDebugFormat.pirates_line([], g)).is_equal("Pirates: none")


func test_chronicle_lines_for_wars_and_pirates() -> void:
	var g: Dictionary = TradeFixtures.galaxy()
	var peace: Dictionary = _event("peace_made", 0, 1)
	peace["days"] = 200
	var battle: Dictionary = _event("battle_fought", 0, 1)
	battle.merge({ "system": 2, "lost_a": 1, "lost_b": 3 }, true)
	var formed: Dictionary = _event("pirate_cell_formed", 2, -1)
	formed["world"] = 2
	formed["note"] = "Red Talon"
	var gone: Dictionary = _event("pirate_cell_gone", 2, -1)
	gone["note"] = "Red Talon"
	var absorbed: Dictionary = _event("clan_absorbed", 0, 1)
	absorbed["note"] = "The Red Talon clan beats the Long Knife clan"
	var sacked: Dictionary = _event("clan_scattered", 0, 2)
	sacked.merge({ "note": "Red Talon", "world": 2 }, true)
	var lines: Array[String] = []
	for e: Dictionary in [
		_event("war_declared", 1, 0),
		peace,
		battle,
		formed,
		gone,
		absorbed,
		sacked,
	]:
		lines.append(FactionsDebugFormat.chronicle_line(e, g, NAMES))
	assert_array(lines).is_equal(
		[
			"Year 0, day 40: Merchants of the Glacier declares war on Federation of Sol.",
			"Year 0, day 40: Federation of Sol and Merchants of the Glacier make peace "
			+ "after 200 days of war.",
			"Year 0, day 40: Battle at Fenovane: Federation of Sol loses 1 ship, "
			+ "Merchants of the Glacier loses 3.",
			"Year 0, day 40: The Red Talon clan makes its haven at Marmund II.",
			"Year 0, day 40: The Red Talon clan loses its last ship.",
			"Year 0, day 40: The Red Talon clan beats the Long Knife clan, taking in its ships.",
			"Year 0, day 40: Federation of Sol sacks the Red Talon clan's haven; "
			+ "the survivors settle at Marmund II.",
		]
	)
