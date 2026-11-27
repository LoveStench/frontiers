extends GdUnitTestSuite
## Unit tests for scripts/trade/market_rows.gd.


func _rows(world: int) -> Array[Dictionary]:
	return MarketRows.rows(
		world,
		TradeFixtures.economy(),
		TradeFixtures.player(),
		TradeFixtures.galaxy(),
		TradeFixtures.goods(),
	)


func test_rows_list_goods_sold_or_bought() -> void:
	var rows: Array[Dictionary] = _rows(0)
	assert_int(rows.size()).is_equal(2)
	assert_dict(rows[0]).contains_key_value("for_sale", 300)
	assert_dict(rows[1]).contains_key_value("will_buy", 300)
	assert_bool(rows[1]["short"]).is_true()
	assert_int(rows[1]["held"]).is_equal(50)


func test_rows_skip_goods_neither_sold_nor_bought() -> void:
	assert_array(_rows(1)).is_empty()


func test_rows_for_a_missing_world_are_empty() -> void:
	assert_array(_rows(9)).is_empty()


func test_rows_without_a_memory_are_first_visit() -> void:
	assert_str(_rows(0)[0]["change"]).is_equal("first visit")


func test_rows_compare_with_the_last_visit() -> void:
	var p: Dictionary = TradeFixtures.player()
	p["memory"].append(TradeFixtures.memory(0, 0, 3))
	var rows: Array[Dictionary] = MarketRows.rows(
		0,
		TradeFixtures.economy(),
		p,
		TradeFixtures.galaxy(),
		TradeFixtures.goods(),
	)
	assert_str(rows[0]["change"]).is_equal("▼ 5 (was 13)")


func test_best_elsewhere_for_a_good_on_sale_is_the_best_buyer() -> void:
	var text: String = MarketRows.best_elsewhere(
		0,
		true,
		0,
		TradeFixtures.player(),
		TradeFixtures.galaxy(),
	)
	assert_str(text).is_equal("Marmund ~15 · 4 d")


func test_best_elsewhere_for_a_good_bought_here_is_the_cheapest_seller() -> void:
	var text: String = MarketRows.best_elsewhere(
		1,
		false,
		0,
		TradeFixtures.player(),
		TradeFixtures.galaxy(),
	)
	assert_str(text).is_equal("sold at Marmund 5 · 4 d")


func test_best_elsewhere_with_nothing_remembered() -> void:
	var p: Dictionary = TradeFixtures.player()
	p["memory"] = []
	assert_str(MarketRows.best_elsewhere(0, true, 0, p, TradeFixtures.galaxy())).is_equal(
		"none remembered"
	)


func test_held_and_paid_for_goods_in_and_out_of_the_hold() -> void:
	var p: Dictionary = TradeFixtures.player()
	assert_int(MarketRows.held(1, p)).is_equal(50)
	assert_int(MarketRows.paid(1, p)).is_equal(20)
	assert_int(MarketRows.held(0, p)).is_equal(0)


func test_worlds_in_a_system() -> void:
	assert_array(MarketRows.worlds_in(0, TradeFixtures.galaxy())).is_equal([0, 1])
	assert_array(MarketRows.worlds_in(3, TradeFixtures.galaxy())).is_empty()
