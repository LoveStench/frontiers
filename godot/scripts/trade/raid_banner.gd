class_name RaidBanner
extends MarginContainer
## The raid notice under the trade screen's top bar (approved mock: raid
## notice canvas). Shows the player's last raid until dismissed or the next
## raid replaces it. Shows sim output only.

signal dismissed

## The hour of the raid last dismissed (-1: none).
var dismissed_hour: int = -1
var _shown_hour: int = -1

@onready var _title: Label = %RaidTitle
@onready var _detail: Label = %RaidDetail
@onready var _dismiss: Button = %RaidDismissButton


func _ready() -> void:
	_dismiss.pressed.connect(dismiss)
	visible = false


## Shows `player`'s last raid if it is newer than the one last dismissed.
func show_state(player: Dictionary, galaxy: Dictionary, goods: Array) -> void:
	var raid: Dictionary = player.get("last_raid", { })
	if raid.is_empty() or int(raid["hour"]) <= dismissed_hour:
		visible = false
		return
	_shown_hour = raid["hour"]
	_title.text = RaidFormat.title(raid, galaxy)
	_detail.text = RaidFormat.detail(raid, goods, galaxy, player)
	visible = true


## Hides the notice until the next raid.
func dismiss() -> void:
	dismissed_hour = maxi(dismissed_hour, _shown_hour)
	visible = false
	dismissed.emit()
