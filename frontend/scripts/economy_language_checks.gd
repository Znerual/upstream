extends "res://scripts/language_checks.gd"
## The cases of economy_checks.gd in German: every text of the Economy window is translated in full and fits its place
## (docs/modules/language.md). Prints ECONOMY OK or ECONOMY FAIL.
##   godot --headless --path frontend -s res://scripts/economy_language_checks.gd

const Cases := preload("res://scripts/economy_window_checks.gd")


func _run() -> void:
	var cases := Cases.new()
	await cases.run(self)
	for miss in _misses:
		failures.append("%s: not translated: %s" % [_misses[miss], miss])
	await cases.finish()
