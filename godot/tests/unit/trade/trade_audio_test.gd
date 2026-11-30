extends GdUnitTestSuite
## Audio pass tests for scripts/trade/trade_audio.gd: the player's trade
## events map to cues that exist; other traders' events are silent.

const ME: int = 7
const CUES: Array[String] = [
	"trade_buy",
	"trade_sell",
	"depart",
	"arrive",
	"trade_refused",
	"raided",
	"toll_demand",
	"toll_paid",
	"toll_refused",
]


func _make_audio() -> TradeAudio:
	var audio: TradeAudio = auto_free(TradeAudio.new()) as TradeAudio
	add_child(audio)
	return audio


func test_buy_and_sell_sound_different() -> void:
	assert_str(TradeAudio.cue_for({ "kind": "traded", "trader": ME, "sold": false }, ME)).is_equal(
		"trade_buy"
	)
	assert_str(TradeAudio.cue_for({ "kind": "traded", "trader": ME, "sold": true }, ME)).is_equal(
		"trade_sell"
	)


func test_departure_and_arrival_have_cues() -> void:
	assert_str(TradeAudio.cue_for({ "kind": "departed", "trader": ME }, ME)).is_equal("depart")
	assert_str(TradeAudio.cue_for({ "kind": "arrived", "trader": ME }, ME)).is_equal("arrive")


func test_a_raid_on_the_player_has_a_cue_and_others_do_not() -> void:
	assert_str(TradeAudio.cue_for({ "kind": "raided", "trader": ME, "system": 1 }, ME)).is_equal(
		"raided"
	)
	assert_str(TradeAudio.cue_for({ "kind": "raided", "trader": 3, "system": 1 }, ME)).is_empty()


func test_tolls_have_cues_for_the_player_only() -> void:
	for kind: String in ["toll_demanded", "toll_paid", "toll_refused"]:
		assert_str(TradeAudio.cue_for({ "kind": kind, "trader": ME }, ME)).is_not_empty()
		assert_str(TradeAudio.cue_for({ "kind": kind, "trader": 3 }, ME)).is_empty()


func test_other_traders_and_other_events_are_silent() -> void:
	assert_str(TradeAudio.cue_for({ "kind": "arrived", "trader": 3 }, ME)).is_empty()
	assert_str(TradeAudio.cue_for({ "kind": "fire_started", "ship": 0 }, ME)).is_empty()


func test_every_cue_has_a_sound_file() -> void:
	for cue: String in CUES:
		assert_bool(ResourceLoader.exists(TradeAudio.CUE_DIR + cue + ".wav")) \
				.override_failure_message("missing " + cue) \
				.is_true()


func test_play_events_fires_the_player_cues_in_order() -> void:
	var audio: TradeAudio = _make_audio()
	audio.play_events(
		[
			{ "kind": "departed", "trader": ME },
			{ "kind": "traded", "trader": 2, "sold": true },
			{ "kind": "arrived", "trader": ME },
		],
		ME,
	)
	assert_array(audio.played).is_equal(["depart", "arrive"])


func test_played_list_stays_short() -> void:
	var audio: TradeAudio = _make_audio()
	for i: int in 40:
		audio.play("depart")
	assert_int(audio.played.size()).is_equal(32)
