extends GdUnitTestSuite
## End-to-end: the game boots into the sim debug view; the input-map actions
## drive the Rust sim, and save/load restores a run.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"
const SAVE_PATH: String = "user://e2e_test.frsave"

var _runner: GdUnitSceneRunner


func before_test() -> void:
	_runner = scene_runner(MAIN_SCENE)
	await _runner.await_func_on(_bridge(), "has_snapshot").wait_until(3000).is_true()


func after_test() -> void:
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE_PATH))


func _bridge() -> SimBridge:
	return _runner.find_child("SimBridge") as SimBridge


func _label(name: String) -> Label:
	return _runner.find_child(name) as Label


func test_fast_forward_action_advances_clock() -> void:
	_runner.simulate_action_pressed("sim_speed_4")
	await _runner.await_func_on(_bridge(), "day").wait_until(3000).is_not_equal(0)
	await _runner.simulate_frames(2)
	assert_str(_label("ClockLabel").text).is_not_equal("Day 0, 00:00")
	assert_str(_label("SpeedLabel").text).is_equal("speed: FF")


func test_pause_action_stops_and_resumes() -> void:
	_runner.simulate_action_pressed("sim_speed_1")
	await _runner.await_func_on(_bridge(), "is_paused").wait_until(3000).is_false()
	_runner.simulate_action_pressed("sim_pause_toggle")
	await _runner.await_func_on(_bridge(), "is_paused").wait_until(3000).is_true()
	await _runner.simulate_frames(2)
	assert_str(_label("SpeedLabel").text).is_equal("paused")


func test_save_then_load_restores_hash() -> void:
	var view: SimDebug = _runner.find_child("SimDebug") as SimDebug
	view.save_path = SAVE_PATH
	var saved_hash: String = _bridge().state_hash_hex()
	(_runner.find_child("SaveButton") as Button).pressed.emit()
	await _runner.await_func_on(_label("StatusLabel"), "get_text").wait_until(3000).is_not_equal("")
	_runner.simulate_action_pressed("sim_speed_4")
	await _runner.await_func_on(_bridge(), "state_hash_hex").wait_until(3000).is_not_equal(
		saved_hash
	)
	_runner.simulate_action_pressed("sim_pause_toggle")
	await _runner.await_func_on(_bridge(), "is_paused").wait_until(3000).is_true()
	(_runner.find_child("LoadButton") as Button).pressed.emit()
	await _runner.await_func_on(_bridge(), "state_hash_hex").wait_until(3000).is_equal(saved_hash)
