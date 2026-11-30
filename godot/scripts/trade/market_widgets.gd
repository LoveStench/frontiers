class_name MarketWidgets
extends RefCounted
## Node upkeep for MarketView: world tab buttons and the goods grid. Rows are
## pooled and only their text changes, so a fast-forwarding market does not
## rebuild nodes every frame.

const HEADERS: Array[String] = [
	"Good",
	"For sale",
	"Will buy",
	"Price",
	"Since last visit",
	"Best you remember",
	"In hold",
]


## One toggle button per world in `worlds`. `shown` is [the chosen world
## (pressed), the planet you are at (marked "here")].
static func sync_world_tabs(
	box: Container,
	worlds: Array[int],
	shown: Array[int],
	galaxy: Dictionary,
	on_pick: Callable,
) -> void:
	while box.get_child_count() < worlds.size():
		var b: Button = Button.new()
		b.toggle_mode = true
		box.add_child(b)
	for i: int in box.get_child_count():
		var b: Button = box.get_child(i) as Button
		b.visible = i < worlds.size()
		if not b.visible:
			continue
		var w: int = worlds[i]
		var kind: String = galaxy["worlds"][w].get("kind", "")
		var mark: String = " · here" if w == shown[1] else ""
		b.text = "%s · %s%s" % [TradeFormat.world_name(w, galaxy), kind, mark]
		b.button_pressed = w == shown[0]
		for c: Dictionary in b.pressed.get_connections():
			b.pressed.disconnect(c["callable"])
		b.pressed.connect(on_pick.bind(w))


## Makes the grid hold exactly `rows` rows of `columns` cells (a Button
## first, then Labels); returns the cells by row.
static func sync_grid(grid: GridContainer, cells: Array, rows: int, columns: int) -> Array:
	while cells.size() < rows:
		var row: Array = []
		for c: int in columns:
			var node: Control = _cell(c == 0)
			grid.add_child(node)
			row.append(node)
		cells.append(row)
	for r: int in cells.size():
		for node: Control in cells[r]:
			node.visible = r < rows
	for r: int in range(1, mini(rows, cells.size())):
		var name_button: Button = cells[r][0] as Button
		for c: Dictionary in name_button.pressed.get_connections():
			name_button.pressed.disconnect(c["callable"])
	return cells


static func _cell(is_button: bool) -> Control:
	if is_button:
		var b: Button = Button.new()
		b.flat = true
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.custom_minimum_size = Vector2(170, 0)
		return b
	var l: Label = Label.new()
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return l


static func fill_header(row: Array) -> void:
	for c: int in row.size():
		_set_text(row[c], HEADERS[c], MarketView.MUTED_COLOUR)
	(row[0] as Button).disabled = true


## Fills one good's row; `chosen` highlights it; pressing the name calls
## `on_pick(good)`.
static func fill_row(row: Array, data: Dictionary, chosen: bool, on_pick: Callable) -> void:
	var name_button: Button = row[0] as Button
	name_button.disabled = false
	name_button.text = ("▶ " if chosen else "") + data["name"] + (
		" · short" if data["short"] else ""
	)
	name_button.pressed.connect(on_pick.bind(data["good"]))
	var normal: Color = MarketView.SHORT_COLOUR if data["short"] else Color.WHITE
	_set_text(
		row[1],
		TradeFormat.thousands(data["for_sale"]) if data["for_sale"] > 0 else "–",
		normal,
	)
	_set_text(row[2], TradeFormat.thousands(data["will_buy"]) if data["buys"] else "–", normal)
	_set_text(row[3], str(data["price"]), normal)
	_set_text(row[4], data["change"], _change_colour(data["change"]))
	_set_text(row[5], data["best"], MarketView.MUTED_COLOUR)
	_set_text(row[6], str(data["held"]) if data["held"] > 0 else "–", normal)


static func _change_colour(text: String) -> Color:
	if text.begins_with("▲"):
		return MarketView.RISING_COLOUR
	if text.begins_with("▼"):
		return MarketView.FALLING_COLOUR
	return MarketView.MUTED_COLOUR


static func _set_text(node: Control, text: String, colour: Color) -> void:
	var b: Button = node as Button
	if b != null:
		b.text = text
		b.add_theme_color_override("font_color", colour)
		return
	var l: Label = node as Label
	l.text = text
	l.add_theme_color_override("font_color", colour)
