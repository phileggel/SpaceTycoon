class_name TestCase
extends Node
## What a test extends: a node in the tree, and its assertions.

const PATIENCE_MS: int = 5000

var failed: Callable


func equal(got: Variant, expected: Variant, what: String) -> void:
	if got != expected:
		failed.call("%s: expected %s, got %s" % [what, expected, got])


## Waits, frame by frame, until `reached` answers true.
func until(reached: Callable, what: String) -> void:
	var deadline: int = Time.get_ticks_msec() + PATIENCE_MS
	while not reached.call():
		if Time.get_ticks_msec() > deadline:
			failed.call("never happened: %s" % what)
			return
		await get_tree().process_frame
