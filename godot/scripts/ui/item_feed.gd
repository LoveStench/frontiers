class_name ItemFeed
extends RefCounted
## Newest-first feeds in an ItemList, updated in place (no full rebuild).


## Puts `lines` (oldest first) at the top of `list`, newest on top, and trims
## the list to `max_items`.
static func prepend(list: ItemList, lines: Array[String], max_items: int) -> void:
	for line: String in lines:
		list.add_item(line)
		list.move_item(list.item_count - 1, 0)
	while list.item_count > max_items:
		list.remove_item(list.item_count - 1)
