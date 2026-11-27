extends GdUnitTestSuite
## End-to-end: open the Boarding tab and play it through the input map:
## walk with WASD, switch weapon, and fire with the mouse button.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"

var _runner: GdUnitSceneRunner


func before_test() -> void:
	_runner = scene_runner(MAIN_SCENE)
	# The dev views sit behind F12 from Stage 7; the game opens on the trade screen.
	_runner.simulate_action_pressed("dev_views_toggle")
	(_runner.find_child("Tabs") as TabContainer).current_tab = 3
	await _runner.await_func_on(_bridge(), "has_boarding").wait_until(3000).is_true()
	await _runner.simulate_frames(5)


func _bridge() -> SimBridge:
	return _runner.find_child("SimBridge") as SimBridge


func _officer() -> Dictionary:
	return _bridge().boarding_state().get("officer", { })


func _x() -> float:
	return (_officer().get("pos", Vector2.ZERO) as Vector2).x


func _moved_left_of(start: float) -> bool:
	return _x() < start - 0.5


func _weapon() -> int:
	return _officer().get("weapon", -1)


func _played(cue: String) -> bool:
	return cue in (_runner.find_child("BoardingAudio") as BoardingAudio).played


func test_holding_a_walks_west() -> void:
	var start: float = _x()
	_runner.simulate_action_press("board_move_left")
	await _runner.await_func_on(self, "_moved_left_of", start).wait_until(5000).is_true()
	_runner.simulate_action_release("board_move_left")


func test_key_2_switches_to_the_sidearm() -> void:
	_runner.simulate_action_pressed("board_weapon_2")
	await _runner.await_func_on(self, "_weapon").wait_until(3000).is_equal(1)


func test_mouse_button_fires() -> void:
	_runner.simulate_action_press("board_fire")
	await _runner.await_func_on(self, "_played", "shot_officer").wait_until(3000).is_true()
	_runner.simulate_action_release("board_fire")
