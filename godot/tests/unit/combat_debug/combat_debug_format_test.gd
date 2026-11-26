extends GdUnitTestSuite
## Unit tests for scripts/combat_debug/combat_debug_format.gd.

const LAYOUT: Dictionary = {
	"rooms": [{ "label": "Bridge" }],
	"zones": [{ "room": 0 }],
	"systems": [{ "id": "fore_gun" }],
}


func test_ship_name_known_and_unknown() -> void:
	assert_str(CombatDebugFormat.ship_name(0)).is_equal("Your Skiff")
	assert_str(CombatDebugFormat.ship_name(1)).is_equal("Raider")
	assert_str(CombatDebugFormat.ship_name(5)).is_equal("Ship 5")


func test_heading_left_ship_faces_right_when_bow_on() -> void:
	assert_float(CombatDebugFormat.heading_deg(0, 0.0)).is_equal(0.0)


func test_heading_right_ship_faces_left_when_bow_on() -> void:
	assert_float(CombatDebugFormat.heading_deg(1, 0.0)).is_equal(180.0)


func test_heading_follows_bearing() -> void:
	assert_float(CombatDebugFormat.heading_deg(0, 90.0)).is_equal(90.0)


func test_range_text_km_and_m() -> void:
	assert_str(CombatDebugFormat.range_text(1800.0)).is_equal("1.8 km")
	assert_str(CombatDebugFormat.range_text(650.0)).is_equal("650 m")


func test_outcome_text() -> void:
	assert_str(CombatDebugFormat.outcome_text(-1)).is_equal("fighting")
	assert_str(CombatDebugFormat.outcome_text(1)).is_equal("Raider wins")
	assert_str(CombatDebugFormat.outcome_text(2)).is_equal("draw")


func test_format_volley_fired_names_weapon() -> void:
	var event: Dictionary = { "kind": "volley_fired", "ship": 0, "system": 0 }
	assert_str(CombatDebugFormat.format_event(event, [LAYOUT, LAYOUT])).is_equal(
		"Your Skiff fired fore_gun"
	)


func test_format_volley_hit_shows_split() -> void:
	var event: Dictionary = { "kind": "volley_hit", "ship": 1, "absorbed": 70, "value": 70 }
	var line: String = CombatDebugFormat.format_event(event, [LAYOUT, LAYOUT])
	assert_str(line).is_equal("Volley hit Raider (shield 7.0, hull 7.0)")


func test_format_combat_ended_draw() -> void:
	var event: Dictionary = { "kind": "combat_ended", "value": 255 }
	assert_str(CombatDebugFormat.format_event(event, [])).is_equal("Fight over: draw")


func test_format_unknown_kind_is_skipped() -> void:
	assert_str(CombatDebugFormat.format_event({ "kind": "door" }, [])).is_empty()
