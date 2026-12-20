extends SceneTree
## Runs the checks of the project without a window, for `scripts/godot.py`: with
## `-- types`, loads every script, which fails on a missing type; with no argument, runs
## the tests too. Exits 1 when something failed. The tests save: run them by
## `just test-godot`, which points the user's data folder at a temporary one.

const TESTS: Array[String] = ["res://tests/test_game.gd", "res://tests/test_main.gd"]

var _failures: int = 0


func _initialize() -> void:
	# The tree takes nodes in, and makes them ready, from its first frame on.
	await process_frame
	_load_scripts("res://")
	if _failures == 0 and not OS.get_cmdline_user_args().has("types"):
		for path: String in TESTS:
			await _run(path)
	print("%d failure(s)" % _failures)
	quit(mini(_failures, 1))


func _load_scripts(folder: String) -> void:
	for file: String in DirAccess.get_files_at(folder):
		if file.ends_with(".gd"):
			var script: GDScript = load(folder.path_join(file))
			if script == null or not script.can_instantiate():
				fail("%s does not load" % folder.path_join(file))
	for inside: String in DirAccess.get_directories_at(folder):
		if not inside.begins_with("."):
			_load_scripts(folder.path_join(inside))


## Calls every `test_` function of a script, each on an instance of its own.
func _run(path: String) -> void:
	var script: GDScript = load(path)
	for method: Dictionary in script.get_script_method_list():
		var title: String = method["name"]
		if not title.begins_with("test_"):
			continue
		var test: TestCase = script.new()
		test.failed = fail
		root.add_child(test)
		var before: int = _failures
		await test.call(title)
		test.free()
		print("%s %s" % ["ok  " if _failures == before else "FAIL", title])


func fail(what: String) -> void:
	_failures += 1
	printerr("FAILED: ", what)
