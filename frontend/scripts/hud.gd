extends CanvasLayer
## Heads-up display: season header, "Next season" button, state and season panels and
## two runoff charts. Reads everything from the Rust extension (`UpstreamSim`,
## `UpstreamTerrain`); it holds no hydrology.

signal next_season_pressed

const SNOW_MAX_MM := 300.0
const PANEL_BG := Color(0.10, 0.13, 0.18, 0.80)
const TEXT := Color(0.92, 0.94, 0.97)
const DIM_TEXT := Color(0.66, 0.72, 0.80)
const SIM_COLOR := Color(0.36, 0.67, 1.0)
const OBS_COLOR := Color(1.0, 0.66, 0.25)

var sim
var terrain
var history: Array[Dictionary] = []

var _title: Label
var _subtitle: Label
var _button: Button
var _footer: Label
var _snow_value: Label
var _snow_bar: ProgressBar
var _soil_value: Label
var _soil_bar: ProgressBar
var _rain_value: Label
var _rain_detail: Label
var _et_value: Label
var _runoff_sim_value: Label
var _runoff_obs_value: Label
var _runoff_sim_bar: ProgressBar
var _runoff_obs_bar: ProgressBar
var _band_rows: Array[Dictionary] = []
var _daily_chart: LineChart
var _history_chart: LineChart


## Line chart of one or more series; NaN values break the line.
class LineChart:
	extends Control

	var heading := ""
	var series: Array[Dictionary] = []  # {values: PackedFloat32Array, color: Color}

	func _init() -> void:
		custom_minimum_size = Vector2(380, 120)

	func _draw() -> void:
		var font := ThemeDB.fallback_font
		draw_string(font, Vector2(4, 13), heading, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color(0.66, 0.72, 0.80))
		var area := Rect2(Vector2(34, 22), size - Vector2(42, 30))
		draw_rect(area, Color(1, 1, 1, 0.05))
		var top := 0.5
		var count := 0
		for s in series:
			for v in s["values"]:
				if not is_nan(v):
					top = maxf(top, v)
			count = maxi(count, s["values"].size())
		top = ceilf(top)
		draw_string(font, Vector2(4, area.position.y + 10), "%d" % top, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Color(0.66, 0.72, 0.80))
		draw_string(font, Vector2(4, area.end.y), "0", HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Color(0.66, 0.72, 0.80))
		if count < 2:
			return
		for s in series:
			var run := PackedVector2Array()
			var values: PackedFloat32Array = s["values"]
			for i in values.size():
				if is_nan(values[i]):
					if run.size() >= 2:
						draw_polyline(run, s["color"], 2.0, true)
					run = PackedVector2Array()
					continue
				var x := area.position.x + area.size.x * i / float(count - 1)
				var y := area.end.y - area.size.y * clampf(values[i] / top, 0.0, 1.0)
				run.append(Vector2(x, y))
			if run.size() >= 2:
				draw_polyline(run, s["color"], 2.0, true)


func setup(p_sim, p_terrain) -> void:
	sim = p_sim
	terrain = p_terrain
	_build()


func _panel(anchor_preset: int, offset: Vector2, min_size: Vector2) -> VBoxContainer:
	var panel := PanelContainer.new()
	var style := StyleBoxFlat.new()
	style.bg_color = PANEL_BG
	style.set_corner_radius_all(8)
	style.set_content_margin_all(12)
	panel.add_theme_stylebox_override("panel", style)
	add_child(panel)
	panel.set_anchors_preset(anchor_preset)
	# Grow away from the anchored corner so panels stay on screen at any content size.
	var right := anchor_preset in [Control.PRESET_TOP_RIGHT, Control.PRESET_BOTTOM_RIGHT]
	var bottom := anchor_preset in [Control.PRESET_BOTTOM_LEFT, Control.PRESET_BOTTOM_RIGHT]
	panel.grow_horizontal = Control.GROW_DIRECTION_BEGIN if right else Control.GROW_DIRECTION_END
	panel.grow_vertical = Control.GROW_DIRECTION_BEGIN if bottom else Control.GROW_DIRECTION_END
	panel.offset_left = offset.x
	panel.offset_right = offset.x
	panel.offset_top = offset.y
	panel.offset_bottom = offset.y
	panel.custom_minimum_size = min_size
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 6)
	panel.add_child(box)
	return box


