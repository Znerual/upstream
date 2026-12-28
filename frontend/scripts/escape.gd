extends Node
## The Escape key closes what lies on top, one thing with every press (docs/ui-design.md, "Panels of the map layers"): a window, then the
## build tool, the summary of the season, and the panel of a layer over the map. An enlarged chart lies above them all and closes itself
## (chart.gd). The docks stay.

var main  # main.gd


func _init(p_main) -> void:
	main = p_main


func _unhandled_key_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE and close_top():
		get_viewport().set_input_as_handled()


## Closes the topmost window or panel; false when none is open.
func close_top() -> bool:
	for window in [main.saves, main.intro, main.run_panel, main.news, main.balance]:
		if window != null and window.is_open():
			window.close()
			return true
	if main.hud._about.visible:
		main.hud.toggle_about()
		return true
	if main.climate_panel != null and main.climate_panel._open:
		main.climate_panel.toggle_off()
		return true
	if main.action_panels != null and main.action_panels._open_window != "":
		main.action_panels._close_window()
		return true
	if main.actions != null and main.actions.tool != "":
		main.actions.select_tool("")
		return true
	if main.hud.summary_visible():
		main.hud.dismiss_summary()
		return true
	if main.weather != null and main.weather.playing:
		main.weather._finish()
		return true
	for layer in [main.danger, main.transport]:
		if layer != null and layer.enabled:
			layer.set_enabled(false)
			return true
	if main.economy != null and main.economy.map_shows != "":
		main.economy.clear_map()
		return true
	var energy = main.action_panels.energy_panel if main.action_panels != null else null
	if energy != null and energy.regions.map_on:
		energy.regions.clear_map()
		return true
	return false
