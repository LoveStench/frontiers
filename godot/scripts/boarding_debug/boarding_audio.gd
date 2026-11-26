class_name BoardingAudio
extends Node
## Maps boarding sim events to sound cues (CLAUDE.md audio pass). Sounds
## are placeholders from tools/gen_sounds.ps1; docs/audio-bible.md briefs
## the real ones.

const CUE_DIR: String = "res://assets/audio/placeholder/"
const EVENT_CUES: Dictionary = {
	"unit_hit": "hit",
	"unit_killed": "kill",
	"shield_broken": "shield_break",
	"reload": "reload",
	"grenade_thrown": "throw",
	"grenade_exploded": "explosion",
	"used": "use",
	"medkit": "medkit",
	"surrendered": "surrender",
	"boarding_cleared": "surrender",
	"officer_down": "officer_down",
}

@export var voices: int = 8
@export var volume_db: float = -6.0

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


## The cue for a sim event, or "" if it has none.
static func cue_for(event: Dictionary) -> String:
	var kind: String = event.get("kind", "")
	if kind == "shot":
		return "shot_officer" if event.get("unit", 0) == 0 else "shot_enemy"
	return EVENT_CUES.get(kind, "")


func play_events(events: Array) -> void:
	for event: Dictionary in events:
		var cue: String = cue_for(event)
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
