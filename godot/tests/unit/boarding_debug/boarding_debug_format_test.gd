extends GdUnitTestSuite
## Unit tests for scripts/boarding_debug/boarding_debug_format.gd.


func _enemies() -> Array:
	return [{ "kind": "captain", "state": "guard" }, { "kind": "elite", "state": "dead" }]


func test_weapon_text_rifle() -> void:
	var officer: Dictionary = { "weapon": 0, "magazine": 18, "spares": 2 }
	assert_str(BoardingDebugFormat.weapon_text(officer)).is_equal("Rifle  18 · mags 2")


func test_weapon_text_sidearm_unlimited_and_reloading() -> void:
	var officer: Dictionary = { "weapon": 1, "magazine": 0, "spares": -1, "reloading": true }
	assert_str(BoardingDebugFormat.weapon_text(officer)).is_equal("Sidearm  0 · mags ∞ · reloading")


func test_unit_name() -> void:
	assert_str(BoardingDebugFormat.unit_name(0, _enemies())).is_equal("Officer")
	assert_str(BoardingDebugFormat.unit_name(2, _enemies())).is_equal("Elite")
	assert_str(BoardingDebugFormat.unit_name(9, _enemies())).is_equal("Enemy 9")


func test_roster_text() -> void:
	assert_str(BoardingDebugFormat.roster_text(_enemies())).is_equal(
		"Captain · on guard\nElite · down"
	)


func test_outcome_text() -> void:
	assert_str(BoardingDebugFormat.outcome_text("surrendered")).contains("surrenders")
	assert_str(BoardingDebugFormat.outcome_text("")).contains("kill the captain")


func test_usable_text_airlock_vents() -> void:
	var layout: Dictionary = { "doors": [{ "b": -1 }] }
	var doors: PackedInt64Array = PackedInt64Array([1])
	assert_str(BoardingDebugFormat.usable_text("door:0", layout, doors)).is_equal(
		"E  Vent airlock (opens to space)"
	)


func test_usable_text_open_door_closes() -> void:
	var layout: Dictionary = { "doors": [{ "b": 2 }] }
	var doors: PackedInt64Array = PackedInt64Array([0])
	assert_str(BoardingDebugFormat.usable_text("door:0", layout, doors)).is_equal("E  Close door")


func test_usable_text_breaker_and_nothing() -> void:
	var doors: PackedInt64Array = PackedInt64Array()
	assert_str(BoardingDebugFormat.usable_text("breaker:1", { }, doors)).is_equal("E  Flip breaker")
	assert_str(BoardingDebugFormat.usable_text("", { }, doors)).is_empty()


func test_format_event_kill_names_unit() -> void:
	var event: Dictionary = { "kind": "unit_killed", "unit": 1 }
	assert_str(BoardingDebugFormat.format_event(event, _enemies())).is_equal("Captain down")


func test_format_event_skips_shots() -> void:
	assert_str(BoardingDebugFormat.format_event({ "kind": "shot", "unit": 0 }, [])).is_empty()
