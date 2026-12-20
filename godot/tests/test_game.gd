extends TestCase
## The `Game` node, as GDScript uses it.


func _game() -> Game:
	var game: Game = Game.new()
	add_child(game)
	return game


## Every value comes as Godot's own type: a whole number stays whole.
func test_the_world_comes_in_godot_types() -> void:
	var world: Dictionary = Answer.value(_game().get_world_snapshot())
	equal(typeof(world["tick"]), TYPE_INT, "the tick's type")
	equal(typeof(world["in_debt"]), TYPE_BOOL, "the debt's type")
	var ships: Array = world["ships"]
	equal(ships.size(), 1, "the ships of a new game")
	var ship: Dictionary = ships[0]
	equal(ship["name"], "Ship 1", "the ship's name")
	equal(ship["line_id"], null, "the line of an idle ship")


func test_a_preview_keeps_its_fractions() -> void:
	var preview: Dictionary = Answer.value(
		_game().preview_build("chemical-mk1", "passenger-1")
	)
	equal(typeof(preview["speed"]), TYPE_FLOAT, "the speed's type")


func test_every_intent_reaches_the_game() -> void:
	var game: Game = _game()
	var line: String = "earth-station-shuttle"
	equal(Answer.refusal(game.assign_ship_to_line("ship1", line)), "", "assign")
	equal(Answer.refusal(game.unassign_ship("ship1")), "", "unassign")
	equal(Answer.refusal(game.scrap_ship("ship1")), "", "scrap")
	equal(Answer.refusal(game.build_ship("chemical-mk1", "passenger-1")), "", "build")
	equal(Answer.value(game.begin_build())["speed"], "pause", "the speed in a build")
	equal(Answer.value(game.end_build())["speed"], "pause", "the speed after it")


func test_a_refusal_says_its_code() -> void:
	equal(Answer.refusal(_game().scrap_ship("ghost")), "ShipNotFound", "the refusal")


func test_a_game_is_saved_and_loaded() -> void:
	var game: Game = _game()
	equal(Answer.value(game.save_game())["can_load"], true, "a load after a save")
	equal(Answer.value(game.get_save_slot())["can_load"], true, "the slot")
	equal(Answer.value(game.load_game())["speed"], "pause", "the speed of a loaded game")


## An accepted intent brings its world by the signal, by the next frames.
func test_an_intent_is_followed_by_its_world() -> void:
	var game: Game = _game()
	var worlds: Array[Dictionary] = []
	game.world_updated.connect(func(world: Dictionary) -> void: worlds.append(world))
	game.scrap_ship("ship1")
	await until(func() -> bool: return not worlds.is_empty(), "the world is published")
	equal(worlds[0]["ships"], [], "the ships once the only one is scrapped")
