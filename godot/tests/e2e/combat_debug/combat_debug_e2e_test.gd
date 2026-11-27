extends GdUnitTestSuite
## End-to-end: open the Combat tab, give orders through the panel, switch to
## abstract mid-fight, and run the duel to an outcome at x10.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"

var _runner: GdUnitSceneRunner


func before_test() -> void:
	_runner = scene_runner(MAIN_SCENE)
	# The dev views sit behind F12 from Stage 7; the game opens on the trade screen.
	_runner.simulate_action_pressed("dev_views_toggle")
	(_runner.find_child("Tabs") as TabContainer).current_tab = 2
	await _runner.await_func_on(_bridge(), "has_combat").wait_until(3000).is_true()
	await _runner.simulate_frames(2)


func _bridge() -> SimBridge:
	return _runner.find_child("SimBridge") as SimBridge


func _view() -> CombatDebug:
	return _runner.find_child("CombatDebug") as CombatDebug


func _range_m() -> float:
	return _bridge().combat_state().get("range_m", 0.0)


func _range_below(limit: float) -> bool:
	return _range_m() < limit


func _outcome() -> int:
	return _bridge().combat_state().get("outcome", -1)


func test_close_order_shortens_range() -> void:
	var start: float = _range_m()
	(_view().get_node("%OurPanel/%CloseButton") as Button).pressed.emit()
	_runner.simulate_action_pressed("sim_speed_3")
	await _runner.await_func_on(self, "_range_below", start).wait_until(5000).is_true()


func test_fight_switched_to_abstract_still_ends() -> void:
	(_view().get_node("%ModeButton") as Button).pressed.emit()
	await _runner.await_func_on(_bridge(), "is_abstract").wait_until(3000).is_true()
	(_view().get_node("%OurPanel/%CloseButton") as Button).pressed.emit()
	_runner.simulate_action_pressed("sim_speed_3")
	await _runner.await_func_on(self, "_outcome").wait_until(60000).is_not_equal(-1)
	await _runner.simulate_frames(2)
	var outcome: Label = _view().get_node("%OutcomeLabel") as Label
	assert_str(outcome.text).is_not_equal("fighting")
