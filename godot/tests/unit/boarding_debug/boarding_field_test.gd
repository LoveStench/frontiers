extends GdUnitTestSuite
## Unit tests for scripts/boarding_debug/boarding_field.gd.

const SCENE: String = "res://scenes/boarding_debug/boarding_field.tscn"


func _make_field() -> BoardingField:
	var field: BoardingField = auto_free(load(SCENE).instantiate()) as BoardingField
	add_child(field)
	return field


func test_pixels_and_tiles_round_trip() -> void:
	var field: BoardingField = _make_field()
	assert_vector(field.to_tiles(field.to_px(Vector2(3.5, 7.25)))).is_equal(Vector2(3.5, 7.25))


func test_zone_colour_vacuum_beats_fire() -> void:
	var field: BoardingField = _make_field()
	var zone: Dictionary = { "pressure_kpa": 5.0, "fire": 0.5, "powered": true }
	assert_object(field.zone_colour(zone)).is_equal(field.vacuum_colour)


func test_zone_colour_unpowered_is_dark() -> void:
	var field: BoardingField = _make_field()
	var zone: Dictionary = { "pressure_kpa": 100.0, "fire": 0.0, "powered": false }
	assert_object(field.zone_colour(zone)).is_equal(field.dark_colour)


func test_set_data_sizes_field_to_ship() -> void:
	var field: BoardingField = _make_field()
	field.set_data({ "width": 10, "height": 5 }, { }, { })
	assert_vector(field.custom_minimum_size).is_equal(
		Vector2(10, 5) * field.tile_px + field.margin_px * 2.0
	)
