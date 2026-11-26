class_name CombatDebugFormat
extends RefCounted
## Text and geometry helpers for the combat debug view. Presentation only:
## the fight itself runs in Rust.

const SHIP_NAMES: Array[String] = ["Your Skiff", "Raider"]
const CONTROLLER_NAMES: Dictionary = {
	"orders": "debug orders",
	"bot_aggressive": "bot (aggressive)",
	"bot_balanced": "bot (balanced)",
}


static func ship_name(ship: int) -> String:
	return SHIP_NAMES[ship] if ship >= 0 and ship < SHIP_NAMES.size() else "Ship %d" % ship


## Screen heading of a ship's bow, in degrees (0 = pointing right, y down),
## for the ship on the left (side 0) or right (side 1) of the plot.
static func heading_deg(side: int, bearing_deg: float) -> float:
	return bearing_deg if side == 0 else 180.0 + bearing_deg


## "1.8 km" / "650 m".
static func range_text(range_m: float) -> String:
	return "%.1f km" % (range_m / 1000.0) if range_m >= 1000.0 else "%d m" % roundi(range_m)


## "fighting", "Your Skiff wins", "Raider wins" or "draw".
static func outcome_text(outcome: int) -> String:
	match outcome:
		-1:
			return "fighting"
		2:
			return "draw"
	return "%s wins" % ship_name(outcome)


## One combat event as a feed line, or "" for events this feed skips.
## `layouts` holds each ship's layout (for system names).
static func format_event(event: Dictionary, layouts: Array) -> String:
	var ship: int = event.get("ship", 0)
	var who: String = ship_name(ship)
	var layout: Dictionary = layouts[ship] if ship < layouts.size() else { }
	var system: String = ShipDebugFormat.item_id(layout, "systems", event.get("system", -1))
	match event.get("kind", ""):
		"volley_fired":
			return "%s fired %s" % [who, system]
		"volley_missed":
			return "Volley missed %s" % who
		"volley_hit":
			var absorbed: float = event.get("absorbed", 0) / 10.0
			var hull: float = event.get("value", 0) / 10.0
			return "Volley hit %s (shield %.1f, hull %.1f)" % [who, absorbed, hull]
		"shield_down":
			return "%s shields down" % who
		"broken":
			return "%s: %s broken" % [who, system]
		"repaired":
			return "%s: %s repaired" % [who, system]
		"fire_started":
			return "%s: fire in %s" % [
				who,
				ShipDebugFormat.zone_name(layout, event.get("zone", -1)),
			]
		"crew_died":
			return "%s lost a crew member" % who
		"combat_ended":
			var winner: int = event.get("value", 255)
			return "Fight over: %s" % ("draw" if winner == 255 else "%s wins" % ship_name(winner))
		"fidelity":
			return "Switched to %s" % (
				"abstract" if event.get("value", 0) == 1 else "full fidelity"
			)
	return ""
