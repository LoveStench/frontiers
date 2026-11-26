extends GdUnitTestSuite
## End-to-end: the game boots into the main scene and shows a number from Rust.

const MAIN_SCENE: String = "res://scenes/main/main.tscn"


func test_main_scene_shows_number_from_rust() -> void:
	var runner: GdUnitSceneRunner = scene_runner(MAIN_SCENE)
	await runner.simulate_frames(2)
	var label: Label = runner.find_child("ValueLabel") as Label
	assert_object(label).is_not_null()
	assert_str(label.text).is_equal("Sim says: 5050")
	assert_bool(label.is_visible_in_tree()).is_true()
