class_name Answer
## Reads what the game answers: `{ "value": ..., "refusal": ... }`, one of the two null
## (docs/contracts/engine-contract.md).


## The value of an accepted request, empty when it was refused or has none to give.
static func value(answer: Dictionary) -> Dictionary:
	var held: Variant = answer.get("value")
	if held is Dictionary:
		return held
	return {}


## The code of the refusal, empty when the request was accepted.
static func refusal(answer: Dictionary) -> String:
	var held: Variant = answer.get("refusal")
	if held is Dictionary:
		var refused: Dictionary = held
		return refused.get("code", "")
	return ""
