extends "res://scripts/theme_checks.gd"
## Check of the Economy window (docs/modules/economy.md, "Window") in the real game. Prints ECONOMY OK or ECONOMY FAIL.
##   godot --headless --path frontend -s res://scripts/economy_checks.gd
##
## With a package without the tables of the model, or with UPSTREAM_ECONOMY=off, the model is off: no entry, no window, nothing in
## a save, and only the first case gives a note. With UPSTREAM_ECONOMY_CHECK=on and a
## game that runs the model (frontend/tools/economy_fixture.py) the window opens from the first season on; every tab fills
## from the extension; sorting, folding, search, map and build panel work; its figures agree with each other; nothing is
## read twice in a season; opening everything leaves the campaign bit for bit as it was; and the design rules of
## theme_checks.gd hold in every state. The cases are in economy_window_checks.gd.

const Cases := preload("res://scripts/economy_window_checks.gd")


func _run() -> void:
	for f in Style.all_fonts():
		_fonts[_font_key(f)] = true
	var cases := Cases.new()
	await cases.run(self)
	await cases.finish()
