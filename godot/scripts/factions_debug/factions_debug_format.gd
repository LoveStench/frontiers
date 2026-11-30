class_name FactionsDebugFormat
extends RefCounted
## Text and colours for the dev-only Factions tab, from SimBridge's
## factions_state, galaxy_state and market_state. Wording only. Factions
## are referred to by index; `names` lists their names in that order.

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


## Faction names in index order, from factions_state.
static func names(state: Dictionary) -> Array[String]:
	var out: Array[String] = []
	for f: Dictionary in state.get("factions", []):
		out.append(f.get("name", "?"))
	return out


## A faction by index, or "independence" for -1.
static func side_name(index: int, names: Array[String]) -> String:
	if index < 0 or index >= names.size():
		return "independence"
	return names[index]


## Three lines: holdings, treasury and leader; pacts; what it knows.
static func summary(faction: Dictionary, names: Array[String]) -> String:
	var seen: PackedInt64Array = faction.get("seen_day", PackedInt64Array())
	var known: int = 0
	for d: int in seen:
		if d >= 0:
			known += 1
	var pacts: Array[String] = []
	for p: Dictionary in faction.get("pacts", []):
		pacts.append("%s (to year %d)" % [side_name(p["with"], names), p["until_day"] / 365])
	return "\n".join(
		[
			(
				"%s: holds %d worlds (peak %d); hegemony %d%%%s; %s; led by %s"
				% [
					faction.get("name", "?"),
					faction.get("held", 0),
					faction.get("peak", 0),
					faction.get("hegemony", 0),
					" (the hegemon)" if faction.get("hegemon", false) else "",
					TradeFormat.credits(faction.get("treasury", 0)),
					faction.get("leader", "?"),
				]
			),
			"Pacts: " + ("none" if pacts.is_empty() else ", ".join(pacts)),
			"Coalition: " + coalition_text(faction.get("coalition_against", -1), names),
			(
				"Knows %d of %d worlds; %d news items heard"
				% [known, seen.size(), faction.get("heard", []).size()]
			),
		]
	)


## "against Cromdar", or "none" (-1).
static func coalition_text(against: int, names: Array[String]) -> String:
	if against < 0:
		return "none"
	return "against " + side_name(against, names)


## A system's name, or "?".
static func system_name(system: int, galaxy: Dictionary) -> String:
	var systems: Array = galaxy.get("systems", [])
	if system < 0 or system >= systems.size():
		return "?"
	return systems[system].get("name", "?")


## Two lines: its wars, then its fleets and ships building.
static func military(faction: Dictionary, galaxy: Dictionary, names: Array[String]) -> String:
	var wars: Array[String] = []
	for w: Dictionary in faction.get("wars", []):
		wars.append("%s (%d days)" % [side_name(w["with"], names), w["days"]])
	var fleets: Array[String] = []
	for f: Dictionary in faction.get("fleets", []):
		fleets.append(fleet_text(f, galaxy))
	var building: int = faction.get("building", 0)
	if building > 0:
		fleets.append("%d building" % building)
	return "\n".join(
		[
			"Wars: " + ("none" if wars.is_empty() else ", ".join(wars)),
			"Fleets: " + ("none" if fleets.is_empty() else "; ".join(fleets)),
		]
	)


## "#3 5 ships, strength 14, at Elsk" (", hungry 3 d" when out of supply).
static func fleet_text(fleet: Dictionary, galaxy: Dictionary) -> String:
	var system: int = fleet.get("system", -1)
	var at: String = "under way" if system < 0 else "at " + system_name(system, galaxy)
	var text: String = (
		"#%d %d ships, strength %d, %s"
		% [fleet.get("id", 0), fleet.get("ships", 0), fleet.get("strength", 0), at]
	)
	var hungry: int = fleet.get("hungry_days", 0)
	return text + (", hungry %d d" % hungry if hungry > 0 else "")


## "Pirates: Red Talon at Marmund (haven Elsk Prime), 4 ships; ..." or none.
static func pirates_line(cells: Array, galaxy: Dictionary) -> String:
	var parts: Array[String] = []
	var worlds: Array = galaxy.get("worlds", [])
	for c: Dictionary in cells:
		var haven: int = c.get("haven", -1)
		var haven_name: String = "?"
		if haven >= 0 and haven < worlds.size():
			haven_name = worlds[haven].get("name", "?")
		parts.append(
			"%s at %s (haven %s), %d ships"
			% [
				c.get("clan", "?"),
				system_name(c.get("system", -1), galaxy),
				haven_name,
				c.get("ships", 0),
			]
		)
	return "Pirates: " + ("none" if parts.is_empty() else "; ".join(parts))


## Names of the goods in bitset `bits`, or "none".
static func goods_in(bits: int, goods: Array) -> String:
	var names: Array[String] = []
	for g: int in goods.size():
		if (bits >> g) & 1 == 1:
			names.append(goods[g].get("name", "?"))
	return "none" if names.is_empty() else ", ".join(names)


