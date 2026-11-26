extends GdUnitTestSuite
## Unit tests for scripts/main/main.gd.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"


func _make_main() -> Main:
	var main: Main = auto_free(load(MAIN_SCENE).instantiate()) as Main
	add_child(main)
	return main


func test_show_spike_value_sets_label_from_bridge() -> void:
	var main: Main = _make_main()
	var label: Label = main.get_node("%ValueLabel") as Label
	assert_str(label.text).is_equal("Sim says: 5050")


func test_show_spike_value_uses_label_prefix() -> void:
	var main: Main = _make_main()
	main.label_prefix = "Value: "
	main.show_spike_value()
	var label: Label = main.get_node("%ValueLabel") as Label
	assert_str(label.text).is_equal("Value: 5050")


func test_show_spike_value_emits_signal_with_value() -> void:
	var main: Main = _make_main()
	monitor_signals(main)
	main.show_spike_value()
	await assert_signal(main).is_emitted("spike_value_shown", [5050])
