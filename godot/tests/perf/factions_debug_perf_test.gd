extends GdUnitTestSuite
## Perf probe: the dev Factions tab at fast-forward, so beliefs, tints and
## the chronicle refresh every game hour, with the map zooming every frame
## so it redraws. Wall-clock frame time with vsync and the FPS cap off (see
## galaxy_debug_perf_test.gd); run throttled and leave the PC alone.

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


func test_factions_tab_frame_time_within_budget() -> void:
	var runner: GdUnitSceneRunner = scene_runner(MAIN_SCENE)
	runner.simulate_action_pressed("dev_views_toggle")
	(runner.find_child("Tabs") as TabContainer).current_tab = 4
	var bridge: SimBridge = runner.find_child("SimBridge") as SimBridge
	await runner.await_func_on(bridge, "has_snapshot").wait_until(3000).is_true()
	runner.simulate_action_pressed("sim_speed_4")
	for i: int in WARMUP_FRAMES:
		await get_tree().process_frame
	var map: GalaxyMap = runner.find_child("FactionsMap") as GalaxyMap
	map.select(0)
	var frames_ms: Array[float] = []
	var last: int = Time.get_ticks_usec()
	for i: int in FRAMES:
		map.zoom_at(map.size / 2.0, 1.01 if i % 40 < 20 else 1.0 / 1.01)
		await get_tree().process_frame
		var now: int = Time.get_ticks_usec()
		frames_ms.append((now - last) / 1000.0)
		last = now
	frames_ms.sort()
	var total: float = 0.0
	for v: float in frames_ms:
		total += v
	var p95_ms: float = frames_ms[int(frames_ms.size() * 0.95)]
	print(
		(
			"PERF factions_tab.frame mean_ms=%.3f p95_ms=%.3f worst_ms=%.3f budget_ms=%.1f"
			% [total / frames_ms.size(), p95_ms, frames_ms[-1], BUDGET_MS]
		)
	)
	assert_float(p95_ms).is_less(BUDGET_MS)
