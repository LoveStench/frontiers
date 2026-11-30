extends GdUnitTestSuite
## Unit tests for scripts/ui/label_placer.gd.

const SIZE: Vector2 = Vector2(40, 12)


func _rects(anchors: Array[Vector2], offsets: Array[Vector2]) -> Array[Rect2]:
	var out: Array[Rect2] = []
	for i: int in anchors.size():
		out.append(Rect2(anchors[i] + offsets[i] - Vector2(0.0, SIZE.y * 0.8), SIZE))
	return out


func test_a_lone_label_goes_right_and_above() -> void:
	var offsets: Array[Vector2] = LabelPlacer.place([Vector2.ZERO], [SIZE], 5.0, [])
	assert_vector(offsets[0]).is_equal(Vector2(LabelPlacer.GAP_X, -LabelPlacer.GAP_Y))


func test_neighbouring_labels_do_not_overlap() -> void:
	var anchors: Array[Vector2] = [Vector2(0, 0), Vector2(20, 2), Vector2(-15, 3)]
	var offsets: Array[Vector2] = LabelPlacer.place(anchors, [SIZE, SIZE, SIZE], 5.0, [])
	var rects: Array[Rect2] = _rects(anchors, offsets)
	assert_bool(rects[0].intersects(rects[1])).is_false()
	assert_bool(rects[1].intersects(rects[2])).is_false()
	assert_bool(rects[0].intersects(rects[2])).is_false()


func test_a_label_avoids_a_taken_rectangle() -> void:
	var taken: Array[Rect2] = [Rect2(5, -40, 80, 40)]
	var anchors: Array[Vector2] = [Vector2.ZERO]
	var offsets: Array[Vector2] = LabelPlacer.place(anchors, [SIZE], 5.0, taken)
	assert_bool(_rects(anchors, offsets)[0].intersects(taken[0])).is_false()


func test_with_nowhere_free_the_first_place_is_used() -> void:
	var taken: Array[Rect2] = [Rect2(-500, -500, 1000, 1000)]
	var offsets: Array[Vector2] = LabelPlacer.place([Vector2.ZERO], [SIZE], 5.0, taken)
	assert_vector(offsets[0]).is_equal(Vector2(LabelPlacer.GAP_X, -LabelPlacer.GAP_Y))


func test_no_labels_is_empty() -> void:
	assert_array(LabelPlacer.place([], [], 5.0, [])).is_empty()
