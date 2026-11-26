extends GdUnitTestSuite
## Audio pass tests for scripts/boarding_debug/boarding_audio.gd: every
## boarding event that should make a sound maps to a cue that exists.


func _make_audio() -> BoardingAudio:
	var audio: BoardingAudio = auto_free(BoardingAudio.new()) as BoardingAudio
	add_child(audio)
	return audio


func test_officer_and_enemy_shots_sound_different() -> void:
	assert_str(BoardingAudio.cue_for({ "kind": "shot", "unit": 0 })).is_equal("shot_officer")
	assert_str(BoardingAudio.cue_for({ "kind": "shot", "unit": 3 })).is_equal("shot_enemy")


func test_events_without_a_cue_are_silent() -> void:
	assert_str(BoardingAudio.cue_for({ "kind": "door" })).is_empty()


func test_every_cue_has_a_sound_file() -> void:
	var cues: Array = BoardingAudio.EVENT_CUES.values() + ["shot_officer", "shot_enemy"]
	for cue: String in cues:
		assert_bool(ResourceLoader.exists(BoardingAudio.CUE_DIR + cue + ".wav")) \
				.override_failure_message("missing " + cue) \
				.is_true()


func test_play_events_fires_the_cues() -> void:
	var audio: BoardingAudio = _make_audio()
	audio.play_events(
		[{ "kind": "unit_killed", "unit": 1 }, { "kind": "shield_broken" }, { "kind": "door" }]
	)
	assert_array(audio.played).is_equal(["kill", "shield_break"])


func test_played_list_stays_short() -> void:
	var audio: BoardingAudio = _make_audio()
	for i: int in 40:
		audio.play("hit")
	assert_int(audio.played.size()).is_equal(32)
