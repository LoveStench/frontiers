extends GdUnitTestSuite
## Unit tests for scripts/trade/raid_banner.gd, with fixture data (no sim).


func _make_banner() -> RaidBanner:
	var banner: RaidBanner = auto_free(load("res://scenes/trade/raid_banner.tscn").instantiate()) as RaidBanner
	add_child(banner)
	return banner


func _show(banner: RaidBanner, player: Dictionary) -> void:
	banner.show_state(player, TradeFixtures.galaxy(), TradeFixtures.goods())


func test_hidden_when_never_raided() -> void:
	var banner: RaidBanner = _make_banner()
	_show(banner, TradeFixtures.player())
	assert_bool(banner.visible).is_false()


func test_shows_the_last_raid() -> void:
	var banner: RaidBanner = _make_banner()
	_show(banner, TradeFixtures.raided_player())
	assert_bool(banner.visible).is_true()
	assert_str((banner.get_node("%RaidTitle") as Label).text) \
			.is_equal("Pirates raided you leaving Marmund")
	assert_str((banner.get_node("%RaidDetail") as Label).text).contains("120 Water and 8 Ore")


func test_dismiss_hides_it_until_a_newer_raid() -> void:
	var banner: RaidBanner = _make_banner()
	var p: Dictionary = TradeFixtures.raided_player()
	_show(banner, p)
	(banner.get_node("%RaidDismissButton") as Button).pressed.emit()
	assert_bool(banner.visible).is_false()
	_show(banner, p)
	assert_bool(banner.visible).is_false()
	p["last_raid"]["hour"] = 70
	_show(banner, p)
	assert_bool(banner.visible).is_true()


func test_dismiss_emits_dismissed() -> void:
	var banner: RaidBanner = _make_banner()
	_show(banner, TradeFixtures.raided_player())
	var monitor: GdUnitSignalAssert = assert_signal(monitor_signals(banner))
	banner.dismiss()
	await monitor.is_emitted("dismissed")
