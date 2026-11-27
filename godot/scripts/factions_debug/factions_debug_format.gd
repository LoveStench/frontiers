class_name FactionsDebugFormat
extends RefCounted
## Text and colours for the dev-only Factions tab, from SimBridge's
## factions_state, galaxy_state and economy_state. Wording only.

## News this old or older shows fully stale.
const STALE_DAYS: int = 60
const FRESH: Color = Color("#7fd08a")
const STALE: Color = Color("#ff6b5a")


## Ring colour for news `age` days old: green when fresh, red when stale.
static func age_colour(age: int) -> Color:
	return FRESH.lerp(STALE, clampf(float(age) / STALE_DAYS, 0.0, 1.0))


## The freshest news a faction has of any world in `system`, in days, or
## -1 if it knows none of them.
static func system_age(system: int, faction: Dictionary, galaxy: Dictionary, today: int) -> int:
	var seen: PackedInt64Array = faction.get("seen_day", PackedInt64Array())
	var worlds: Array = galaxy.get("worlds", [])
	var best: int = -1
	for w: int in mini(seen.size(), worlds.size()):
		if worlds[w].get("system", -1) != system or seen[w] < 0:
			continue
		var age: int = today - seen[w]
		if best < 0 or age < best:
			best = age
	return best


## Ring colours for every system the faction knows something about (the
## freshest news of any of its worlds). One pass over the worlds.
static func tints(faction: Dictionary, galaxy: Dictionary, today: int) -> Dictionary:
	var seen: PackedInt64Array = faction.get("seen_day", PackedInt64Array())
	var worlds: Array = galaxy.get("worlds", [])
	var freshest: Dictionary = { }
	for w: int in mini(seen.size(), worlds.size()):
		if seen[w] < 0:
			continue
		var s: int = worlds[w].get("system", -1)
		var age: int = today - seen[w]
		if not freshest.has(s) or age < freshest[s]:
			freshest[s] = age
	var out: Dictionary = { }
	for s: int in freshest:
		out[s] = age_colour(freshest[s])
	return out


## "Federation of Sol: knows 120 of 209 worlds; 14 news items heard".
static func summary(faction: Dictionary) -> String:
	var seen: PackedInt64Array = faction.get("seen_day", PackedInt64Array())
	var known: int = 0
	for d: int in seen:
		if d >= 0:
			known += 1
	return (
		"%s: knows %d of %d worlds; %d news items heard"
		% [faction.get("name", "?"), known, seen.size(), faction.get("heard", []).size()]
	)


## Names of the goods in bitset `bits`, or "none".
static func goods_in(bits: int, goods: Array) -> String:
	var names: Array[String] = []
	for g: int in goods.size():
		if (bits >> g) & 1 == 1:
			names.append(goods[g].get("name", "?"))
	return "none" if names.is_empty() else ", ".join(names)


## Belief next to truth for world `w` (`market`: its live market from
## SimBridge.market_state): two lines.
static func world_lines(
	w: int,
	faction: Dictionary,
	market: Dictionary,
	galaxy: Dictionary,
	goods: Array,
	today: int,
) -> Array[String]:
	var name: String = galaxy["worlds"][w].get("name", "?")
	var truth: String = (
		"  truth: %d k people; short of %s"
		% [int(market.get("people", 0)) / 1000, goods_in(market.get("short", 0), goods)]
	)
	var seen: int = faction["seen_day"][w]
	if seen < 0:
		return [name + ": nothing known", truth]
	return [
		(
			"%s: seen %d d ago; %d k people; short of %s"
			% [
				name,
				today - seen,
				int(faction["people"][w]) / 1000,
				goods_in(faction["short"][w], goods),
			]
		),
		truth,
	]


## "Day 340: Elsk Prime runs short of Food."
static func chronicle_line(entry: Dictionary, galaxy: Dictionary, goods: Array) -> String:
	var day: String = "Year %d, day %d: " % [entry["day"] / 365, entry["day"] % 365]
	var world: String = ""
	if entry["world"] >= 0:
		world = galaxy["worlds"][entry["world"]].get("name", "?")
	match entry["kind"]:
		"galaxy_generated":
			return day + "The galaxy takes shape."
		"famine_began":
			return day + "Famine on %s: people are dying of hunger and thirst." % world
		"famine_ended":
			return day + "The famine on %s is over after %d days." % [world, entry["days"]]
	return day + str(entry["kind"])
