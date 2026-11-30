class_name TradeAudio
extends Node
## Maps the player's trade events to sound cues (CLAUDE.md audio pass).
## Sounds are placeholders from tools/gen_sounds.ps1; docs/audio-bible.md
## briefs the real ones. Only events for the player's own trader play.

const CUE_DIR: String = "res://assets/audio/placeholder/"

@export var voices: int = 4
@export var volume_db: float = -8.0

## Cues played, newest last (kept short; tests read it).
var played: Array[String] = []
var _players: Array[AudioStreamPlayer] = []
var _streams: Dictionary = { }
var _next: int = 0


func _ready() -> void:
	for i: int in voices:
		var p: AudioStreamPlayer = AudioStreamPlayer.new()
		p.volume_db = volume_db
		add_child(p)
		_players.append(p)


## The cue for a sim event, or "" if it has none or is another trader's.
static func cue_for(event: Dictionary, player_trader: int) -> String:
	if event.get("trader", -1) != player_trader:
		return ""
	match event.get("kind", ""):
		"traded":
			return "trade_sell" if event.get("sold", false) else "trade_buy"
		"departed":
			return "depart"
		"arrived":
			return "arrive"
		"raided":
			return "raided"
		"toll_demanded":
			return "toll_demand"
		"toll_paid":
			return "toll_paid"
		"toll_refused":
			return "toll_refused"
	return ""


func play_events(events: Array, player_trader: int) -> void:
	for event: Dictionary in events:
		var cue: String = cue_for(event, player_trader)
		if not cue.is_empty():
			play(cue)


func play(cue: String) -> void:
	played.append(cue)
	if played.size() > 32:
		played.pop_front()
	var stream: AudioStream = _stream(cue)
	if stream == null or _players.is_empty():
		return
	var player: AudioStreamPlayer = _players[_next]
	_next = (_next + 1) % _players.size()
	player.stream = stream
	player.play()


func _stream(cue: String) -> AudioStream:
	if not _streams.has(cue):
		var path: String = CUE_DIR + cue + ".wav"
		_streams[cue] = load(path) if ResourceLoader.exists(path) else null
	return _streams[cue]
