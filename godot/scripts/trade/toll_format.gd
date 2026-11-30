class_name TollFormat
extends RefCounted
## Text for the toll card, from SimBridge.toll_demand. Wording only; the
## toll, its terms and the clan's memory come from Rust.


static func title(toll: Dictionary) -> String:
	# A no-break space keeps the amount on one line.
	var amount: String = TradeFormat.credits(toll["toll"]).replace(" ", "\u00a0")
	return "The %s clan demands %s" % [toll["clan"], amount]


## Who is asking and where, what is at stake, and what refusing risks.
static func lines(toll: Dictionary, galaxy: Dictionary) -> Array[String]:
	var out: Array[String] = [
		"%s, stopping you as you leave %s."
		% [String(toll["temper"]).capitalize(), TradeFormat.system_name(toll["system"], galaxy)],
		"Your cargo is worth about %s." % TradeFormat.credits(toll["value"]),
	]
	if toll["in_cargo"]:
		out.append("You cannot afford it: they will take it in cargo.")
	out.append("If you pay: they let you pass this time.")
	out.append(
		"If you refuse: %d%% chance of a raid that takes %d%% of your cargo."
		% [toll["raid_pct"], toll["take_pct"]]
	)
	out.append(memory(toll["refusals"], toll["refusals_max"]))
	return out


## What the clan remembers of the player's refusals.
static func memory(refusals: int, most: int) -> String:
	if refusals <= 0:
		return "You have never refused them. From %d refusals on, they attack on sight." % most
	var times: String = "once" if refusals == 1 else "%d times" % refusals
	return "You have refused them %s. From %d refusals on, they attack on sight." % [times, most]


static func pay_text(toll: Dictionary) -> String:
	if not toll["in_cargo"]:
		return "Pay " + TradeFormat.credits(toll["toll"])
	var share: int = int(toll["toll"]) * 100 / maxi(int(toll["value"]), 1)
	return "Pay about %d%% of your cargo" % maxi(share, 1)
