extends GdUnitTestSuite
## Unit tests for scripts/main/main.gd.


func test_main_hosts_sim_debug_view() -> void:
	var main: Main = auto_free(load("res://scenes/main/main.tscn").instantiate()) as Main
	add_child(main)
	assert_object(main.get_node_or_null("SimDebug")).is_instanceof(SimDebug)
