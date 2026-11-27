extends GdUnitTestSuite
## Perf probe: the Boarding tab with the officer firing and enemies fighting.
## Wall-clock frame time with vsync and the FPS cap off (see
## ship_debug_perf_test.gd). Prints PERF lines; run under the throttled
## profile (docs/performance.md). Budget: one 60 fps frame.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"
const BUDGET_MS: float = 16.6
const WARMUP_FRAMES: int = 60
const FRAMES: int = 600

var _saved_vsync: DisplayServer.VSyncMode
var _saved_max_fps: int


func before() -> void:
	_saved_vsync = DisplayServer.window_get_vsync_mode()
	_saved_max_fps = Engine.max_fps
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0


func after() -> void:
	DisplayServer.window_set_vsync_mode(_saved_vsync)
	Engine.max_fps = _saved_max_fps


func test_boarding_tab_frame_time_within_budget() -> void:
	var runner: GdUnitSceneRunner = scene_runner(MAIN_SCENE)
	runner.simulate_action_pressed("dev_views_toggle")
	(runner.find_child("Tabs") as TabContainer).current_tab = 3
	var bridge: SimBridge = runner.find_child("SimBridge") as SimBridge
	await runner.await_func_on(bridge, "has_boarding").wait_until(3000).is_true()
	runner.simulate_action_press("board_fire")
	runner.simulate_action_press("board_move_left")
	for i: int in WARMUP_FRAMES:
		await get_tree().process_frame
	var frames_ms: Array[float] = []
	var last: int = Time.get_ticks_usec()
	for i: int in FRAMES:
		await get_tree().process_frame
		var now: int = Time.get_ticks_usec()
		frames_ms.append((now - last) / 1000.0)
		last = now
	runner.simulate_action_release("board_fire")
	runner.simulate_action_release("board_move_left")
	frames_ms.sort()
	var total: float = 0.0
	for f: float in frames_ms:
		total += f
	var p95_ms: float = frames_ms[int(frames_ms.size() * 0.95)]
	print(
		(
			"PERF boarding_tab.frame mean_ms=%.3f p95_ms=%.3f worst_ms=%.3f budget_ms=%.1f"
			% [total / frames_ms.size(), p95_ms, frames_ms[-1], BUDGET_MS]
		)
	)
	assert_float(p95_ms).is_less(BUDGET_MS)
