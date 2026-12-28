extends "res://scripts/economy_checks.gd"
## Check of the recorded tickets in the tab "Travel this season" and of their page Why, with the design rules of
## theme_checks.gd in every state. Prints ECONOMY OK or ECONOMY FAIL. The cases are in ticket_history_window_checks.gd.
##   godot --headless --path frontend -s res://scripts/ticket_history_checks.gd

const TicketCases := preload("res://scripts/ticket_history_window_checks.gd")


func _run() -> void:
	for f in Style.all_fonts():
		_fonts[_font_key(f)] = true
	var cases := TicketCases.new()
	await cases.run(self)
	await cases.finish()
