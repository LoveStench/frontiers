extends GdUnitTestSuite
## Perf probes for the player's trade screen (Stage 7):
## - the trade map at x10 under way, zooming every frame so it redraws;
## - the market screen docked at fast-forward, so prices, rows and traffic
##   change every frame.
## Wall-clock frame time with vsync and the FPS cap off (see
## galaxy_debug_perf_test.gd). Prints PERF lines; run under the throttled
## profile and leave the PC alone (docs/performance.md).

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


func _start() -> GdUnitSceneRunner:
	var runner: GdUnitSceneRunner = scene_runner(MAIN_SCENE)
	var bridge: SimBridge = runner.find_child("SimBridge") as SimBridge
	await runner.await_func_on(bridge, "has_snapshot").wait_until(3000).is_true()
	await runner.simulate_frames(5)
	return runner


func test_trade_map_frame_time_within_budget() -> void:
	var runner: GdUnitSceneRunner = await _start()
	var screen: TradeScreen = runner.find_child("TradeScreen") as TradeScreen
	var bridge: SimBridge = runner.find_child("SimBridge") as SimBridge
	var far: int = _far_charted(bridge)
	screen.travel_to(far)
	runner.simulate_action_pressed("sim_speed_3")
	for i: int in WARMUP_FRAMES:
		await get_tree().process_frame
	var canvas: TradeMapCanvas = screen.trade_map.canvas
	var frames_ms: Array[float] = await _measure(
		func(i: int) -> void:
			canvas.zoom_at(canvas.size / 2.0, 1.01 if i % 40 < 20 else 1.0 / 1.01),
	)
	_report("trade_map.frame", frames_ms)


func test_market_screen_frame_time_within_budget() -> void:
	var runner: GdUnitSceneRunner = await _start()
	var screen: TradeScreen = runner.find_child("TradeScreen") as TradeScreen
	runner.simulate_action_pressed("trade_show_market")
	screen.market.select_good(0)
	runner.simulate_action_pressed("sim_speed_4")
	for i: int in WARMUP_FRAMES:
		await get_tree().process_frame
	var frames_ms: Array[float] = await _measure(
		func(_i: int) -> void:
			pass,
	)
	_report("market.frame", frames_ms)


## The charted system with the longest route from the start, so the ship
## stays under way for the whole probe.
func _far_charted(bridge: SimBridge) -> int:
	var player: Dictionary = bridge.player_state()
	var hours: PackedInt64Array = player["hours_to"]
	var best: int = -1
	for s: int in hours.size():
		if player["charted"][s] == 1 and (best < 0 or hours[s] > hours[best]):
			best = s
	return best


func _measure(each_frame: Callable) -> Array[float]:
	var out: Array[float] = []
	var last: int = Time.get_ticks_usec()
	for i: int in FRAMES:
		each_frame.call(i)
		await get_tree().process_frame
		var now: int = Time.get_ticks_usec()
		out.append((now - last) / 1000.0)
		last = now
	return out


func _report(name: String, frames_ms: Array[float]) -> void:
	frames_ms.sort()
	var total: float = 0.0
	for v: float in frames_ms:
		total += v
	var p95_ms: float = frames_ms[int(frames_ms.size() * 0.95)]
	print(
		(
			"PERF %s mean_ms=%.3f p95_ms=%.3f worst_ms=%.3f budget_ms=%.1f"
			% [name, total / frames_ms.size(), p95_ms, frames_ms[-1], BUDGET_MS]
		)
	)
	assert_float(p95_ms).is_less(BUDGET_MS)
