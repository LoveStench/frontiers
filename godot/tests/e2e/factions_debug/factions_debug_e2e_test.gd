extends GdUnitTestSuite
## End-to-end: the dev Factions tab shows a faction's beliefs filling in as
## ships carry news to its hub, and the chronicle.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"

var _runner: GdUnitSceneRunner


func before_test() -> void:
	_runner = scene_runner(MAIN_SCENE)
	_runner.simulate_action_pressed("dev_views_toggle")
	(_runner.find_child("Tabs") as TabContainer).current_tab = 4
	await _runner.await_func_on(_bridge(), "has_snapshot").wait_until(3000).is_true()
	await _runner.simulate_frames(3)


func _bridge() -> SimBridge:
	return _runner.find_child("SimBridge") as SimBridge


func _news_from_several_systems() -> bool:
	return (_runner.find_child("FactionsMap") as GalaxyMap).system_tints.size() > 3


func _chronicle_has_lines() -> bool:
	return not (_runner.find_child("ChronicleList") as RichTextLabel).text.is_empty()


func test_news_spreads_to_more_systems_as_time_passes() -> void:
	_runner.simulate_action_pressed("sim_speed_4")
	await _runner.await_func_on(self, "_news_from_several_systems").wait_until(10000).is_true()
	assert_str((_runner.find_child("FactionSummary") as Label).text).contains("Knows ")


func test_chronicle_starts_with_the_galaxy() -> void:
	var list: RichTextLabel = _runner.find_child("ChronicleList") as RichTextLabel
	await _runner.await_func_on(self, "_chronicle_has_lines").wait_until(3000).is_true()
	# Newest first, so the galaxy's creation is the last line.
	assert_str(list.text).ends_with("The galaxy takes shape.")


func test_picking_another_faction_changes_the_summary() -> void:
	var picker: OptionButton = _runner.find_child("FactionPicker") as OptionButton
	await _runner.await_func_on(picker, "get_item_count").wait_until(3000).is_equal(3)
	picker.select(2)
	picker.item_selected.emit(2)
	await _runner.simulate_frames(2)
	assert_str((_runner.find_child("FactionSummary") as Label).text).starts_with(
		picker.get_item_text(2)
	)
