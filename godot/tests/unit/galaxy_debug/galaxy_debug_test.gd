extends GdUnitTestSuite
## Unit tests for scripts/galaxy_debug/galaxy_debug.gd, against the real Rust sim.

const SCENE: String = "res://scenes/galaxy_debug/galaxy_debug.tscn"


func _make_view() -> GalaxyDebug:
	var view: GalaxyDebug = auto_free(load(SCENE).instantiate()) as GalaxyDebug
	add_child(view)
	return view


func _bridge(view: GalaxyDebug) -> SimBridge:
	return view.get_node("SimBridge") as SimBridge


func _ready_view() -> GalaxyDebug:
	var view: GalaxyDebug = _make_view()
	await assert_func(_bridge(view), "has_snapshot").wait_until(3000).is_true()
	await await_idle_frame()
	return view


func test_first_snapshot_fills_hash_and_seed() -> void:
	var view: GalaxyDebug = await _ready_view()
	var hash_label: Label = view.get_node("%HashLabel") as Label
	var seed_edit: LineEdit = view.get_node("%SeedEdit") as LineEdit
	assert_str(hash_label.text).starts_with("State hash: ")
	assert_str(seed_edit.text).starts_with("F2-")


func test_first_snapshot_shows_rules_and_regions() -> void:
	var view: GalaxyDebug = await _ready_view()
	assert_str((view.get_node("%RulesSummary") as Label).text).is_equal("10 / 10 pass")
	assert_str((view.get_node("%RegionsText") as Label).text).contains("home, central")
	assert_str((view.get_node("%StatsLabel") as Label).text).starts_with("60 systems")


func test_bad_seed_shows_error() -> void:
	var view: GalaxyDebug = _make_view()
	var seed_edit: LineEdit = view.get_node("%SeedEdit") as LineEdit
	var error_label: Label = view.get_node("%ErrorLabel") as Label
	seed_edit.text = "not a seed"
	(view.get_node("%NewGameButton") as Button).pressed.emit()
	await assert_func(error_label, "get_text").wait_until(3000).is_equal(
		"That is not a seed. Seeds look like F2-0.0.0-1A2B3C4D-XXXX-XXXX-XXXX-XXXX-XXXX-XX."
	)


func test_reroll_makes_a_new_galaxy() -> void:
	var view: GalaxyDebug = await _ready_view()
	var first_seed: String = _bridge(view).seed_string()
	var serial: int = _bridge(view).galaxy_serial()
	view.reroll()
	await assert_func(_bridge(view), "galaxy_serial").wait_until(3000).is_not_equal(serial)
	assert_str(_bridge(view).seed_string()).is_not_equal(first_seed)


func test_selecting_a_system_fills_the_inspector() -> void:
	var view: GalaxyDebug = await _ready_view()
	var map: GalaxyMap = view.get_node("%GalaxyMap") as GalaxyMap
	map.select(0)
	var name: String = _bridge(view).galaxy_state()["systems"][0]["name"]
	assert_str((view.get_node("%SystemName") as Label).text).starts_with(name)
	assert_str((view.get_node("%SystemDetail") as Label).text).contains("Lanes")


func test_clearing_the_selection_shows_the_hint() -> void:
	var view: GalaxyDebug = await _ready_view()
	var map: GalaxyMap = view.get_node("%GalaxyMap") as GalaxyMap
	map.select(0)
	map.select(-1)
	assert_str((view.get_node("%SystemName") as Label).text).is_equal("No system selected")


func test_overlay_checkboxes_drive_the_map() -> void:
	var view: GalaxyDebug = await _ready_view()
	var map: GalaxyMap = view.get_node("%GalaxyMap") as GalaxyMap
	(view.get_node("%HoursCheck") as CheckBox).button_pressed = true
	(view.get_node("%RegionsCheck") as CheckBox).button_pressed = false
	assert_bool(map.show_lane_hours).is_true()
	assert_bool(map.show_regions).is_false()


func test_select_fast_forward_advances_days() -> void:
	var view: GalaxyDebug = _make_view()
	view.select_speed(3)
	await assert_func(_bridge(view), "day").wait_until(3000).is_not_equal(0)


func test_toggle_pause_pauses_running_sim() -> void:
	var view: GalaxyDebug = _make_view()
	view.select_speed(0)
	await assert_func(_bridge(view), "is_paused").wait_until(3000).is_false()
	view.toggle_pause()
	await assert_func(_bridge(view), "is_paused").wait_until(3000).is_true()


func test_view_fits_a_small_window_once_a_galaxy_is_shown() -> void:
	var view: GalaxyDebug = await _ready_view()
	(view.get_node("%GalaxyMap") as GalaxyMap).select(0)
	await await_idle_frame()
	var needed: Vector2 = view.get_node("Margin").get_combined_minimum_size()
	assert_bool(needed.x <= 1280.0 and needed.y <= 720.0) \
			.override_failure_message("view needs %s, more than 1280x720" % needed) \
			.is_true()


func test_economy_panels_fill_from_the_first_snapshot() -> void:
	var view: GalaxyDebug = await _ready_view()
	assert_str((view.get_node("%TradeLabel") as Label).text).starts_with("Galaxy trade today")
	assert_str((view.get_node("%HealthText") as Label).text).contains("Worlds in shortage")
	assert_str((view.get_node("%ShipTitle") as Label).text).is_equal("No ship selected")


func test_selecting_a_system_shows_its_worlds_and_market() -> void:
	var view: GalaxyDebug = await _ready_view()
	(view.get_node("%GalaxyMap") as GalaxyMap).select(0)
	await await_idle_frame()
	assert_int((view.get_node("%WorldTabs") as Container).get_child_count()).is_greater(0)
	assert_str((view.get_node("%MarketInfo") as Label).text).starts_with("Population")
	assert_str((view.get_node("%MarketText") as RichTextLabel).text).contains("[table=4]")
