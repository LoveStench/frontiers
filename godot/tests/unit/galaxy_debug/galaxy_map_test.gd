extends GdUnitTestSuite
## Unit tests for scripts/galaxy_debug/galaxy_map.gd.


func _make_map() -> GalaxyMap:
	var map: GalaxyMap = auto_free(GalaxyMap.new()) as GalaxyMap
	map.size = Vector2(400, 300)
	add_child(map)
	map.set_galaxy(
		{
			"regions": [{ "centre": Vector2.ZERO, "role": "home_central" }],
			"systems": [
				{ "pos": Vector2(-50, 0), "region": 0 },
				{ "pos": Vector2(50, 20), "region": -1, "chokepoint": true },
			],
			"lanes": [{ "a": 0, "b": 1, "hours": 12 }],
			"worlds": [{ "system": 1, "kind": "water" }],
		}
	)
	return map


func test_pixels_and_map_round_trip() -> void:
	var map: GalaxyMap = _make_map()
	assert_vector(map.to_map(map.to_px(Vector2(12.5, -7)))).is_equal_approx(
		Vector2(12.5, -7),
		Vector2(0.001, 0.001),
	)


func test_fit_view_puts_every_system_on_screen() -> void:
	var map: GalaxyMap = _make_map()
	for pos: Vector2 in [Vector2(-50, 0), Vector2(50, 20)]:
		assert_bool(Rect2(Vector2.ZERO, map.size).has_point(map.to_px(pos))).is_true()


func test_system_at_finds_nearest_within_radius() -> void:
	var map: GalaxyMap = _make_map()
	var px: Vector2 = map.to_px(Vector2(50, 20))
	assert_int(map.system_at(px + Vector2(3, 0))).is_equal(1)
	assert_int(map.system_at(px + Vector2(100, 100))).is_equal(-1)


func test_select_emits_and_remembers() -> void:
	var map: GalaxyMap = _make_map()
	monitor_signals(map)
	map.select(1)
	assert_int(map.selected).is_equal(1)
	await assert_signal(map).is_emitted("system_selected", [1])


func test_zoom_at_keeps_the_point_under_the_mouse() -> void:
	var map: GalaxyMap = _make_map()
	var px: Vector2 = Vector2(120, 80)
	var before: Vector2 = map.to_map(px)
	map.zoom_at(px, 2.0)
	assert_vector(map.to_map(px)).is_equal_approx(before, Vector2(0.01, 0.01))


func test_zoom_is_clamped() -> void:
	var map: GalaxyMap = _make_map()
	for i: int in 100:
		map.zoom_at(Vector2.ZERO, 2.0)
	assert_float(map.zoom).is_equal(GalaxyMap.ZOOM_RANGE.y)


func test_new_galaxy_clears_selection() -> void:
	var map: GalaxyMap = _make_map()
	map.select(0)
	map.set_galaxy({ "systems": [] })
	assert_int(map.selected).is_equal(-1)


func test_region_colour_unclaimed_is_grey() -> void:
	var map: GalaxyMap = _make_map()
	assert_object(map.region_colour(-1)).is_equal(map.unclaimed_colour)
	assert_object(map.region_colour(6)).is_equal(GalaxyMap.REGION_COLOURS[0])
