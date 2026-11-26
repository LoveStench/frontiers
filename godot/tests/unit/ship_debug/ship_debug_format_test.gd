extends GdUnitTestSuite
## Unit tests for scripts/ship_debug/ship_debug_format.gd.

const LAYOUT: Dictionary = {
	"rooms": [{ "label": "Bridge" }, { "label": "Cargo" }],
	"zones": [{ "room": 0 }, { "room": 1 }],
	"doors": [{ "id": "door_a" }],
	"systems": [{ "id": "reactor" }],
	"conduits": [{ "id": "conduit_a" }],
}


func test_format_clock_zero() -> void:
	assert_str(ShipDebugFormat.format_clock(0, 20)).is_equal("Day 0 · 00:00:00.00")


func test_format_clock_hundredths() -> void:
	assert_str(ShipDebugFormat.format_clock(247, 20)).is_equal("Day 0 · 00:00:12.35")


func test_format_clock_rolls_over_day() -> void:
	assert_str(ShipDebugFormat.format_clock(86400 * 20, 20)).is_equal("Day 1 · 00:00:00.00")


func test_band_o2_levels() -> void:
	var o2: ShipDebugFormat.Overlay = ShipDebugFormat.Overlay.O2
	assert_int(ShipDebugFormat.band(o2, { "o2_kpa": 21.0 })).is_equal(0)
	assert_int(ShipDebugFormat.band(o2, { "o2_kpa": 17.0 })).is_equal(1)
	assert_int(ShipDebugFormat.band(o2, { "o2_kpa": 12.0 })).is_equal(2)
	assert_int(ShipDebugFormat.band(o2, { "o2_kpa": 0.0 })).is_equal(3)


func test_band_temperature_lower_is_better() -> void:
	var temp: ShipDebugFormat.Overlay = ShipDebugFormat.Overlay.TEMP
	assert_int(ShipDebugFormat.band(temp, { "temp_c": 20.0 })).is_equal(0)
	assert_int(ShipDebugFormat.band(temp, { "temp_c": 150.0 })).is_equal(3)


func test_band_power_off_is_worst() -> void:
	var power: ShipDebugFormat.Overlay = ShipDebugFormat.Overlay.POWER
	assert_int(ShipDebugFormat.band(power, { "powered": false })).is_equal(3)
	assert_int(ShipDebugFormat.band(power, { "powered": true })).is_equal(0)


func test_band_missing_reading_counts_as_zero() -> void:
	assert_int(ShipDebugFormat.band(ShipDebugFormat.Overlay.PRESSURE, { })).is_equal(3)


func test_zone_name_uses_room_label() -> void:
	assert_str(ShipDebugFormat.zone_name(LAYOUT, 1)).is_equal("Cargo")


func test_zone_name_out_of_range() -> void:
	assert_str(ShipDebugFormat.zone_name(LAYOUT, 9)).is_equal("zone 9")


func test_format_event_fire_started() -> void:
	var event: Dictionary = { "kind": "fire_started", "zone": 1, "tick": 20, "value": 0 }
	var names: Array[String] = []
	var line: String = ShipDebugFormat.format_event(event, LAYOUT, names, 20)
	assert_str(line).is_equal("00:00:01.00  Fire started in Cargo")


func test_format_event_breach_shows_area() -> void:
	var event: Dictionary = { "kind": "breached", "zone": 0, "tick": 0, "value": 500 }
	var names: Array[String] = []
	assert_str(ShipDebugFormat.format_event(event, LAYOUT, names, 20)).ends_with(
		"Hull breach in Bridge (0.05 m²)"
	)


func test_format_event_crew_died_uses_name() -> void:
	var event: Dictionary = { "kind": "crew_died", "crew": 0, "tick": 0, "value": 0 }
	var names: Array[String] = ["Ava"]
	assert_str(ShipDebugFormat.format_event(event, LAYOUT, names, 20)).ends_with("Ava died")


func test_format_event_toy_kind_is_skipped() -> void:
	var event: Dictionary = { "kind": "met", "tick": 0 }
	var names: Array[String] = []
	assert_str(ShipDebugFormat.format_event(event, LAYOUT, names, 20)).is_empty()
