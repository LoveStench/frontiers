class_name TradeFormat
extends RefCounted
## Text for the trade map and market screen, from SimBridge's player,
## galaxy and economy dictionaries. Wording only; every rule (prices,
## estimates, what can be traded) lives in Rust.


## 24310 -> "24,310".
static func thousands(n: int) -> String:
	var digits: String = str(absi(n))
	var out: String = ""
	while digits.length() > 3:
		out = "," + digits.right(3) + out
		digits = digits.left(digits.length() - 3)
	return ("-" if n < 0 else "") + digits + out


static func credits(n: int) -> String:
	return thousands(n) + " cr"


static func hold(held: int, capacity: int) -> String:
	return "Hold %d / %d" % [held, capacity]


static func clock(day: int, hour: int) -> String:
	return "Day %d, %02d:00" % [day, hour]


static func system_name(system: int, galaxy: Dictionary) -> String:
	var systems: Array = galaxy.get("systems", [])
	return systems[system].get("name", "?") if system >= 0 and system < systems.size() else "?"


static func world_name(world: int, galaxy: Dictionary) -> String:
	var worlds: Array = galaxy.get("worlds", [])
	return worlds[world].get("name", "?") if world >= 0 and world < worlds.size() else "?"


static func good_name(good: int, goods: Array) -> String:
	return goods[good].get("name", "?") if good >= 0 and good < goods.size() else "?"


## "Docked at Elsk Prime", "Flying to Elsk Station" or
## "Under way: Elsk → Marmund".
static func location(player: Dictionary, galaxy: Dictionary) -> String:
	if player.is_empty():
		return ""
	var docked: int = player.get("docked", -1)
	if docked >= 0:
		var at: int = player.get("docked_world", -1)
		return "Docked at " + (world_name(at, galaxy) if at >= 0 else system_name(docked, galaxy))
	if player.get("from", -1) == player.get("to", -2):
		return "Flying to " + world_name(player.get("land", -1), galaxy)
	return (
		"Under way: %s → %s"
		% [system_name(player.get("from", -1), galaxy), system_name(player.get("to", -1), galaxy)]
	)


## "in 7 h" or "in 2 d 3 h".
static func eta(hours: int) -> String:
	if hours < 24:
		return "in %d h" % maxi(hours, 0)
	return "in %d d %d h" % [hours / 24, hours % 24]


## One line per stop still ahead: "Marmund · in 7 h".
static func route_lines(player: Dictionary, galaxy: Dictionary, hour_now: int) -> Array[String]:
	var out: Array[String] = []
	if player.get("docked", -1) >= 0:
		return out
	var at: int = player.get("to", -1)
	var hours: int = int(player.get("arrive", 0)) - hour_now
	var local: bool = player.get("from", -1) == at
	var first: String = world_name(player.get("land", -1), galaxy) if local else system_name(
		at,
		galaxy,
	)
	out.append("%s · %s" % [first, eta(hours)])
	for next: int in player.get("rest", PackedInt64Array()):
		hours += lane_hours(at, next, galaxy)
		at = next
		out.append("%s · %s" % [system_name(at, galaxy), eta(hours)])
	return out


static func lane_hours(a: int, b: int, galaxy: Dictionary) -> int:
	for lane: Dictionary in galaxy.get("lanes", []):
		if (lane["a"] == a and lane["b"] == b) or (lane["a"] == b and lane["b"] == a):
			return lane["hours"]
	return 0


## "seen today" or "seen 4 d" (how old a remembered price is).
static func age(age_days: int) -> String:
	return "seen today" if age_days <= 0 else "seen %d d" % age_days


## Against the price when you last left: "▲ 3 (was 16)", "steady", or
## "first visit" with no memory (`before` < 0).
static func change(now: int, before: int) -> String:
	if before < 0:
		return "first visit"
	if now == before:
		return "steady"
	return "%s %d (was %d)" % ["▲" if now > before else "▼", absi(now - before), before]


## "You" for the player's own ship, else "Ship 117".
static func trader_name(trader: int, player_trader: int) -> String:
	return "You" if trader == player_trader else "Ship %d" % trader


## "22:00  Ship 117 sold 1,500 Water · Water 13 → 10".
static func traffic_line(note: Dictionary, goods: Array, player_trader: int) -> String:
	var good: String = good_name(note.get("good", -1), goods)
	return (
		"%02d:00  %s %s %s %s · %s %d → %d"
		% [
			int(note.get("hour", 0)) % 24,
			trader_name(note.get("trader", -1), player_trader),
			"sold" if note.get("sold", false) else "bought",
			thousands(note.get("qty", 0)),
			good,
			good,
			note.get("price_before", 0),
			note.get("price_after", 0),
		]
	)


## The trade panel's preview lines for a quote from SimBridge.quote.
static func preview_lines(
	quote: Dictionary,
	qty: int,
	selling: bool,
	paid: int,
	held: int,
	capacity: int,
) -> Array[String]:
	var out: Array[String] = []
	if not quote.get("ok", false) or qty <= 0:
		return out
	var total: int = quote["total"]
	out.append(("You get " if selling else "You pay ") + credits(total))
	out.append("Average per unit %.1f" % (float(total) / qty))
	out.append("Price here after: %d" % quote["price_after"])
	if selling and paid > 0:
		var profit: int = total - paid * qty
		out.append("Profit on what you paid: %s%s" % ["+" if profit >= 0 else "", credits(profit)])
	var after: int = held - qty if selling else held + qty
	out.append("Hold after: %d / %d" % [after, capacity])
	return out


## The age chip on the map for `system`: "live" while docked there, the
## freshest remembered price's age, or "no prices".
static func map_chip(system: int, player: Dictionary) -> String:
	if player.get("docked", -1) == system:
		return "live"
	var best: int = -1
	for m: Dictionary in player.get("memory", []):
		if m["system"] == system and (best < 0 or m["age_days"] < best):
			best = m["age_days"]
	return "no prices" if best < 0 else age(best)


## The remembered prices for one world on the map's system card: a heading
## ("Fenovane II · seen 4 d · trusted 92%") then "Machinery  104 → ~110"
## for each good it bought or had spare.
static func memory_lines(mem: Dictionary, goods: Array, galaxy: Dictionary) -> Array[String]:
	var out: Array[String] = [
		"%s · %s · trusted %d%%"
		% [world_name(mem["world"], galaxy), age(mem["age_days"]), mem["trust_pct"]]
	]
	var prices: PackedInt64Array = mem["prices"]
	for g: int in prices.size():
		var buys: bool = (int(mem["buys"]) >> g) & 1 == 1
		var sells: bool = mem["spare"][g] > 0
		if not (buys or sells):
			continue
		var tag: String = "" if buys else " (sells)"
		out.append("  %s%s  %d → ~%d" % [good_name(g, goods), tag, prices[g], mem["estimate"][g]])
	return out
