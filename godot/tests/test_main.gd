extends TestCase
## The first screen, played as a player plays it.


func _main() -> Main:
	var scene: PackedScene = load("res://main.tscn")
	var main: Main = scene.instantiate()
	add_child(main)
	return main


func _button(main: Main, speed: String) -> Button:
	return main.get_node("Bar/Speeds/" + speed)


func test_a_new_game_is_shown_paused() -> void:
	var main: Main = _main()
	var credits: Label = main.get_node("%Credits")
	var tick: Label = main.get_node("%Tick")
	equal(credits.text, "Credits 570000", "the money")
	equal(tick.text, "Tick 0", "the time")
	equal(main.get_node("Bar/Speeds").get_child_count(), 4, "the speeds offered")
	equal(_button(main, "pause").button_pressed, true, "pause is the speed shown")


func test_a_speed_clicked_moves_the_time() -> void:
	var main: Main = _main()
	var tick: Label = main.get_node("%Tick")
	_button(main, "fast").pressed.emit()
	equal(_button(main, "fast").button_pressed, true, "the speed clicked is shown")
	equal(_button(main, "pause").button_pressed, false, "the one before is not")
	await until(func() -> bool: return tick.text != "Tick 0", "the time moves")


## A refused change leaves the speed that runs shown, whatever the player clicked.
func test_a_refused_speed_leaves_the_running_one_shown() -> void:
	var main: Main = _main()
	_button(main, "fast").button_pressed = true
	main._show_cadence({"value": null, "refusal": {"code": "UnknownError"}})
	equal(_button(main, "fast").button_pressed, false, "the speed refused")
	equal(_button(main, "pause").button_pressed, true, "the speed that runs")
