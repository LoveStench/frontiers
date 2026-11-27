extends GdUnitTestSuite
## End-to-end: open the Ship tab, start a fire by clicking the deck plan, and
## send a crew member to put it out, all through the real Rust ship sim.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"

var _runner: GdUnitSceneRunner


func before_test() -> void:
	_runner = scene_runner(MAIN_SCENE)
	# The dev views sit behind F12 from Stage 7; the game opens on the trade screen.
	_runner.simulate_action_pressed("dev_views_toggle")
	(_runner.find_child("Tabs") as TabContainer).current_tab = 1
	await _runner.await_func_on(_bridge(), "has_ship").wait_until(3000).is_true()
	await _runner.simulate_frames(2)


func _bridge() -> SimBridge:
	return _runner.find_child("SimBridge") as SimBridge


func _view() -> ShipDebug:
	return _runner.find_child("ShipDebug") as ShipDebug


func _deck() -> DeckPlan:
	return _runner.find_child("DeckPlan") as DeckPlan


func _cargo() -> int:
	var layout: Dictionary = _bridge().ship_layout()
	for z: int in (layout["zones"] as Array).size():
		if ShipDebugFormat.zone_name(layout, z) == "Cargo":
			return z
	return -1


## Clicks the deck plan at the centre of a zone.
func _click_zone(zone: int) -> void:
	var rect: Rect2 = _bridge().ship_layout()["zones"][zone]["rect"]
	var deck: DeckPlan = _deck()
	_runner.set_mouse_position(
		deck.get_global_transform() * deck.to_px(rect.get_center() + Vector2(1.5, 0))
	)
	await _runner.simulate_mouse_button_pressed(MOUSE_BUTTON_LEFT)


func _fire(zone: int) -> float:
	return _bridge().ship_state()["zones"][zone]["fire"]


func test_clicking_with_fire_tool_starts_fire() -> void:
	(_runner.find_child("Tool2Button") as Button).pressed.emit()

	await _click_zone(_cargo())
	await _runner.await_func_on(self, "_fire", _cargo()).wait_until(3000).is_not_equal(0.0)


func test_crew_ordered_to_fight_fire_puts_it_out() -> void:
	var bridge: SimBridge = _bridge()
	bridge.start_fire(_cargo())
	_runner.simulate_action_pressed("sim_speed_3")
	_view().select_crew(1)
	(_runner.find_child("FightFireButton") as Button).pressed.emit()
	await _click_zone(_cargo())
	await _runner.await_func_on(self, "_fire", _cargo()).wait_until(30000).is_equal(0.0)


func test_pause_action_pauses_ship_tab() -> void:
	_runner.simulate_action_pressed("sim_speed_1")
	await _runner.await_func_on(_bridge(), "is_paused").wait_until(3000).is_false()
	_runner.simulate_action_pressed("sim_pause_toggle")
	await _runner.await_func_on(_bridge(), "is_paused").wait_until(3000).is_true()
