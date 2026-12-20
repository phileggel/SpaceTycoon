class_name Main
extends Control
## The first screen: the running game's money and time, and its speed control. It stands
## for the bridge until the real screens come.

const ICONS: Dictionary[String, Texture2D] = {
	"pause": preload("res://icons/speed-pause.svg"),
	"slow": preload("res://icons/speed-slow.svg"),
	"medium": preload("res://icons/speed-medium.svg"),
	"fast": preload("res://icons/speed-fast.svg"),
}

@onready var _game: Game = %Game
@onready var _credits: Label = %Credits
@onready var _tick: Label = %Tick
@onready var _speeds: HBoxContainer = %Speeds


## The speed the game runs at, by the last answer.
var _running: String = ""
var _speed_group: ButtonGroup = ButtonGroup.new()


func _ready() -> void:
	_game.world_updated.connect(_show_world)
	var world: Dictionary = Answer.value(_game.get_world_snapshot())
	_show_world(world)
	# No build is open when a screen starts: saying so answers the speed (SHB-068).
	_show_cadence(_game.end_build())
	if not world.is_empty():
		# What `godot.py start` waits for, in the package CI builds.
		print("the first screen shows the world")


func _show_world(world: Dictionary) -> void:
	if world.is_empty():
		return
	_credits.text = "Credits %d" % world["credits"]
	_tick.text = "Tick %d" % world["tick"]


## Shows the speeds the game offers and the one it runs at (ENG-033, ENG-035).
func _show_cadence(answer: Dictionary) -> void:
	var cadence: Dictionary = Answer.value(answer)
	if not cadence.is_empty():
		_running = cadence["speed"]
		for speed: String in cadence["speeds"]:
			_speed_button(speed)
	# A refused change leaves the speed that runs shown.
	for button: Node in _speeds.get_children():
		(button as Button).set_pressed_no_signal(button.name == _running)


func _speed_button(speed: String) -> Button:
	var known: Button = _speeds.get_node_or_null(speed)
	if known != null:
		return known
	var button: Button = Button.new()
	button.name = speed
	button.icon = ICONS[speed]
	button.tooltip_text = speed
	button.toggle_mode = true
	button.button_group = _speed_group
	button.pressed.connect(func() -> void: _show_cadence(_game.set_sim_speed(speed)))
	_speeds.add_child(button)
	return button
