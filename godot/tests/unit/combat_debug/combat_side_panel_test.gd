extends GdUnitTestSuite
## Unit tests for scripts/combat_debug/combat_side_panel.gd.

const SCENE: String = "res://scenes/combat_debug/combat_side_panel.tscn"
var side: Dictionary = {
	"controller": "bot_aggressive",
	"split": PackedInt64Array([50, 20, 30]),
	"range": "close",
	"facing": "port",
	"fire": true,
	"shield_hp": 20.0,
	"shield_max": 40.0,
	"hull": 0.75,
	"crew_alive": 2,
	"weapons": [{ "system": 0, "charge": 0.5, "ammo": 12 }],
}
const LAYOUT: Dictionary = { "systems": [{ "id": "fore_gun" }] }


func _make_panel(editable: bool) -> CombatSidePanel:
	var panel: CombatSidePanel = auto_free(load(SCENE).instantiate()) as CombatSidePanel
	panel.editable = editable
	add_child(panel)
	return panel


func test_orders_text() -> void:
	var text: String = CombatSidePanel.orders_text(side)
	assert_str(text).is_equal("Split 50 / 20 / 30 · range: close · facing: port · fire at will")


func test_weapons_text_shows_charge_and_ammo() -> void:
	assert_str(CombatSidePanel.weapons_text(side, LAYOUT)).is_equal(
		"fore_gun: 50% charged · ammo 12"
	)


func test_weapons_text_without_weapons() -> void:
	assert_str(CombatSidePanel.weapons_text({ }, LAYOUT)).is_equal("No weapons")


func test_show_side_fills_bars_and_crew() -> void:
	var panel: CombatSidePanel = _make_panel(true)
	panel.show_side("Raider", side, LAYOUT, 3)
	assert_float((panel.get_node("%HullBar") as ProgressBar).value).is_equal(75.0)
	assert_float((panel.get_node("%ShieldBar") as ProgressBar).value).is_equal(50.0)
	assert_str((panel.get_node("%CrewLabel") as Label).text).is_equal("Crew 2/3")


func test_read_only_panel_hides_controls() -> void:
	var panel: CombatSidePanel = _make_panel(false)
	assert_bool((panel.get_node("%Controls") as Control).visible).is_false()
	assert_bool((panel.get_node("%OrdersSummary") as Control).visible).is_true()


func test_show_side_does_not_send_orders() -> void:
	var panel: CombatSidePanel = _make_panel(true)
	monitor_signals(panel)
	panel.show_side("You", side, LAYOUT, 3)
	await assert_signal(panel).wait_until(200).is_not_emitted("split_changed")


func test_moving_a_slider_sends_the_split() -> void:
	var panel: CombatSidePanel = _make_panel(true)
	monitor_signals(panel)
	(panel.get_node("%GunsSlider") as HSlider).value = 60.0
	await assert_signal(panel).is_emitted("split_changed", [60, 33, 33])


func test_range_button_sends_order() -> void:
	var panel: CombatSidePanel = _make_panel(true)
	monitor_signals(panel)
	(panel.get_node("%CloseButton") as Button).pressed.emit()
	await assert_signal(panel).is_emitted("range_chosen", ["close"])
