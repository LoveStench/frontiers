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


## "1.8 M" or "350 k" people.
static func people_text(people: int) -> String:
	if people >= 1_000_000:
		return "%.1f M" % (people / 1_000_000.0)
	return "%d k" % (people / 1000)


## "Kessin I · mining"
static func world_label(world: int, galaxy: Dictionary) -> String:
	var w: Dictionary = galaxy.get("worlds", [])[world]
	return "%s · %s" % [w.get("name", ""), w.get("kind", "")]


## "rising", "falling" or "steady" from a trend of 1, -1 or 0.
static func trend_text(trend: int) -> String:
	if trend > 0:
		return "rising"
	if trend < 0:
		return "falling"
	return "steady"


## Rows for the goods a market makes or uses: {name, stock, price, trend, short}.
static func market_rows(market: Dictionary, goods: Array) -> Array[Dictionary]:
	var rows: Array[Dictionary] = []
	var shown: int = int(market.get("makes", 0)) | int(market.get("uses", 0))
	for g: int in goods.size():
		if shown & (1 << g) == 0:
			continue
		rows.append(
			{
				"name": goods[g].get("name", ""),
				"stock": market.get("stock", [])[g],
				"price": market.get("prices", [])[g],
				"trend": trend_text(market.get("trend", [])[g]),
				"short": int(market.get("short", 0)) & (1 << g) != 0,
			},
		)
	return rows


## "Population 1.8 M · makes ore, ice"
static func market_summary(market: Dictionary, goods: Array) -> String:
	var made: Array[String] = []
	for g: int in goods.size():
		if int(market.get("makes", 0)) & (1 << g) != 0:
			made.append(String(goods[g].get("name", "")).to_lower())
	var makes: String = "makes " + ", ".join(made) if not made.is_empty() else "makes nothing"
	return "Population %s · %s" % [people_text(market.get("people", 0)), makes]


## The economy health lines.
static func health_lines(economy: Dictionary) -> Array[String]:
	var s: Dictionary = economy.get("stats", { })
	var peak: int = s.get("peak_daily", 0)
	var pct: int = 100 * int(s.get("traded_yesterday", 0)) / peak if peak > 0 else 0
	return [
		"Galaxy trade vs peak: %d%%" % pct,
		"Worlds in shortage: %d of %d" % [s.get("shortage_worlds", 0), s.get("worlds", 0)],
		"Traders idle: %d of %d" % [s.get("traders_idle", 0), s.get("traders", 0)],
	]


## "Galaxy trade today: 41200 units · 388 ships under way"
static func trade_summary(economy: Dictionary) -> String:
	var moving: int = 0
	for t: Dictionary in economy.get("traders", []):
		if t.get("from", 0) != t.get("to", 0):
			moving += 1
	var traded: int = economy.get("stats", { }).get("traded_yesterday", 0)
	return "Galaxy trade today: %d units · %d ships under way" % [traded, moving]


## "Freighter 117" or "Trader 12".
static func trader_name(index: int, trader: Dictionary) -> String:
	return ("Freighter %d" if trader.get("bulk", false) else "Trader %d") % index


## What a selected ship is doing, as lines.
static func trader_lines(trader: Dictionary, galaxy: Dictionary, goods: Array) -> Array[String]:
	var systems: Array = galaxy.get("systems", [])
	var dest: String = systems[trader.get("dest", 0)].get("name", "")
	var cargo: Dictionary = trader.get("cargo", { })
	if cargo.is_empty():
		var moving: bool = trader.get("from", 0) != trader.get("to", 0)
		return ["Empty, heading to %s" % dest if moving else "Docked at %s" % dest]
	var good: String = goods[cargo.get("good", 0)].get("name", "")
	var lines: Array[String] = ["Carrying %d %s to %s" % [cargo.get("qty", 0), good, dest]]
	var seen: int = cargo.get("seen_price", -1)
	var bought: String = "Bought at %d" % cargo.get("paid", 0)
	if seen >= 0:
		bought += ", expects %d (price seen day %d)" % [seen, cargo.get("seen_day", 0)]
	lines.append(bought)
	return lines
