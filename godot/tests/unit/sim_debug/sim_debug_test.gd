extends GdUnitTestSuite
## Unit tests for scripts/sim_debug/sim_debug.gd.

const SCENE: String = "res://scenes/sim_debug/sim_debug.tscn"


func _make_view() -> SimDebug:
	var view: SimDebug = auto_free(load(SCENE).instantiate()) as SimDebug
	add_child(view)
	return view


func _bridge(view: SimDebug) -> SimBridge:
	return view.get_node("SimBridge") as SimBridge


func test_format_clock_pads_hour() -> void:
	assert_str(SimDebug.format_clock(12, 7)).is_equal("Day 12, 07:00")


func test_format_clock_zero() -> void:
	assert_str(SimDebug.format_clock(0, 0)).is_equal("Day 0, 00:00")


func test_format_event_met() -> void:
	var event: Dictionary = { "id": 5, "day": 1, "hour": 2, "kind": "met", "a": 3, "b": 9 }
	assert_str(SimDebug.format_event(event)).is_equal("#5  Day 1, 02:00  Drifter 3 met Drifter 9")


func test_format_event_border_westward() -> void:
	var event: Dictionary = {
		"id": 1,
		"day": 0,
		"hour": 4,
		"kind": "border",
		"drifter": 7,
		"eastward": false,
	}
	assert_str(SimDebug.format_event(event)).ends_with("Drifter 7 crossed the border heading west")


func test_format_event_unknown_kind_is_shown_raw() -> void:
	var event: Dictionary = { "id": 2, "kind": "mystery" }
	assert_str(SimDebug.format_event(event)).contains("mystery")


func test_first_snapshot_fills_hash_and_seed() -> void:
	var view: SimDebug = _make_view()
	await assert_func(_bridge(view), "has_snapshot").wait_until(3000).is_true()
	await await_idle_frame()
	var hash_label: Label = view.get_node("%HashLabel") as Label
	var seed_edit: LineEdit = view.get_node("%SeedEdit") as LineEdit
	assert_str(hash_label.text).starts_with("State hash: ")
	assert_str(seed_edit.text).starts_with("F1-")


func test_bad_seed_shows_error() -> void:
	var view: SimDebug = _make_view()
	var seed_edit: LineEdit = view.get_node("%SeedEdit") as LineEdit
	var error_label: Label = view.get_node("%ErrorLabel") as Label
	seed_edit.text = "not a seed"
	(view.get_node("%NewGameButton") as Button).pressed.emit()
	await assert_func(error_label, "get_text").wait_until(3000).is_equal(
		"That is not a seed. Seeds look like F1-0.0.0-1A2B3C4D-XXXX-XXXX-XXXX-XXXX-XXXX-XX."
	)


func test_select_fast_forward_advances_days() -> void:
	var view: SimDebug = _make_view()
	view.select_speed(3)
	await assert_func(_bridge(view), "day").wait_until(3000).is_not_equal(0)


func test_toggle_pause_pauses_running_sim() -> void:
	var view: SimDebug = _make_view()
	view.select_speed(0)
	await assert_func(_bridge(view), "is_paused").wait_until(3000).is_false()
	view.toggle_pause()
	await assert_func(_bridge(view), "is_paused").wait_until(3000).is_true()
