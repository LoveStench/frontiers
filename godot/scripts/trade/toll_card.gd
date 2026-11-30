class_name TollCard
extends PanelContainer
## The toll demand (approved mock: card on the right). Shown while the sim
## waits for the player's answer, with time stopped; asks for the answer
## through signals. Shows sim output only.

signal answered(pay: bool)

@onready var _title: Label = %TollTitle
@onready var _detail: Label = %TollDetail
@onready var _pay: Button = %TollPayButton
@onready var _refuse: Button = %TollRefuseButton


func _ready() -> void:
	visible = false
	_pay.pressed.connect(answered.emit.bind(true))
	_refuse.pressed.connect(answered.emit.bind(false))


## Shows `toll` (SimBridge.toll_demand), or hides the card if there is none.
func show_state(toll: Dictionary, galaxy: Dictionary) -> void:
	visible = not toll.is_empty()
	if not visible:
		return
	_title.text = TollFormat.title(toll)
	_detail.text = "\n".join(TollFormat.lines(toll, galaxy))
	_pay.text = TollFormat.pay_text(toll)
