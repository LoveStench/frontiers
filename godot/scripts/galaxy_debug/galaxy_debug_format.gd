class_name GalaxyDebugFormat
extends RefCounted
## Text for the galaxy god view, from the dictionaries SimBridge returns
## (galaxy_state, galaxy_rules). Formatting only; no game rules.

const ROLE_TEXT: Dictionary = {
	"home_central": "home, central",
	"home_edge": "home, edge",
	"starter": "starter",
	"independent": "independent",
}


## "Day 12, 07:00"
static func format_clock(day: int, hour: int) -> String:
	return "Day %d, %02d:00" % [day, hour]


static func role_text(role: String) -> String:
	return ROLE_TEXT.get(role, role)


## "Allon Wilds · home, central", or "Unclaimed" for region -1.
static func region_text(region: int, galaxy: Dictionary) -> String:
	var regions: Array = galaxy.get("regions", [])
	if region < 0 or region >= regions.size():
		return "Unclaimed"
	var r: Dictionary = regions[region]
	return "%s · %s" % [r.get("name", ""), role_text(r.get("role", ""))]


## The inspector's line under the system name.
static func system_subtitle(system: int, galaxy: Dictionary) -> String:
	var s: Dictionary = galaxy.get("systems", [])[system]
	var region: int = s.get("region", -1)
	if region < 0:
		return "Unclaimed (no-man's-land)"
	return region_text(region, galaxy)


## "World name — type" lines for one system, in world order.
static func world_lines(system: int, galaxy: Dictionary) -> Array[String]:
	var lines: Array[String] = []
	for w: Dictionary in galaxy.get("worlds", []):
		if w.get("system", -1) == system:
			lines.append("%s — %s" % [w.get("name", ""), w.get("kind", "")])
	return lines


## "Neighbour (region) — 14 h" lines for every lane from one system.
static func lane_lines(system: int, galaxy: Dictionary) -> Array[String]:
	var systems: Array = galaxy.get("systems", [])
	var lines: Array[String] = []
	for lane: Dictionary in galaxy.get("lanes", []):
		var other: int = -1
		if lane.get("a", -1) == system:
			other = lane.get("b", -1)
		elif lane.get("b", -1) == system:
			other = lane.get("a", -1)
		if other < 0:
			continue
		var o: Dictionary = systems[other]
		var where: String = region_name(o.get("region", -1), galaxy)
		lines.append("%s (%s) — %d h" % [o.get("name", ""), where, lane.get("hours", 0)])
	return lines


static func region_name(region: int, galaxy: Dictionary) -> String:
	var regions: Array = galaxy.get("regions", [])
	if region < 0 or region >= regions.size():
		return "unclaimed"
	return regions[region].get("name", "")


## "8 / 8 pass"
static func rules_summary(rules: Array) -> String:
	var passed: int = 0
	for r: Dictionary in rules:
		if r.get("pass", false):
			passed += 1
	return "%d / %d pass" % [passed, rules.size()]


## "PASS  Every system reachable"
static func rule_line(rule: Dictionary) -> String:
	return "%s  %s" % ["PASS" if rule.get("pass", false) else "FAIL", rule.get("detail", "")]


## "Name · role  (count)" per region, then the unclaimed count.
static func region_lines(galaxy: Dictionary) -> Array[String]:
	var regions: Array = galaxy.get("regions", [])
	var counts: Array[int] = []
	counts.resize(regions.size() + 1)
	counts.fill(0)
	for s: Dictionary in galaxy.get("systems", []):
		var r: int = s.get("region", -1)
		counts[r if r >= 0 else regions.size()] += 1
	var lines: Array[String] = []
	for i: int in regions.size():
		lines.append("%s  (%d)" % [region_text(i, galaxy), counts[i]])
	lines.append("Unclaimed  (%d)" % counts[regions.size()])
	return lines


## "60 systems · 217 worlds · 81 lanes · 7 tries"
static func galaxy_stats(galaxy: Dictionary) -> String:
	return "%d systems · %d worlds · %d lanes · %d tries" % [
		galaxy.get("systems", []).size(),
		galaxy.get("worlds", []).size(),
		galaxy.get("lanes", []).size(),
		galaxy.get("attempts", 0),
	]
