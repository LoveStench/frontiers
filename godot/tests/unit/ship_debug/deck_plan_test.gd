extends GdUnitTestSuite
## Unit tests for scripts/ship_debug/deck_plan.gd (hit testing).

const SCENE: String = "res://scenes/ship_debug/deck_plan.tscn"


func _make_deck() -> DeckPlan:
	var deck: DeckPlan = auto_free(load(SCENE).instantiate()) as DeckPlan
	add_child(deck)
	deck.set_layout(
		{
			"width": 10,
			"height": 6,
			"rooms": [
				{ "label": "A", "rect": Rect2(1, 1, 3, 3) },
				{ "label": "B", "rect": Rect2(5, 1, 3, 3) },
			],
			"zones": [
				{ "room": 0, "rect": Rect2(1, 1, 3, 3) },
				{ "room": 1, "rect": Rect2(5, 1, 3, 3) },
			],
			"doors": [{ "pos": Vector2(4.5, 2.5) }],
			"conduits": [{ "points": PackedVector2Array([Vector2(2, 5), Vector2(7, 5)]) }],
			"systems": [],
		},
	)
	deck.set_state({ "crew": [{ "pos": Vector2(2.5, 2.5), "name": "Ava" }] })
	return deck


func test_hit_room_inside_rect() -> void:
	var deck: DeckPlan = _make_deck()
	assert_array(deck.hit(deck.to_px(Vector2(6, 2)))).is_equal(["zone", 1])


func test_hit_door_beats_room() -> void:
	var deck: DeckPlan = _make_deck()
	assert_array(deck.hit(deck.to_px(Vector2(4.4, 2.5)))).is_equal(["door", 0])


func test_hit_crew_beats_room() -> void:
	var deck: DeckPlan = _make_deck()
	assert_array(deck.hit(deck.to_px(Vector2(2.5, 2.6)))).is_equal(["crew", 0])


func test_hit_conduit_near_line() -> void:
	var deck: DeckPlan = _make_deck()
	assert_array(deck.hit(deck.to_px(Vector2(4.5, 5.1)))).is_equal(["conduit", 0])


func test_hit_empty_space_is_nothing() -> void:
	var deck: DeckPlan = _make_deck()
	assert_array(deck.hit(deck.to_px(Vector2(9.5, 0.2)))).is_equal(["", -1])


func test_set_layout_asks_for_the_ship_at_the_smallest_tiles() -> void:
	var deck: DeckPlan = _make_deck()
	assert_vector(deck.custom_minimum_size).is_equal(
		Vector2(10, 6) * deck.min_tile_px + deck.margin_px * 2.0
	)


func test_tiles_scale_to_fit_the_space_given() -> void:
	var deck: DeckPlan = _make_deck()
	deck.size = Vector2(10, 6) * 24.0 + deck.margin_px * 2.0
	assert_float(deck.tile_px).is_equal_approx(24.0, 0.01)
	deck.size = Vector2(2000, 2000)
	assert_float(deck.tile_px).is_equal(deck.max_tile_px)
	deck.size = Vector2(50, 50)
	assert_float(deck.tile_px).is_equal(deck.min_tile_px)
