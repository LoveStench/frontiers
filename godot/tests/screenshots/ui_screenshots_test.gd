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
	_runner.simulate_mouse_move(Vector2(1919, 1079))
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
	await _show_market()
	var market: MarketView = _runner.find_child("MarketView") as MarketView
	market.select_good(0)
	await _shoot(prefix + "_market")
	for w: int in MarketRows.worlds_in(
		_bridge().player_state().get("docked", -1),
		_bridge().galaxy_state(),
	):
		if not w == _bridge().player_state().get("docked_world", -1):
			market.select_world(w)
			await _shoot(prefix + "_market_other_planet")
			break


## Opens the market and waits until it shows (an action sent in the frame
## the window opens could be lost, and the shot was then of the map).
func _show_market() -> void:
	var market: MarketView = _runner.find_child("MarketView") as MarketView
	_runner.simulate_action_pressed("trade_show_market")
	await _runner.simulate_frames(2)
	if not market.is_visible_in_tree():
		_runner.simulate_action_pressed("trade_show_market")
	await _runner.await_func_on(market, "is_visible_in_tree").wait_until(2000).is_true()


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


## The player as just raided leaving a charted system next to where it is
## docked (the sim rarely raids the player in a short run, so the shot
## feeds the screens the same data a raid would).
func _raided_player() -> Dictionary:
	var p: Dictionary = _bridge().player_state()
	var hours: PackedInt64Array = p.get("hours_to", PackedInt64Array())
	var charted: PackedInt64Array = p.get("charted", PackedInt64Array())
	var system: int = 0
	for s: int in hours.size():
		if s != p.get("docked", -1) and hours[s] > 0 and charted[s] == 1:
			system = s
			break
	var day: int = _bridge().day()
	p["last_raid"] = {
		"hour": day * 24,
		"system": system,
		"taken": [{ "good": 0, "qty": 120 }, { "good": 4, "qty": 8 }],
		"paid": 19840,
	}
	p["pirates_seen"] = [{ "system": system, "raided_day": day, "until_day": day + 90 }]
	return p


func test_screenshots_of_the_raid_notice() -> void:
	var screen: TradeScreen = _runner.find_child("TradeScreen") as TradeScreen
	var p: Dictionary = _raided_player()
	var galaxy: Dictionary = _bridge().galaxy_state()
	var goods: Array = _bridge().goods()
	screen.raid_banner.show_state(p, galaxy, goods)
	_runner.simulate_action_pressed("trade_show_map")
	screen.trade_map.set_state(galaxy, p, _bridge().economy_state(), goods, _bridge().day() * 24)
	screen.trade_map.canvas.select(p["last_raid"]["system"])
	await _shoot("raid_trade_map")
	await _show_market()
	screen.market.set_state(galaxy, _bridge().economy_state(), p, goods)
	await _shoot("raid_market")


## The toll card over the map and the market, with made-up terms (the sim
## rarely stops the player in a short run).
func test_screenshots_of_the_toll_demand() -> void:
	var screen: TradeScreen = _runner.find_child("TradeScreen") as TradeScreen
	var toll: Dictionary = {
		"clan": "Red Talon",
		"temper": "privateers",
		"system": _bridge().player_state().get("docked", 0),
		"toll": 480,
		"value": 4800,
		"refusals": 1,
		"refusals_max": 3,
		"raid_pct": 60,
		"take_pct": 50,
		"in_cargo": false,
	}
	_runner.simulate_action_pressed("trade_show_map")
	screen.toll_card.show_state(toll, _bridge().galaxy_state())
	await _shoot("toll_trade_map")
	toll["in_cargo"] = true
	await _show_market()
	screen.toll_card.show_state(toll, _bridge().galaxy_state())
	await _shoot("toll_market")
