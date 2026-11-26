extends GdUnitTestSuite
## Unit tests for scripts/ship_debug/ship_debug.gd, against the real Rust sim.

const SCENE: String = "res://scenes/ship_debug/ship_debug.tscn"


func _make_view() -> ShipDebug:
	var view: ShipDebug = auto_free(load(SCENE).instantiate()) as ShipDebug
	add_child(view)
	await assert_func(_bridge(view), "has_ship").wait_until(3000).is_true()
	await await_idle_frame()
	return view


func _bridge(view: ShipDebug) -> SimBridge:
	return view.get_node("SimBridge") as SimBridge


## Index of the zone whose room has `label`.
func _zone(view: ShipDebug, label: String) -> int:
	var layout: Dictionary = _bridge(view).ship_layout()
	for z: int in (layout["zones"] as Array).size():
		if ShipDebugFormat.zone_name(layout, z) == label:
			return z
	return -1


func _zone_reading(view: ShipDebug, zone: int, key: String) -> float:
	var zones: Array = _bridge(view).ship_state().get("zones", [])
	return zones[zone].get(key, 0.0) if zone < zones.size() else 0.0


func test_opening_view_opens_scenario_and_draws_layout() -> void:
	var view: ShipDebug = await _make_view()
	var deck: DeckPlan = view.get_node("%DeckPlan") as DeckPlan
	assert_float(deck.custom_minimum_size.x).is_greater(0.0)


func test_breach_tool_breaches_clicked_room() -> void:
	var view: ShipDebug = await _make_view()
	var cargo: int = _zone(view, "Cargo")
	view.set_tool(ShipDebug.Tool.BREACH)
	view.on_zone_clicked(cargo)
	await assert_func(self, "_zone_reading", [view, cargo, "breach_m2"]) \
			.wait_until(3000) \
			.is_not_equal(0.0)


func test_fire_tool_starts_fire() -> void:
	var view: ShipDebug = await _make_view()
	var cargo: int = _zone(view, "Cargo")
	view.set_tool(ShipDebug.Tool.FIRE)
	view.on_zone_clicked(cargo)
	await assert_func(self, "_zone_reading", [view, cargo, "fire"]).wait_until(3000).is_not_equal(
		0.0
	)


func test_door_tool_cycles_door_state() -> void:
	var view: ShipDebug = await _make_view()
	view.set_tool(ShipDebug.Tool.DOOR)
	var before: int = (_bridge(view).ship_state()["doors"] as PackedInt64Array)[0]
	view.on_door_clicked(0)
	await assert_func(self, "_door_state", [view, 0]).wait_until(3000).is_equal((before + 1) % 3)


func _door_state(view: ShipDebug, door: int) -> int:
	return (_bridge(view).ship_state().get("doors", PackedInt64Array()) as PackedInt64Array)[door]


func test_order_goes_to_selected_crew() -> void:
	var view: ShipDebug = await _make_view()
	view.select_crew(1)
	view.pending_order = "go_to"
	view.on_zone_clicked(_zone(view, "Cargo"))
	await assert_func(self, "_crew_order", [view, 1]).wait_until(3000).is_equal("go_to")


func _crew_order(view: ShipDebug, crew: int) -> String:
	var list: Array = _bridge(view).ship_state().get("crew", [])
	return list[crew].get("order", "") if crew < list.size() else ""


func test_man_post_in_room_without_post_shows_error() -> void:
	var view: ShipDebug = await _make_view()
	view.select_crew(1)
	view.pending_order = "man_post"
	view.on_zone_clicked(_zone(view, "Cargo"))
	assert_str((view.get_node("%ShipErrorLabel") as Label).text).is_equal(
		"No post to man in Cargo."
	)
