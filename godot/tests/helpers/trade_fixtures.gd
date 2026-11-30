class_name TradeFixtures
extends RefCounted
## Small hand-made SimBridge dictionaries for the trade UI tests: systems
## 0 - 1 - 2 in a line (10 h lanes) plus 3 off 2; worlds 0 and 1 at system
## 0, world 2 at system 1; goods Water (0) and Ore (1). The player is at
## system 0 with systems 0-2 charted.


static func goods() -> Array:
	return [{ "id": "water", "name": "Water" }, { "id": "ore", "name": "Ore" }]


static func galaxy() -> Dictionary:
	return {
		"systems": [
			{ "name": "Elsk", "pos": Vector2(0, 0), "region": 0 },
			{ "name": "Marmund", "pos": Vector2(100, 0), "region": 0 },
			{ "name": "Fenovane", "pos": Vector2(200, 0), "region": 0 },
			{ "name": "Dundor", "pos": Vector2(300, 0), "region": -1 },
		],
		"lanes": [
			{ "a": 0, "b": 1, "hours": 10 },
			{ "a": 1, "b": 2, "hours": 10 },
			{ "a": 2, "b": 3, "hours": 14 },
		],
		"worlds": [
			{ "system": 0, "name": "Elsk Prime", "kind": "agricultural" },
			{ "system": 0, "name": "Elsk Station", "kind": "hub" },
			{ "system": 1, "name": "Marmund II", "kind": "industrial" },
		],
	}


## World 0 sells 300 water (stock 1300, keeps 1000) and buys ore (wants
## 500, has 200, short).
static func economy() -> Dictionary:
	return {
		"markets": [
			{
				"stock": PackedInt64Array([1300, 200]),
				"target": PackedInt64Array([1000, 500]),
				"prices": PackedInt64Array([8, 40]),
				"short": 0b10,
			},
			{
				"stock": PackedInt64Array([0, 0]),
				"target": PackedInt64Array([0, 0]),
				"prices": PackedInt64Array([2, 3]),
				"short": 0,
			},
			{
				"stock": PackedInt64Array([500, 900]),
				"target": PackedInt64Array([800, 0]),
				"prices": PackedInt64Array([13, 5]),
				"short": 0,
			},
		],
		"traders": [],
	}


## Docked at system 0 holding 50 ore (paid 20); remembers world 2 (seen 4
## days ago: buys water at 13, ~15 on arrival; had 900 ore spare at 5).
## The fixture player just raided leaving Marmund (system 1) on day 1 at
## 22:00: 120 Water and 8 Ore taken, 2,560 cr paid; remembered to day 91.
static func raided_player() -> Dictionary:
	var p: Dictionary = player()
	p["last_raid"] = {
		"hour": 46,
		"system": 1,
		"taken": [{ "good": 0, "qty": 120 }, { "good": 1, "qty": 8 }],
		"paid": 2560,
	}
	p["pirates_seen"] = [{ "system": 1, "raided_day": 1, "until_day": 91 }]
	return p


static func player() -> Dictionary:
	return {
		"trader": 7,
		"credits": 24310,
		"capacity": 400,
		"held": 50,
		"hold": [{ "good": 1, "qty": 50, "paid": 20 }],
		"docked": 0,
		"docked_world": 0,
		"land": -1,
		"flight_hours": 1,
		"from": 0,
		"to": 0,
		"depart": 0,
		"arrive": 0,
		"rest": PackedInt64Array(),
		"hours_to": PackedInt64Array([0, 10, 20, 34]),
		"charted": PackedInt64Array([1, 1, 1, 0]),
		"memory": [memory(2, 1, 4)],
		"traffic": [
			{
				"hour": 22,
				"trader": 117,
				"world": 0,
				"good": 0,
				"qty": 1500,
				"sold": true,
				"price_before": 13,
				"price_after": 10,
			},
		],
	}


## Flying from Elsk Prime (world 0) to Elsk Station (world 1).
static func flying() -> Dictionary:
	var p: Dictionary = travelling()
	p["to"] = 0
	p["land"] = 1
	p["arrive"] = 101
	p["rest"] = PackedInt64Array()
	return p


static func memory(world: int, system: int, age_days: int) -> Dictionary:
	return {
		"world": world,
		"system": system,
		"day": 0,
		"age_days": age_days,
		"trust_pct": 92,
		"prices": PackedInt64Array([13, 5]),
		"estimate": PackedInt64Array([15, 5]),
		"buys": 0b01,
		"spare": PackedInt64Array([0, 900]),
	}


## The player under way from 0 to 1 (hours 100 to 110), then on to 2.
static func travelling() -> Dictionary:
	var p: Dictionary = player()
	p["docked"] = -1
	p["docked_world"] = -1
	p["from"] = 0
	p["to"] = 1
	p["depart"] = 100
	p["arrive"] = 110
	p["rest"] = PackedInt64Array([2])
	p["traffic"] = []
	return p
