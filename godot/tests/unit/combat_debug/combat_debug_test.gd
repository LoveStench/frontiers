extends GdUnitTestSuite
## Unit tests for scripts/combat_debug/combat_debug.gd, against the real Rust sim.

const SCENE: String = "res://scenes/combat_debug/combat_debug.tscn"


func _make_view() -> CombatDebug:
	var view: CombatDebug = auto_free(load(SCENE).instantiate()) as CombatDebug
	add_child(view)
	await assert_func(_bridge(view), "has_combat").wait_until(3000).is_true()
	await await_idle_frame()
	return view


func _bridge(view: CombatDebug) -> SimBridge:
	return view.get_node("SimBridge") as SimBridge


func _side(view: CombatDebug, key: String) -> Variant:
	var sides: Array = _bridge(view).combat_state().get("sides", [])
	return sides[0].get(key) if not sides.is_empty() else null


func test_opening_view_opens_the_duel() -> void:
	var view: CombatDebug = await _make_view()
	assert_int(_bridge(view).ship_count()).is_equal(2)
	var deck: DeckPlan = view.get_node("%OurDeck") as DeckPlan
	assert_float(deck.custom_minimum_size.x).is_greater(0.0)


func test_range_order_reaches_the_sim() -> void:
	var view: CombatDebug = await _make_view()
	(view.get_node("%OurPanel/%CloseButton") as Button).pressed.emit()
	await assert_func(self, "_side", [view, "range"]).wait_until(3000).is_equal("close")


func test_facing_order_reaches_the_sim() -> void:
	var view: CombatDebug = await _make_view()
	(view.get_node("%OurPanel/%PortButton") as Button).pressed.emit()
	await assert_func(self, "_side", [view, "facing"]).wait_until(3000).is_equal("port")


func test_mode_button_switches_to_abstract() -> void:
	var view: CombatDebug = await _make_view()
	view.toggle_mode()
	await assert_func(_bridge(view), "is_abstract").wait_until(3000).is_true()
	await await_idle_frame()
	assert_str((view.get_node("%ModeLabel") as Label).text).is_equal("Abstract (1 s steps)")


func test_enemy_panel_is_read_only() -> void:
	var view: CombatDebug = await _make_view()
	var enemy: CombatSidePanel = view.get_node("%EnemyPanel") as CombatSidePanel
	assert_bool(enemy.editable).is_false()
