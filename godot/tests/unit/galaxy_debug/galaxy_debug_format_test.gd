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
