class_name BoardingDebugFormat
extends RefCounted
## Text helpers for the boarding view. Presentation only.

const WEAPON_NAMES: Array[String] = ["Rifle", "Sidearm"]
const KIND_NAMES: Dictionary = {
	"captain": "Captain",
	"elite": "Elite",
	"engineer": "Engineer",
	"crew": "Crew",
}
const STATE_NAMES: Dictionary = {
	"guard": "on guard",
	"engage": "fighting",
	"repair": "repairing",
	"flee": "running",
	"surrendered": "surrendered",
	"dead": "down",
}


## "Rifle  18 · mags 2", "Sidearm  7 · mags ∞", with "· reloading" while reloading.
static func weapon_text(officer: Dictionary) -> String:
	var w: int = officer.get("weapon", 0)
	var spares: int = officer.get("spares", -1)
	var mags: String = "∞" if spares < 0 else str(spares)
	var reloading: String = " · reloading" if officer.get("reloading", false) else ""
	return "%s  %d · mags %s%s" % [
		WEAPON_NAMES[clampi(w, 0, 1)],
		officer.get("magazine", 0),
		mags,
		reloading,
	]


## The name a unit goes by: 0 is the officer, 1 + i is enemy i.
static func unit_name(unit: int, enemies: Array) -> String:
	if unit == 0:
		return "Officer"
	var i: int = unit - 1
	if i < 0 or i >= enemies.size():
		return "Enemy %d" % unit
	return KIND_NAMES.get(enemies[i].get("kind", ""), "Enemy")


## One line per enemy: "Captain · on guard".
static func roster_text(enemies: Array) -> String:
	var lines: Array[String] = []
	for e: Dictionary in enemies:
		var kind: String = KIND_NAMES.get(e.get("kind", ""), "Enemy")
		lines.append("%s · %s" % [kind, STATE_NAMES.get(e.get("state", ""), "?")])
	return "\n".join(lines)


static func outcome_text(outcome: String) -> String:
	match outcome:
		"surrendered":
			return "The captain is down: the crew surrenders."
		"cleared":
			return "Ship cleared."
		"officer_down":
			return "Officer down: the raid is lost."
	return "Objective: kill the captain to force surrender"


## What pressing use would do: "E  Vent airlock (opens to space)" and so on.
static func usable_text(usable: String, layout: Dictionary, doors: PackedInt64Array) -> String:
	var parts: PackedStringArray = usable.split(":")
	if parts.size() != 2:
		return ""
	var i: int = int(parts[1])
	if parts[0] == "breaker":
		return "E  Flip breaker"
	var all_doors: Array = layout.get("doors", [])
	var door: Dictionary = all_doors[i] if i < all_doors.size() else { }
	var state: int = doors[i] if i < doors.size() else 1
	if state == 2:
		return "Door sealed"
	if state == 0:
		return "E  Close door"
	if door.get("b", 0) == -1:
		return "E  Vent airlock (opens to space)"
	return "E  Open door"


## A feed line for an event, or "" for events the feed skips (shots, hits).
static func format_event(event: Dictionary, enemies: Array) -> String:
	match event.get("kind", ""):
		"unit_killed":
			return "%s down" % unit_name(event.get("unit", 0), enemies)
		"shield_broken":
			return "Shield broken, recharging"
		"grenade_exploded":
			return "Incendiary: fire started"
		"conduit":
			return "Conduit %s" % ("repaired" if event.get("value", 0) == 1 else "cut")
		"door":
			return "Door %s" % ["opened", "closed", "sealed"][clampi(event.get("value", 0), 0, 2)]
		"medkit":
			return "Medkit used"
		"surrendered":
			return "The crew surrenders"
		"boarding_cleared":
			return "Ship cleared"
		"officer_down":
			return "Officer down"
	return ""
