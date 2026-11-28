extends GdUnitTestSuite
## Unit tests for scripts/trade/raid_format.gd.


func _raid() -> Dictionary:
	return TradeFixtures.raided_player()["last_raid"]


func test_title_names_the_system_left() -> void:
	assert_str(RaidFormat.title(_raid(), TradeFixtures.galaxy())) \
			.is_equal("Pirates raided you leaving Marmund")


func test_detail_says_what_was_taken_paid_and_remembered() -> void:
	var p: Dictionary = TradeFixtures.raided_player()
	assert_str(RaidFormat.detail(_raid(), TradeFixtures.goods(), TradeFixtures.galaxy(), p)) \
			.is_equal(
		"They took 120 Water and 8 Ore (you paid 2,560 cr for them). "
		+ "Your ship will remember pirates at Marmund for 90 days."
	)


func test_detail_without_memory_leaves_the_last_sentence_out() -> void:
	var p: Dictionary = TradeFixtures.raided_player()
	p["pirates_seen"] = []
	assert_str(RaidFormat.detail(_raid(), TradeFixtures.goods(), TradeFixtures.galaxy(), p)) \
			.is_equal("They took 120 Water and 8 Ore (you paid 2,560 cr for them).")


func test_taken_joins_one_two_and_three_lots() -> void:
	var goods: Array = TradeFixtures.goods()
	var one: Dictionary = { "taken": [{ "good": 0, "qty": 1500 }] }
	assert_str(RaidFormat.taken(one, goods, " and ")).is_equal("1,500 Water")
	assert_str(RaidFormat.taken(_raid(), goods, " and ")).is_equal("120 Water and 8 Ore")
	var three: Dictionary = {
		"taken": [{ "good": 0, "qty": 1 }, { "good": 1, "qty": 2 }, { "good": 0, "qty": 3 }]
	}
	assert_str(RaidFormat.taken(three, goods, " and ")).is_equal("1 Water, 2 Ore and 3 Water")


func test_traffic_line_has_day_and_hour() -> void:
	assert_str(RaidFormat.traffic_line(_raid(), TradeFixtures.goods(), TradeFixtures.galaxy())) \
			.is_equal("Day 1, 22:00  Pirates raided you leaving Marmund · took 120 Water, 8 Ore")


func test_seen_at_finds_the_system_or_nothing() -> void:
	var p: Dictionary = TradeFixtures.raided_player()
	assert_int(RaidFormat.seen_at(1, p)["until_day"]).is_equal(91)
	assert_dict(RaidFormat.seen_at(2, p)).is_empty()


func test_chip_counts_days_since_the_raid() -> void:
	var seen: Dictionary = { "system": 1, "raided_day": 1, "until_day": 91 }
	assert_str(RaidFormat.chip(seen, 1)).is_equal("pirates · raided you today")
	assert_str(RaidFormat.chip(seen, 3)).is_equal("pirates · raided you 2 d ago")


func test_info_says_how_long_ago_and_how_long_left() -> void:
	var seen: Dictionary = { "system": 1, "raided_day": 1, "until_day": 91 }
	assert_str(RaidFormat.info(seen, 3)).is_equal(
		"Pirates raided you leaving here 2 days ago. You will remember it for 88 more days."
	)
	assert_str(RaidFormat.info(seen, 90)).contains("for 1 more day.")
	assert_str(RaidFormat.info(seen, 2)).contains("1 day ago")
