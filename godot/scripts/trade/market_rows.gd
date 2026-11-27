class_name MarketRows
extends RefCounted
## Builds the market screen's rows for one world from SimBridge data: the
## live market (economy_state markets[w]) and the player's own memories
## (player_state memory). Chooses what to show; computes no prices.


## One row per good the world sells (stock above what it keeps) or buys:
## `{good, name, for_sale, will_buy, price, change, best, held, short}`.
static func rows(
	world: int,
	economy: Dictionary,
	player: Dictionary,
	galaxy: Dictionary,
	goods: Array,
) -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	var markets: Array = economy.get("markets", [])
	if world < 0 or world >= markets.size():
		return out
	var m: Dictionary = markets[world]
	var stock: PackedInt64Array = m.get("stock", PackedInt64Array())
	var target: PackedInt64Array = m.get("target", PackedInt64Array())
	var prices: PackedInt64Array = m.get("prices", PackedInt64Array())
	var before: Dictionary = last_visit(world, player)
	for g: int in stock.size():
		var for_sale: int = maxi(stock[g] - target[g], 0)
		var will_buy: int = maxi(target[g] - stock[g], 0) if target[g] > 0 else 0
		if for_sale == 0 and target[g] == 0:
			continue
		var was: int = before["prices"][g] if not before.is_empty() else -1
		out.append(
			{
				"good": g,
				"name": TradeFormat.good_name(g, goods),
				"for_sale": for_sale,
				"will_buy": will_buy,
				"buys": target[g] > 0,
				"price": prices[g],
				"change": TradeFormat.change(prices[g], was),
				"best": best_elsewhere(g, for_sale > 0, world, player, galaxy),
				"held": held(g, player),
				"short": (int(m.get("short", 0)) >> g) & 1 == 1,
			}
		)
	return out


## The player's memory of `world` (from when they last left it), or {}.
static func last_visit(world: int, player: Dictionary) -> Dictionary:
	for mem: Dictionary in player.get("memory", []):
		if mem["world"] == world:
			return mem
	return { }


static func held(good: int, player: Dictionary) -> int:
	for lot: Dictionary in player.get("hold", []):
		if lot["good"] == good:
			return lot["qty"]
	return 0


static func paid(good: int, player: Dictionary) -> int:
	for lot: Dictionary in player.get("hold", []):
		if lot["good"] == good:
			return lot["paid"]
	return 0


## For a good on sale here, the best remembered buyer elsewhere
## ("Fenovane ~110 · 4 d"); otherwise the cheapest remembered seller
## ("sold at Fenovane 71 · 4 d"). "none remembered" if neither.
static func best_elsewhere(
	good: int,
	on_sale_here: bool,
	world: int,
	player: Dictionary,
	galaxy: Dictionary,
) -> String:
	var here: int = player.get("docked", -1)
	var best: Dictionary = { }
	for mem: Dictionary in player.get("memory", []):
		if mem["world"] == world or mem["system"] == here:
			continue
		var buys: bool = (int(mem["buys"]) >> good) & 1 == 1
		var sells: bool = mem["spare"][good] > 0
		if on_sale_here and buys:
			if best.is_empty() or mem["estimate"][good] > best["estimate"][good]:
				best = mem
		elif not on_sale_here and sells:
			if best.is_empty() or mem["prices"][good] < best["prices"][good]:
				best = mem
	if best.is_empty():
		return "none remembered"
	var name: String = TradeFormat.system_name(best["system"], galaxy)
	var age: String = "%d d" % best["age_days"]
	if on_sale_here:
		return "%s ~%d · %s" % [name, best["estimate"][good], age]
	return "sold at %s %d · %s" % [name, best["prices"][good], age]


## Worlds in `system`, in galaxy order.
static func worlds_in(system: int, galaxy: Dictionary) -> Array[int]:
	var out: Array[int] = []
	var worlds: Array = galaxy.get("worlds", [])
	for w: int in worlds.size():
		if worlds[w].get("system", -1) == system:
			out.append(w)
	return out
