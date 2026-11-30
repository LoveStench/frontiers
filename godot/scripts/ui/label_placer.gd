class_name LabelPlacer
extends RefCounted
## Picks where map labels go so they do not cover each other or the dots
## they name. Positions are text baselines relative to the dot, so a caller
## can keep them until the zoom changes.

## Gap in pixels between a dot's centre and its label.
const GAP_X: float = 9.0
const GAP_Y: float = 5.0


## A baseline offset for each label: `anchors` are the dots (pixels),
## `sizes` the label sizes, `dot` the radius to keep clear around every dot
## and `taken` rectangles already in use. A label with no free place takes the
## first candidate.
static func place(
	anchors: Array[Vector2],
	sizes: Array[Vector2],
	dot: float,
	taken: Array[Rect2],
) -> Array[Vector2]:
	var used: Array[Rect2] = taken.duplicate()
	for at: Vector2 in anchors:
		used.append(Rect2(at - Vector2(dot, dot), Vector2(dot, dot) * 2.0))
	var out: Array[Vector2] = []
	for i: int in anchors.size():
		var options: Array[Vector2] = _candidates(sizes[i])
		var pick: Vector2 = options[0]
		for option: Vector2 in options:
			if _is_free(_rect(anchors[i] + option, sizes[i]), used):
				pick = option
				break
		used.append(_rect(anchors[i] + pick, sizes[i]))
		out.append(pick)
	return out


## Right above, right below, left above, left below, above, below.
static func _candidates(size: Vector2) -> Array[Vector2]:
	var left: float = -GAP_X - size.x
	var low: float = GAP_Y + size.y
	return [
		Vector2(GAP_X, -GAP_Y),
		Vector2(GAP_X, low),
		Vector2(left, -GAP_Y),
		Vector2(left, low),
		Vector2(-size.x / 2.0, -GAP_Y - 8.0),
		Vector2(-size.x / 2.0, low + 8.0),
	]


## The rectangle a label covers when its baseline starts at `baseline`.
static func _rect(baseline: Vector2, size: Vector2) -> Rect2:
	return Rect2(baseline - Vector2(0.0, size.y * 0.8), size)


static func _is_free(rect: Rect2, used: Array[Rect2]) -> bool:
	for other: Rect2 in used:
		if rect.intersects(other):
			return false
	return true
