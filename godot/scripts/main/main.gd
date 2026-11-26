class_name Main
extends Control
## Root of the Stage 0 spike scene: shows a value computed by the Rust sim.

signal spike_value_shown(value: int)

@export var label_prefix: String = "Sim says: "

@onready var _bridge: SimBridge = $SimBridge
@onready var _value_label: Label = %ValueLabel


func _ready() -> void:
	show_spike_value()


## Reads the spike value from the bridge and shows it in the label.
func show_spike_value() -> void:
	var value: int = _bridge.spike_value()
	_value_label.text = label_prefix + str(value)
	# The export smoke test runs with --verbose and looks for this line.
	print_verbose("Main: spike value %d" % value)
	spike_value_shown.emit(value)