func _label(parent: Control, text: String, font_size := 14, color := TEXT) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	parent.add_child(label)
	return label


func _bar(parent: Control, max_value: float, color: Color) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.max_value = max_value
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0, 8)
	var fill := StyleBoxFlat.new()
	fill.bg_color = color
	fill.set_corner_radius_all(4)
	var back := StyleBoxFlat.new()
	back.bg_color = Color(1, 1, 1, 0.10)
	back.set_corner_radius_all(4)
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", back)
	parent.add_child(bar)
	return bar


## Adds a titled value with an optional bar. Returns [value label, bar or null].
func _stat(parent: Control, title: String, color: Color, bar_max := 0.0) -> Array:
	var row := HBoxContainer.new()
	parent.add_child(row)
	var name_label := _label(row, title, 13, DIM_TEXT)
	name_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var value := _label(row, "-", 15)
	var bar: ProgressBar = null
	if bar_max > 0.0:
		bar = _bar(parent, bar_max, color)
	return [value, bar]


func _build() -> void:
	# Header, top left.
	var header := _panel(Control.PRESET_TOP_LEFT, Vector2(16, 16), Vector2(300, 0))
	_title = _label(header, "", 28)
	_subtitle = _label(header, "", 13, DIM_TEXT)
	_button = Button.new()
	_button.text = "Next season"
	_button.custom_minimum_size = Vector2(0, 40)
	_button.add_theme_font_size_override("font_size", 16)
	_button.pressed.connect(func(): next_season_pressed.emit())
	header.add_child(_button)

	# State panel, left below the header.
	var state := _panel(Control.PRESET_TOP_LEFT, Vector2(16, 170), Vector2(300, 0))
	_label(state, "Catchment state", 16)
	var snow := _stat(state, "Snow (water equivalent)", Color(0.85, 0.92, 1.0), SNOW_MAX_MM)
	_snow_value = snow[0]
	_snow_bar = snow[1]
	var soil := _stat(state, "Soil moisture", Color(0.55, 0.42, 0.28), 1.0)
	_soil_value = soil[0]
	_soil_bar = soil[1]
	_label(state, "Snow by elevation band", 13, DIM_TEXT)
	var limits: PackedFloat32Array = terrain.band_limits()
	for i in sim.band_count():
		var row := HBoxContainer.new()
		state.add_child(row)
		var swatch := ColorRect.new()
		swatch.color = terrain.band_color(i)
		swatch.custom_minimum_size = Vector2(14, 14)
		row.add_child(swatch)
		var text := _label(row, " %d-%d m" % [limits[i * 2], limits[i * 2 + 1]], 12, DIM_TEXT)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var value := _label(row, "-", 12)
		var bar := _bar(state, SNOW_MAX_MM, Color(0.85, 0.92, 1.0))
		bar.custom_minimum_size = Vector2(0, 4)
		_band_rows.append({"value": value, "bar": bar})

	# Season panel, right.
	var season := _panel(Control.PRESET_TOP_RIGHT, Vector2(-16, 16), Vector2(420, 0))
	_label(season, "Last season", 16)
	var rain := _stat(season, "Rainfall and snowfall", Color.WHITE)
	_rain_value = rain[0]
	_rain_detail = _label(season, "", 12, DIM_TEXT)
	var et := _stat(season, "Evapotranspiration", Color.WHITE)
	_et_value = et[0]
	_label(season, "Runoff (catchment mean depth)", 13, DIM_TEXT)
	var sim_row := _stat(season, "Simulated", SIM_COLOR, 1.0)
	_runoff_sim_value = sim_row[0]
	_runoff_sim_bar = sim_row[1]
	var obs_row := _stat(season, "Observed", OBS_COLOR, 1.0)
	_runoff_obs_value = obs_row[0]
	_runoff_obs_bar = obs_row[1]
	_daily_chart = LineChart.new()
	_daily_chart.heading = "Daily runoff, mm per day (blue simulated, orange observed)"
	season.add_child(_daily_chart)
	_history_chart = LineChart.new()
	_history_chart.heading = "Runoff per season, mm (blue simulated, orange observed)"
	season.add_child(_history_chart)

	# Footer, bottom left.
	var foot := _panel(Control.PRESET_BOTTOM_LEFT, Vector2(16, -16), Vector2(0, 0))
	_footer = _label(foot, "", 12, DIM_TEXT)
	_footer.text = "Drag to pan, wheel to zoom. PET: %s. Parameters: %s." % [sim.pet_method(), sim.params_source()]


