class_name ShipDebugFormat
extends RefCounted
## Text and colour helpers for the ship debug view. Presentation only: the
## readings themselves come from the Rust sim.

enum Overlay {
	O2,
	PRESSURE,
	TEMP,
	CO2,
	POWER,
}

const OVERLAY_NAMES: Array[String] = ["O₂", "Pressure", "Temp", "CO₂", "Power"]
## Band colours, best (0) to worst (3). Blue to orange, never hue alone:
## each step is also darker or lighter.
const BAND_COLOURS: Array[Color] = [
	Color("#2f5d8a"),
	Color("#7a6a3a"),
	Color("#b8692e"),
	Color("#3d2a22"),
]
## Lower edge of bands 0, 1 and 2 for "higher is better" readings, or upper
## edge for "lower is better" ones (temperature, CO₂).
const O2_BANDS: Array[float] = [19.0, 16.0, 10.0]
const PRESSURE_BANDS: Array[float] = [90.0, 60.0, 30.0]
const TEMP_BANDS: Array[float] = [35.0, 60.0, 100.0]
const CO2_BANDS: Array[float] = [1.0, 3.0, 5.0]
const BREACH_SIZES: Array[float] = [0.01, 0.05, 0.25]
const BREACH_SIZE_NAMES: Array[String] = ["S", "M", "L"]


## "Day 0 · 00:00:12.35" from a tick count at `per_second` ticks a second.
static func format_clock(tick: int, per_second: int) -> String:
	var seconds: int = tick / per_second
	var hundredths: int = (tick % per_second) * 100 / per_second
	var day: int = seconds / 86400
	var hours: int = (seconds / 3600) % 24
	var minutes: int = (seconds / 60) % 60
	return "Day %d · %02d:%02d:%02d.%02d" % [day, hours, minutes, seconds % 60, hundredths]


## Band 0 (best) to 3 (worst) for a zone's reading under `overlay`.
static func band(overlay: Overlay, zone: Dictionary) -> int:
	match overlay:
		Overlay.O2:
			return _band_high_good(zone.get("o2_kpa", 0.0), O2_BANDS)
		Overlay.PRESSURE:
			return _band_high_good(zone.get("pressure_kpa", 0.0), PRESSURE_BANDS)
		Overlay.TEMP:
			return _band_low_good(zone.get("temp_c", 0.0), TEMP_BANDS)
		Overlay.CO2:
			return _band_low_good(zone.get("co2_kpa", 0.0), CO2_BANDS)
		Overlay.POWER:
			return 0 if zone.get("powered", false) else 3
	return 0


static func _band_high_good(value: float, edges: Array[float]) -> int:
	for i: int in edges.size():
		if value >= edges[i]:
			return i
	return edges.size()


static func _band_low_good(value: float, edges: Array[float]) -> int:
	for i: int in edges.size():
		if value < edges[i]:
			return i
	return edges.size()


## Legend labels for an overlay's four bands.
static func legend(overlay: Overlay) -> Array[String]:
	match overlay:
		Overlay.O2:
			return ["≥19 kPa", "16–19", "10–16", "<10 / vacuum"]
		Overlay.PRESSURE:
			return ["≥90 kPa", "60–90", "30–60", "<30 / vacuum"]
		Overlay.TEMP:
			return ["<35 °C", "35–60", "60–100", "≥100"]
		Overlay.CO2:
			return ["<1 kPa", "1–3", "3–5", "≥5"]
	return ["powered", "", "", "unpowered"]


## The room label of a zone, or "zone N".
static func zone_name(layout: Dictionary, zone: int) -> String:
	var zones: Array = layout.get("zones", [])
	var rooms: Array = layout.get("rooms", [])
	if zone < 0 or zone >= zones.size():
		return "zone %d" % zone
	var room: int = zones[zone].get("room", -1)
	return rooms[room].get("label", "?") if room >= 0 and room < rooms.size() else "zone %d" % zone


## An id from a layout list ("doors", "systems", ...) by index.
static func item_id(layout: Dictionary, list: String, index: int) -> String:
	var items: Array = layout.get(list, [])
	return (
		items[index].get("id", "?")
		if index >= 0 and index < items.size()
		else "%s %d" % [list, index]
	)


## One ship event as a feed line, or "" for events this view does not show.
static func format_event(
	event: Dictionary,
	layout: Dictionary,
	crew_names: Array[String],
	per_second: int,
) -> String:
	var text: String = _event_text(event, layout, crew_names)
	if text.is_empty():
		return ""
	return "%s  %s" % [format_clock(event.get("tick", 0), per_second).substr(8), text]


static func _event_text(event: Dictionary, layout: Dictionary, crew_names: Array[String]) -> String:
	var value: int = event.get("value", 0)
	var zone: String = zone_name(layout, event.get("zone", -1))
	match event.get("kind", ""):
		"breached":
			return "Hull breach in %s (%.2f m²)" % [zone, value / 10000.0]
		"breach_sealed":
			return "Breach in %s patched" % zone
		"fire_started":
			return "Fire started in %s" % zone
		"fire_out":
			return "Fire in %s is out" % zone
		"conduit":
			var conduit: String = item_id(layout, "conduits", event.get("conduit", -1))
			return "Conduit %s %s" % [conduit, "repaired" if value == 1 else "cut"]
		"door":
			var door: String = item_id(layout, "doors", event.get("door", -1))
			return "Door %s %s" % [door, ["opened", "closed", "sealed"][clampi(value, 0, 2)]]
		"power":
			var system: String = item_id(layout, "systems", event.get("system", -1))
			return "%s %s" % [system, "powered" if value == 1 else "lost power"]
		"overheated":
			return "%s overheated" % item_id(layout, "systems", event.get("system", -1))
		"broken":
			return "%s broken" % item_id(layout, "systems", event.get("system", -1))
		"repaired":
			return "%s repaired" % item_id(layout, "systems", event.get("system", -1))
		"recovered":
			return "%s cooled and restarted" % item_id(layout, "systems", event.get("system", -1))
		"crew_died", "crew_blocked":
			var c: int = event.get("crew", -1)
			var who: String = crew_names[c] if c >= 0 and c < crew_names.size() else "Crew %d" % c
			if event.get("kind") == "crew_died":
				return "%s died" % who
			return "%s's way is blocked" % who
	return ""
