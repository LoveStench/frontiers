class_name ShipInspector
extends VBoxContainer
## Right-hand panel of the ship debug view: readings for the selected room,
## the crew list, and order buttons for the selected crew member.

signal crew_selected(crew: int)
signal order_chosen(order: String)

const ORDERS: Array[String] = ["go_to", "man_post", "fight_fire", "patch_breach", "repair"]

var _crew_buttons: Array[Button] = []

@onready var _room_title: Label = %RoomTitle
@onready var _readings: Label = %Readings
@onready var _crew_list: VBoxContainer = %CrewList
@onready var _order_hint: Label = %OrderHint
@onready var _order_buttons: Array[Button] = [
	%GoToButton,
	%ManPostButton,
	%FightFireButton,
	%PatchBreachButton,
	%RepairButton,
]


func _ready() -> void:
	for i: int in _order_buttons.size():
		_order_buttons[i].pressed.connect(
			func() -> void:
				order_chosen.emit(ORDERS[i]),
		)


## Readings text for one zone: O₂, CO₂, pressure, temperature, power, fire, breach.
static func readings_text(zone: Dictionary) -> String:
	var lines: Array[String] = [
		"O₂           %.1f kPa" % zone.get("o2_kpa", 0.0),
		"CO₂          %.2f kPa" % zone.get("co2_kpa", 0.0),
		"Pressure     %.1f kPa" % zone.get("pressure_kpa", 0.0),
		"Temperature  %.0f °C" % zone.get("temp_c", 0.0),
		"Power        %s" % ("on" if zone.get("powered", false) else "off"),
		"Fire         %s"
		% ("%.2f" % zone.get("fire", 0.0) if zone.get("fire", 0.0) > 0.0 else "none"),
		"Breach       %s"
		% ("%.3f m²" % zone.get("breach_m2", 0.0) if zone.get("breach_m2", 0.0) > 0.0 else "none"),
	]
	return "\n".join(lines)


## One crew row: "Ava · Bridge · helm · HP 100 · go to".
static func crew_text(crew: Dictionary, room: String) -> String:
	if not crew.get("alive", true):
		return "%s · dead" % crew.get("name", "?")
	var order: String = String(crew.get("order", "idle")).replace("_", " ")
	var walking: String = " (walking)" if crew.get("moving", false) else ""
	return "%s · %s · %s · HP %.0f · %s%s" % [
		crew.get("name", "?"),
		room,
		crew.get("role", ""),
		crew.get("health", 0.0),
		order,
		walking,
	]


func show_room(title: String, zone: Dictionary) -> void:
	_room_title.text = title
	_readings.text = readings_text(zone) if not zone.is_empty() else "Click a room to inspect it."


## Rebuilds the crew rows when the crew list changes size, then updates them.
func show_crew(crew: Array, rooms: Array[String], selected: int) -> void:
	if _crew_buttons.size() != crew.size():
		_rebuild_crew_buttons(crew.size())
	for i: int in crew.size():
		var zone: int = crew[i].get("zone", -1)
		var room: String = rooms[zone] if zone >= 0 and zone < rooms.size() else "?"
		_crew_buttons[i].text = crew_text(crew[i], room)
		_crew_buttons[i].button_pressed = i == selected
	var has_crew: bool = selected >= 0 and selected < crew.size()
	for b: Button in _order_buttons:
		b.disabled = not has_crew
	_order_hint.text = "Select a crew member to give orders."
	if has_crew:
		_order_hint.text = "Order %s (then click a room)" % crew[selected].get("name", "?")


func _rebuild_crew_buttons(count: int) -> void:
	for b: Button in _crew_buttons:
		b.queue_free()
	_crew_buttons.clear()
	for i: int in count:
		var b: Button = Button.new()
		b.toggle_mode = true
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.pressed.connect(
			func() -> void:
				crew_selected.emit(i),
		)
		_crew_list.add_child(b)
		_crew_buttons.append(b)
