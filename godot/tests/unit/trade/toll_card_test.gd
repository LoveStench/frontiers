extends GdUnitTestSuite
## Unit tests for scripts/trade/toll_card.gd and toll_format.gd.


static func _toll(changes: Dictionary = { }) -> Dictionary:
	var out: Dictionary = {
		"clan": "Red Talon",
		"temper": "privateers",
		"system": 1,
		"toll": 480,
		"value": 4800,
		"refusals": 0,
		"refusals_max": 3,
		"raid_pct": 60,
		"take_pct": 50,
		"in_cargo": false,
	}
	out.merge(changes, true)
	return out


func _make_card() -> TollCard:
	var card: TollCard = auto_free(load("res://scenes/trade/toll_card.tscn").instantiate()) as TollCard
	add_child(card)
	return card


func test_the_card_shows_only_while_there_is_a_demand() -> void:
	var card: TollCard = _make_card()
	assert_bool(card.visible).is_false()
	card.show_state(_toll(), TradeFixtures.galaxy())
	assert_bool(card.visible).is_true()
	card.show_state({ }, TradeFixtures.galaxy())
	assert_bool(card.visible).is_false()


func test_the_card_says_who_asks_for_what_and_where() -> void:
	var card: TollCard = _make_card()
	card.show_state(_toll(), TradeFixtures.galaxy())
	assert_str((card.get_node("%TollTitle") as Label).text).is_equal(
		"The Red Talon clan demands 480\u00a0cr"
	)
	var detail: String = (card.get_node("%TollDetail") as Label).text
	assert_str(detail).contains("Privateers, stopping you as you leave Marmund.")
	assert_str(detail).contains("worth about 4,800 cr")
	assert_str(detail).contains("60% chance of a raid that takes 50% of your cargo")
	assert_str((card.get_node("%TollPayButton") as Button).text).is_equal("Pay 480 cr")


func test_a_toll_beyond_your_means_is_taken_in_cargo() -> void:
	var card: TollCard = _make_card()
	card.show_state(_toll({ "in_cargo": true }), TradeFixtures.galaxy())
	assert_str((card.get_node("%TollPayButton") as Button).text).is_equal(
		"Pay about 10% of your cargo"
	)
	assert_str((card.get_node("%TollDetail") as Label).text).contains("take it in cargo")


func test_memory_counts_refusals() -> void:
	assert_str(TollFormat.memory(0, 3)).contains("never refused")
	assert_str(TollFormat.memory(1, 3)).contains("refused them once")
	assert_str(TollFormat.memory(2, 3)).contains("refused them 2 times")


func test_the_buttons_answer() -> void:
	var card: TollCard = _make_card()
	card.show_state(_toll(), TradeFixtures.galaxy())
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(card, false))
	(card.get_node("%TollPayButton") as Button).pressed.emit()
	await monitor.is_emitted("answered", [true])
	(card.get_node("%TollRefuseButton") as Button).pressed.emit()
	await monitor.is_emitted("answered", [false])
