extends GdUnitTestSuite
## UI screenshots: opens the game at the base window size and saves a PNG
## of every screen to `out/screenshots/` (outside the Godot project,
## gitignored) so a person or Claude can look at them after a change. Each
## shot also checks the screen still fits the window. Needs a window (not
## headless): `runtest.cmd -a res://tests/screenshots`.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"
const DEV_TABS: Array[String] = ["galaxy", "ship", "combat", "boarding", "factions"]
## Game days of fast-forward before the "later" shots.
const LATER_DAYS: int = 3 * 365

var _runner: GdUnitSceneRunner


func before_test() -> void:
	_runner = scene_runner(MAIN_SCENE)
	await _runner.await_func_on(_bridge(), "has_snapshot").wait_until(3000).is_true()
	await _runner.await_func_on(self, "_has_player").wait_until(3000).is_true()
	await _runner.simulate_frames(5)


func _has_player() -> bool:
	return not _bridge().player_state().is_empty()


func _years_on() -> bool:
	return _bridge().day() >= LATER_DAYS


func _bridge() -> SimBridge:
	return _runner.find_child("SimBridge") as SimBridge


## Where the shots go: `out/screenshots` at the repository root.
static func shots_dir() -> String:
	return ProjectSettings.globalize_path("res://").path_join("../out/screenshots").simplify_path()


## Saves the window as `name`.png after the screen has settled.
func _shoot(name: String) -> void:
	# Rest the mouse in an empty corner so no tooltip or hover shows.
	_runner.simulate_mouse_move(Vector2(1279, 719))
	await _runner.simulate_frames(6)
	await RenderingServer.frame_post_draw
	var image: Image = _runner.scene().get_viewport().get_texture().get_image()
	DirAccess.make_dir_recursive_absolute(shots_dir())
	var path: String = shots_dir().path_join(name + ".png")
	assert_int(image.save_png(path)).override_failure_message("could not save " + path).is_equal(OK)
	var screen: TradeScreen = _runner.find_child("TradeScreen") as TradeScreen
	if screen.visible:
		var needed: Vector2 = screen.get_combined_minimum_size()
		assert_bool(needed.x <= 1280.0 and needed.y <= 720.0) \
				.override_failure_message("%s needs %s, more than 1280x720" % [name, needed]) \
				.is_true()


## The trade map with the docked system selected, then the market with a
## good chosen.
func _shoot_trade(prefix: String) -> void:
	_runner.simulate_action_pressed("trade_show_map")
	var map: TradeMap = _runner.find_child("TradeMap") as TradeMap
	map.canvas.select(maxi(_bridge().player_state().get("docked", 0), 0))
	await _shoot(prefix + "_trade_map")
	_runner.simulate_action_pressed("trade_show_market")
	var market: MarketView = _runner.find_child("MarketView") as MarketView
	market.select_good(0)
	await _shoot(prefix + "_market")


func _shoot_dev_tabs(prefix: String) -> void:
	_runner.simulate_action_pressed("dev_views_toggle")
	var tabs: TabContainer = _runner.find_child("Tabs") as TabContainer
	for i: int in DEV_TABS.size():
		tabs.current_tab = i
		await _shoot("%s_dev_%d_%s" % [prefix, i, DEV_TABS[i]])
	_runner.simulate_action_pressed("dev_views_toggle")


func test_screenshots_at_the_start() -> void:
	await _shoot_trade("start")
	await _shoot_dev_tabs("start")


func test_screenshots_after_years_of_fast_forward() -> void:
	_runner.simulate_action_pressed("sim_speed_4")
	await _runner.await_func_on(self, "_years_on").wait_until(30000).is_true()
	_runner.simulate_action_pressed("sim_pause_toggle")
	await _runner.simulate_frames(5)
	await _shoot_trade("later")
	await _shoot_dev_tabs("later")
