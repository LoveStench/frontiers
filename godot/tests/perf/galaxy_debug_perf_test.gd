extends GdUnitTestSuite
## Perf probe: the Galaxy tab at x10 with every overlay on, the map zooming
## every frame (so it redraws every frame) and a system selected.
## Measures wall-clock frame time with vsync and the FPS cap off, so a frame
## lasts exactly as long as its work (gdUnit's TIME_PROCESS includes the test
## runner's own work, so it is not used). Prints PERF lines; run under the
## throttled profile and leave the PC alone (docs/performance.md).
## Budget: one 60 fps frame on the reference PC.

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


func test_galaxy_tab_frame_time_within_budget() -> void:
	var runner: GdUnitSceneRunner = scene_runner(MAIN_SCENE)
	runner.simulate_action_pressed("dev_views_toggle")
	var bridge: SimBridge = runner.find_child("SimBridge") as SimBridge
	await runner.await_func_on(bridge, "has_snapshot").wait_until(3000).is_true()
	var map: GalaxyMap = runner.find_child("GalaxyMap") as GalaxyMap
	map.show_lane_hours = true
	map.show_world_types = true
	map.select(0)
	runner.simulate_action_pressed("sim_speed_3")
	for i: int in WARMUP_FRAMES:
		await get_tree().process_frame
	var frames_ms: Array[float] = await _measure_frames(FRAMES, map)
	frames_ms.sort()
	var mean_ms: float = _sum(frames_ms) / frames_ms.size()
	var p95_ms: float = frames_ms[int(frames_ms.size() * 0.95)]
	print(
		(
			"PERF galaxy_tab.frame mean_ms=%.3f p95_ms=%.3f worst_ms=%.3f budget_ms=%.1f"
			% [mean_ms, p95_ms, frames_ms[-1], BUDGET_MS]
		)
	)
	assert_float(p95_ms).is_less(BUDGET_MS)


## Wall-clock duration of each of the next `count` frames, in ms, zooming
## the map in and out each frame so it redraws.
func _measure_frames(count: int, map: GalaxyMap) -> Array[float]:
	var out: Array[float] = []
	var last: int = Time.get_ticks_usec()
	for i: int in count:
		map.zoom_at(map.size / 2.0, 1.01 if i % 40 < 20 else 1.0 / 1.01)
		await get_tree().process_frame
		var now: int = Time.get_ticks_usec()
		out.append((now - last) / 1000.0)
		last = now
	return out


func _sum(values: Array[float]) -> float:
	var total: float = 0.0
	for v: float in values:
		total += v
	return total