## Stores the last season in the history charts.
func record_season() -> void:
	history.append(sim.last_season())


func refresh() -> void:
	_title.text = "%s %d" % [sim.current_season(), sim.current_year()]
	if sim.can_advance():
		_subtitle.text = "Next turn starts %s. One turn is one season." % sim.current_date()
	else:
		_subtitle.text = "End of the forcing data reached."
	_button.disabled = not sim.can_advance()

	var snow: float = sim.catchment_snow()
	var soil: float = sim.catchment_soil()
	var capacity: float = maxf(sim.field_capacity(), 1.0)
	_snow_value.text = "%.0f mm" % snow
	_snow_bar.value = snow
	_soil_value.text = "%.0f of %.0f mm" % [soil, capacity]
	_soil_bar.value = soil / capacity
	var band_snow: PackedFloat32Array = sim.band_snow()
	for i in _band_rows.size():
		_band_rows[i]["value"].text = "%.0f mm" % band_snow[i]
		_band_rows[i]["bar"].value = band_snow[i]

	if not sim.has_report():
		_rain_value.text = "-"
		_rain_detail.text = "Press Next season to simulate %s." % sim.current_season().to_lower()
		return
	var info: Dictionary = sim.last_season()
	_rain_value.text = "%.0f mm" % info["precipitation"]
	_rain_detail.text = "%s %d, %s to %s: rain %.0f mm, snowfall %.0f mm, melt %.0f mm" % [
		info["season"], info["year"], info["start"], info["end"],
		info["rain"], info["snowfall"], info["melt"]
	]
	_et_value.text = "%.0f mm" % info["evapotranspiration"]
	var q_sim: float = info["runoff"]
	var q_obs: float = info["observed_runoff"]
	var scale_max := maxf(maxf(q_sim, 0.0 if is_nan(q_obs) else q_obs), 1.0)
	_runoff_sim_value.text = "%.0f mm" % q_sim
	_runoff_sim_bar.max_value = scale_max
	_runoff_sim_bar.value = q_sim
	if is_nan(q_obs):
		_runoff_obs_value.text = "no observation"
		_runoff_obs_bar.value = 0.0
	else:
		_runoff_obs_value.text = "%.0f mm" % q_obs
		_runoff_obs_bar.max_value = scale_max
		_runoff_obs_bar.value = q_obs

	_daily_chart.series = [
		{"values": sim.daily_observed(), "color": OBS_COLOR},
		{"values": sim.daily_runoff(), "color": SIM_COLOR},
	]
	var sim_hist := PackedFloat32Array()
	var obs_hist := PackedFloat32Array()
	for h in history:
		sim_hist.append(h["runoff"])
		obs_hist.append(h["observed_runoff"])
	_history_chart.series = [
		{"values": obs_hist, "color": OBS_COLOR},
		{"values": sim_hist, "color": SIM_COLOR},
	]
	_daily_chart.queue_redraw()
	_history_chart.queue_redraw()
