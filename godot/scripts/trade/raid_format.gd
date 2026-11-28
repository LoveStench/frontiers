class_name RaidFormat
extends RefCounted
## Wording for the raid notice (approved mock: raid notice canvas): the
## banner, the traffic line and the trade map's pirate marks, from
## SimBridge.player_state's `last_raid` and `pirates_seen`. Wording only.


## "Pirates raided you leaving Lorgard".
static func title(raid: Dictionary, galaxy: Dictionary) -> String:
	return "Pirates raided you leaving %s" % TradeFormat.system_name(raid.get("system", -1), galaxy)


## "They took 120 Alloys and 8 Electronics (you paid 19,840 cr for them).
## Your ship will remember pirates at Lorgard for 90 days."
static func detail(
	raid: Dictionary,
	goods: Array,
	galaxy: Dictionary,
	player: Dictionary,
) -> String:
	var system: int = raid.get("system", -1)
	var text: String = (
		"They took %s (you paid %s for them)."
		% [taken(raid, goods, " and "), TradeFormat.credits(raid.get("paid", 0))]
	)
	var seen: Dictionary = seen_at(system, player)
	if seen.is_empty():
		return text
	var days: int = seen["until_day"] - seen["raided_day"]
	return (
		text
		+ (
			" Your ship will remember pirates at %s for %d days."
			% [TradeFormat.system_name(system, galaxy), days]
		)
	)


## "120 Alloys, 8 Electronics", the last joined with `last` (", " or " and ").
static func taken(raid: Dictionary, goods: Array, last: String) -> String:
	var parts: Array[String] = []
	for lot: Dictionary in raid.get("taken", []):
		parts.append(
			"%s %s" % [TradeFormat.thousands(lot["qty"]), TradeFormat.good_name(lot["good"], goods)]
		)
	if parts.size() < 2:
		return "".join(parts)
	return ", ".join(parts.slice(0, parts.size() - 1)) + last + parts.back()


## "Day 1101, 22:00  Pirates raided you leaving Lorgard · took 120 Alloys, 8 Electronics".
static func traffic_line(raid: Dictionary, goods: Array, galaxy: Dictionary) -> String:
	var hour: int = raid.get("hour", 0)
	return (
		"Day %d, %02d:00  %s · took %s"
		% [hour / 24, hour % 24, title(raid, galaxy), taken(raid, goods, ", ")]
	)


## The player's `pirates_seen` entry for `system`, or {} if none.
static func seen_at(system: int, player: Dictionary) -> Dictionary:
	for s: Dictionary in player.get("pirates_seen", []):
		if s["system"] == system:
			return s
	return { }


## The map chip: "pirates · raided you 2 d ago" ("… today").
static func chip(seen: Dictionary, today: int) -> String:
	var days: int = today - int(seen["raided_day"])
	return "pirates · raided you %s" % ("today" if days <= 0 else "%d d ago" % days)


## The system card: "Pirates raided you leaving here 2 days ago. You will
## remember it for 88 more days."
static func info(seen: Dictionary, today: int) -> String:
	var ago: int = today - int(seen["raided_day"])
	var left: int = maxi(int(seen["until_day"]) - today, 0)
	var when: String = "today" if ago <= 0 else ("1 day ago" if ago == 1 else "%d days ago" % ago)
	return (
		"Pirates raided you leaving here %s. You will remember it for %d more %s."
		% [when, left, "day" if left == 1 else "days"]
	)
