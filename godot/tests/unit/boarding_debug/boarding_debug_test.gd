extends GdUnitTestSuite
## Unit tests for scripts/boarding_debug/boarding_debug.gd, against the real Rust sim.

const SCENE: String = "res://scenes/boarding_debug/boarding_debug.tscn"


func _make_view() -> BoardingDebug:
	var view: BoardingDebug = auto_free(load(SCENE).instantiate()) as BoardingDebug
	add_child(view)
	# These tests send input themselves; the view's own per-frame input
	# reading would overwrite it (the e2e tests cover that path).
	view.set_physics_process(false)
	await assert_func(_bridge(view), "has_boarding").wait_until(3000).is_true()
	await await_idle_frame()
	return view


func _bridge(view: BoardingDebug) -> SimBridge:
	return view.get_node("SimBridge") as SimBridge


func _officer_x(view: BoardingDebug) -> float:
	var o: Dictionary = _bridge(view).boarding_state().get("officer", { })
	return (o.get("pos", Vector2.ZERO) as Vector2).x


func _weapon(view: BoardingDebug) -> int:
	return (_bridge(view).boarding_state().get("officer", { }) as Dictionary).get("weapon", -1)


func test_opening_view_starts_the_boarding_running() -> void:
	var view: BoardingDebug = await _make_view()
	assert_bool(_bridge(view).is_paused()).is_false()
	assert_int((_bridge(view).boarding_state().get("enemies", []) as Array).size()).is_equal(6)


func test_move_input_moves_the_officer() -> void:
	var view: BoardingDebug = await _make_view()
	var start: float = _officer_x(view)
	for i: int in 30:
		view.send_input({ "move": Vector2.LEFT })
		await await_idle_frame()
	await assert_func(self, "_moved_left", [view, start]).wait_until(3000).is_true()


func _moved_left(view: BoardingDebug, start: float) -> bool:
	return _officer_x(view) < start - 0.3


func test_weapon_input_switches_gun() -> void:
	var view: BoardingDebug = await _make_view()
	view.send_input({ "weapon": 1 })
	await assert_func(self, "_weapon", [view]).wait_until(3000).is_equal(1)


func test_firing_plays_the_shot_cue() -> void:
	var view: BoardingDebug = await _make_view()
	var audio: BoardingAudio = view.get_node("%BoardingAudio") as BoardingAudio
	view.send_input({ "fire": true, "aim": PI })
	await assert_func(self, "_has_cue", [audio, "shot_officer"]).wait_until(3000).is_true()


func _has_cue(audio: BoardingAudio, cue: String) -> bool:
	return cue in audio.played


func test_hud_shows_full_health_and_weapon() -> void:
	var view: BoardingDebug = await _make_view()
	await await_millis(200)
	assert_float((view.get_node("%HealthBar") as ProgressBar).value).is_equal(100.0)
	assert_str((view.get_node("%WeaponLabel") as Label).text).starts_with("Rifle")
