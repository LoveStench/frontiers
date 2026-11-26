extends GdUnitTestSuite
## Unit tests for scripts/ship_debug/ship_inspector.gd.

const SCENE: String = "res://scenes/ship_debug/ship_inspector.tscn"


func _make_inspector() -> ShipInspector:
	var inspector: ShipInspector = auto_free(load(SCENE).instantiate()) as ShipInspector
	add_child(inspector)
	return inspector


func test_readings_text_shows_values() -> void:
	var zone: Dictionary = { "o2_kpa": 21.04, "pressure_kpa": 101.3, "powered": true, "fire": 0.0 }
	var text: String = ShipInspector.readings_text(zone)
	assert_str(text).contains("O₂           21.0 kPa")
	assert_str(text).contains("Power        on")
	assert_str(text).contains("Fire         none")


func test_readings_text_shows_fire_and_breach() -> void:
	var text: String = ShipInspector.readings_text({ "fire": 0.5, "breach_m2": 0.05 })
	assert_str(text).contains("Fire         0.50")
	assert_str(text).contains("Breach       0.050 m²")


func test_crew_text_dead() -> void:
	assert_str(ShipInspector.crew_text({ "name": "Bo", "alive": false }, "Cargo")).is_equal(
		"Bo · dead"
	)


func test_crew_text_walking() -> void:
	var crew: Dictionary = {
		"name": "Ava",
		"alive": true,
		"role": "helm",
		"health": 100.0,
		"order": "go_to",
		"moving": true,
	}
	assert_str(ShipInspector.crew_text(crew, "Bridge")).is_equal(
		"Ava · Bridge · helm · HP 100 · go to (walking)"
	)


func test_show_crew_disables_orders_without_selection() -> void:
	var inspector: ShipInspector = _make_inspector()
	var rooms: Array[String] = ["Bridge"]
	inspector.show_crew([{ "name": "Ava", "zone": 0 }], rooms, -1)
	assert_bool((inspector.get_node("%GoToButton") as Button).disabled).is_true()


func test_show_crew_enables_orders_with_selection() -> void:
	var inspector: ShipInspector = _make_inspector()
	var rooms: Array[String] = ["Bridge"]
	inspector.show_crew([{ "name": "Ava", "zone": 0 }], rooms, 0)
	assert_bool((inspector.get_node("%GoToButton") as Button).disabled).is_false()
	assert_str((inspector.get_node("%OrderHint") as Label).text).is_equal(
		"Order Ava (then click a room)"
	)


func test_order_button_emits_order_name() -> void:
	var inspector: ShipInspector = _make_inspector()
	var rooms: Array[String] = ["Bridge"]
	inspector.show_crew([{ "name": "Ava", "zone": 0 }], rooms, 0)
	monitor_signals(inspector)
	(inspector.get_node("%FightFireButton") as Button).pressed.emit()
	await assert_signal(inspector).is_emitted("order_chosen", ["fight_fire"])
