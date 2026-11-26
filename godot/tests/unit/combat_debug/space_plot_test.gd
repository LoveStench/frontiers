extends GdUnitTestSuite
## Unit tests for scripts/combat_debug/space_plot.gd.

const SCENE: String = "res://scenes/combat_debug/space_plot.tscn"


func _make_plot() -> SpacePlot:
	var plot: SpacePlot = auto_free(load(SCENE).instantiate()) as SpacePlot
	add_child(plot)
	plot.size = Vector2(800, 300)
	return plot


func test_ships_sit_left_and_right() -> void:
	var plot: SpacePlot = _make_plot()
	assert_float(plot.ship_position(0, 3000.0).x).is_less(plot.ship_position(1, 3000.0).x)


func test_longer_range_draws_ships_further_apart() -> void:
	var plot: SpacePlot = _make_plot()
	var near: float = plot.ship_position(1, 1000.0).x - plot.ship_position(0, 1000.0).x
	var far: float = plot.ship_position(1, 5000.0).x - plot.ship_position(0, 5000.0).x
	assert_float(far).is_greater(near)


func test_range_beyond_maximum_is_capped() -> void:
	var plot: SpacePlot = _make_plot()
	assert_vector(plot.ship_position(1, 60000.0)).is_equal(plot.ship_position(1, plot.max_range_m))


func test_arc_centres_match_sim_convention() -> void:
	assert_float(SpacePlot.arc_centre("port")).is_equal(90.0)
	assert_float(SpacePlot.arc_centre("starboard")).is_equal(-90.0)
	assert_float(SpacePlot.arc_centre("forward")).is_equal(0.0)
