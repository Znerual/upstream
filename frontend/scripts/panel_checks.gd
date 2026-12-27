extends RefCounted
## The panels of the map layers and the windows behave the same (panel_parts.gd, escape.gd); economy_window_checks.gd runs the cases in the
## game of the economy fixture, in English and in German.

const Economy := preload("res://scripts/economy.gd")
const Parts := preload("res://scripts/panel_parts.gd")

var cases  # economy_window_checks.gd
var main: Node


func _check(ok: bool, what: String) -> void:
	cases._check(ok, what)


func run(p_cases) -> void:
	cases = p_cases
	main = cases.main
	_order()
	_empty()
	await _windows()
	await _layers()


func _order() -> void:
	var names: Array = main.views._overlays.map(func(o): return o["name"])
	var wanted: Array = main.views.OVERLAYS.filter(func(n): return n in names)
	_check(names == wanted, "panels: the layers over the map stand as %s" % [names])


## Escape as the player presses it.
func _press() -> void:
	var event := InputEventKey.new()
	event.keycode = KEY_ESCAPE
	event.pressed = true
	main.get_viewport().push_input(event)
	await main.get_tree().process_frame


## Closes all that the cases before left open.
func _empty() -> void:
	var left := 20
	while left > 0 and main.get_children().any(func(c): return c.get_script() == preload("res://scripts/escape.gd") and c.close_top()):
		left -= 1
	_check(left > 0, "panels: Escape finds something open without end")


func _windows() -> void:
	var opened := {
		"Save": [func(): main.saves.open("save"), func(): return main.saves.is_open()],
		"Run": [func(): main.run_panel.open(), func(): return main.run_panel.is_open()],
		"Introduction": [func(): main.intro.open(), func(): return main.intro.is_open()],
		"Water balance": [func(): main.balance.open(), func(): return main.balance.is_open()],
		"Climate": [func(): main.climate_panel.open(), func(): return main.climate_panel._open],
		"About": [func(): main.hud.toggle_about(), func(): return main.hud._about.visible],
		"Economy": [func(): main.action_panels.open_window("economy"), func(): return main.action_panels._open_window != ""],
		"Budget": [func(): main.action_panels.open_window("budget"), func(): return main.action_panels._open_window != ""],
	}
	# A layer below a window stays until the window is closed.
	main.transport.set_enabled(true)
	for name in opened:
		opened[name][0].call()
		await main.get_tree().process_frame
		_check(opened[name][1].call(), "panels: the window %s does not open" % name)
		await _press()
		_check(not opened[name][1].call(), "panels: Escape leaves the window %s open" % name)
		_check(main.transport.enabled, "panels: Escape closes the window %s and a layer" % name)
	await _press()
	_check(not main.transport.enabled, "panels: Escape leaves the layer Transport on")


func _layers() -> void:
	main.transport.set_enabled(true)
	_ends_with_hide(main.transport._panel, "Transport")
	main.transport.set_enabled(false)
	for key in Economy.MAPS:
		if main.economy._largest(key) > 0.0:
			main.economy.show_map(key)
			_ends_with_hide(main.economy._chip, "map " + key)
			await _press()
			_check(main.economy.map_shows == "" and not main.views.finding, "panels: Escape leaves the map %s" % key)
	if main.weather.start(false):
		_check(main.weather._hide.visible and not main.weather._skip.visible, "panels: a replay leads to a report")
		await _press()
		_check(not main.weather.playing, "panels: Escape does not end the replay")


## The last button of a panel is "Hide", and it names the key.
func _ends_with_hide(panel: Control, name: String) -> void:
	var buttons := panel.find_children("*", "Button", true, false).filter(func(b): return not b.is_queued_for_deletion())
	_check(not buttons.is_empty() and buttons[-1].text == Parts.HIDE and buttons[-1].tooltip_text == Parts.HIDE_TIP, "panels: %s does not end with Hide" % name)
