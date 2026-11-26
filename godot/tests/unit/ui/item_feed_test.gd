extends GdUnitTestSuite
## Unit tests for scripts/ui/item_feed.gd.


func _texts(list: ItemList) -> Array[String]:
	var out: Array[String] = []
	for i: int in list.item_count:
		out.append(list.get_item_text(i))
	return out


func test_prepend_puts_newest_on_top() -> void:
	var list: ItemList = auto_free(ItemList.new()) as ItemList
	var first: Array[String] = ["a", "b"]
	ItemFeed.prepend(list, first, 10)
	var second: Array[String] = ["c"]
	ItemFeed.prepend(list, second, 10)
	assert_array(_texts(list)).is_equal(["c", "b", "a"])


func test_prepend_trims_oldest() -> void:
	var list: ItemList = auto_free(ItemList.new()) as ItemList
	var lines: Array[String] = ["a", "b", "c", "d"]
	ItemFeed.prepend(list, lines, 2)
	assert_array(_texts(list)).is_equal(["d", "c"])


func test_prepend_nothing_keeps_list() -> void:
	var list: ItemList = auto_free(ItemList.new()) as ItemList
	var lines: Array[String] = ["a"]
	ItemFeed.prepend(list, lines, 5)
	var none: Array[String] = []
	ItemFeed.prepend(list, none, 5)
	assert_array(_texts(list)).is_equal(["a"])