## Belief next to truth for world `w` (`market`: its live market from
## SimBridge.market_state; `state`: factions_state, for who truly holds it
## and everyone's influence there): two lines.
static func world_lines(
	w: int,
	faction: Dictionary,
	market: Dictionary,
	galaxy: Dictionary,
	goods: Array,
	today: int,
	state: Dictionary,
) -> Array[String]:
	var all: Array[String] = names(state)
	var name: String = galaxy["worlds"][w].get("name", "?")
	var truth: String = (
		"  truth: %d k people; short of %s; held by %s; %s"
		% [
			int(market.get("people", 0)) / 1000,
			goods_in(market.get("short", 0), goods),
			side_name(state.get("control", PackedInt64Array())[w], all),
			influence_line(w, state),
		]
	)
	var seen: int = faction["seen_day"][w]
	if seen < 0:
		return [name + ": nothing known", truth]
	return [
		(
			"%s: seen %d d ago; %d k people; short of %s; held by %s"
			% [
				name,
				today - seen,
				int(faction["people"][w]) / 1000,
				goods_in(faction["short"][w], goods),
				side_name(faction["ruler"][w], all),
			]
		),
		truth,
	]


## "influence 700 / 120 / 0" (each faction's, in index order).
static func influence_line(w: int, state: Dictionary) -> String:
	var parts: Array[String] = []
	for f: Dictionary in state.get("factions", []):
		parts.append(str(f.get("influence", PackedInt64Array())[w]))
	return "influence " + " / ".join(parts)


## "Year 1, day 5: Famine on Marmund II: people are dying of hunger and thirst."
static func chronicle_line(entry: Dictionary, galaxy: Dictionary, names: Array[String]) -> String:
	var day: String = "Year %d, day %d: " % [entry["day"] / 365, entry["day"] % 365]
	var world: String = ""
	if entry["world"] >= 0:
		world = galaxy["worlds"][entry["world"]].get("name", "?")
	var a: String = side_name(entry.get("a", -1), names)
	var b: String = side_name(entry.get("b", -1), names)
	match entry["kind"]:
		"galaxy_generated":
			return day + "The galaxy takes shape."
		"famine_began":
			return day + "Famine on %s: people are dying of hunger and thirst." % world
		"famine_ended":
			return day + "The famine on %s is over after %d days." % [world, entry["days"]]
		"world_changed_hands":
			return day + "%s passes from %s to %s." % [world, a, b]
		"pact_signed":
			return day + "%s and %s sign a pact." % [a, b]
		"pact_lapsed":
			return day + "The pact between %s and %s lapses." % [a, b]
		"pact_broken":
			return day + "%s breaks its pact with %s." % [a, b]
		"leader_succeeded":
			if entry.get("b", 0) == 2:
				return day + "%s's leader is overthrown by %s." % [a, entry.get("note", "?")]
			var how: String = " in desperate times" if entry.get("b", 0) == 1 else ""
			return day + "%s has a new leader%s: %s." % [a, how, entry.get("note", "?")]
	return day + military_line(entry, galaxy, a, b)


## War, pirate and hegemony headlines (no day), else the kind itself.
static func military_line(entry: Dictionary, galaxy: Dictionary, a: String, b: String) -> String:
	match entry["kind"]:
		"war_declared":
			return "%s declares war on %s." % [a, b]
		"peace_made":
			return "%s and %s make peace after %d days of war." % [a, b, entry["days"]]
		"battle_fought":
			return (
				"Battle at %s: %s loses %s, %s loses %d."
				% [
					system_name(entry.get("system", -1), galaxy),
					a,
					_ships(entry.get("lost_a", 0)),
					b,
					entry.get("lost_b", 0),
				]
			)
		"pirate_cell_formed":
			var haven: String = galaxy["worlds"][entry["world"]].get("name", "?")
			return "The %s clan makes its haven at %s." % [entry.get("note", "?"), haven]
		"pirate_cell_gone":
			return "The %s clan loses its last ship." % entry.get("note", "?")
		"clan_absorbed":
			return ("%s, taking in its ships." % entry.get("note", "?"))
		"clan_scattered":
			var refuge: String = galaxy["worlds"][entry["world"]].get("name", "?")
			return "%s sacks the %s clan's haven; the survivors settle at %s." % [
				a,
				entry.get("note", "?"),
				refuge,
			]
		"hegemony_began":
			return "%s becomes the galaxy's hegemon, with %d%% of its power." % [
				a,
				entry.get("b", 0),
			]
		"hegemony_ended":
			return "%s's hegemony ends after %d days." % [a, entry.get("days", 0)]
		"faction_absorbed":
			return "%s is beaten; its survivors join %s." % [a, b]
		"faction_collapsed":
			return "%s is beaten; its survivors turn pirate." % a
		"faction_returned":
			var home: String = galaxy["worlds"][entry["world"]].get("name", "?")
			return "%s is back, holding %s." % [a, home]
		"favours_began":
			return "%s pays to hold the loyalty of its far worlds." % a
		"favours_failed":
			return (
				"%s can no longer buy its far worlds' loyalty (%d credits spent)."
				% [a, entry.get("b", 0)]
			)
		"coalition_joined":
			return "%s joins the coalition against %s." % [a, b]
		"coalition_left":
			return (
				"%s leaves the coalition against %s after %d days." % [a, b, entry.get("days", 0)]
			)
	return str(entry["kind"])


## "1 ship" or "3 ships".
static func _ships(n: int) -> String:
	return "%d ship%s" % [n, "" if n == 1 else "s"]
