extends CanvasLayer
## Heads-up display: season header, "Next season" button, state and season panels and
## two runoff charts. Reads everything from the Rust extension (`UpstreamSim`,
## `UpstreamTerrain`); it holds no hydrology.

signal next_season_pressed
signal layer_selected(index: int)

const SNOW_MAX_MM := 300.0
const PANEL_BG := Color(0.10, 0.13, 0.18, 0.80)
const TEXT := Color(0.92, 0.94, 0.97)
const DIM_TEXT := Color(0.66, 0.72, 0.80)
const SIM_COLOR := Color(0.36, 0.67, 1.0)
const OBS_COLOR := Color(1.0, 0.66, 0.25)

var sim
var terrain
var history: Array[Dictionary] = []
var layers_def: Array = []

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
var _flux_detail: Label
var _et_value: Label
var _runoff_sim_value: Label
var _runoff_obs_value: Label
var _runoff_sim_bar: ProgressBar
var _runoff_obs_bar: ProgressBar
var _head_value: Label
var _storage_value: Label
var _balance_label: Label
var _layer_buttons: Array[Button] = []
var _legend_box: VBoxContainer
var _legend_title: Label
var _legend_bar: TextureRect
var _legend_low: Label
var _legend_high: Label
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


func setup(p_sim, p_terrain, p_layers: Array) -> void:
	sim = p_sim
	terrain = p_terrain
	layers_def = p_layers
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
	_label(state, "Basin state (area mean)", 16)
	var snow := _stat(state, "Snow (water equivalent)", Color(0.85, 0.92, 1.0), SNOW_MAX_MM)
	_snow_value = snow[0]
	_snow_bar = snow[1]
	var soil := _stat(state, "Soil moisture", Color(0.55, 0.42, 0.28), 1.0)
	_soil_value = soil[0]
	_soil_bar = soil[1]
	var head := _stat(state, "Groundwater above drain", Color.WHITE)
	_head_value = head[0]
	var storage := _stat(state, "Total stored water", Color.WHITE)
	_storage_value = storage[0]

	# Layer buttons and legend, bottom centre.
	var layers := _panel(Control.PRESET_CENTER_BOTTOM, Vector2(0, -64), Vector2(420, 0))
	layers.get_parent().grow_horizontal = Control.GROW_DIRECTION_BOTH
	layers.get_parent().grow_vertical = Control.GROW_DIRECTION_BEGIN
	_label(layers, "Map layer", 13, DIM_TEXT)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	layers.add_child(row)
	var group := ButtonGroup.new()
	var layer_list := layers_def
	for i in layer_list.size():
		var b := Button.new()
		b.text = layer_list[i]["name"]
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = i == 0
		if layer_list[i]["id"] == "groundwater" and not sim.has_groundwater():
			b.disabled = true
			b.tooltip_text = "This package has no aquifer parameters."
		if layer_list[i]["id"] == "spring" and not sim.has_karst():
			b.disabled = true
			b.tooltip_text = "This package has no karst parameters."
		b.pressed.connect(func(): layer_selected.emit(i))
		row.add_child(b)
		_layer_buttons.append(b)
	_legend_box = VBoxContainer.new()
	layers.add_child(_legend_box)
	_legend_title = _label(_legend_box, "", 12, DIM_TEXT)
	_legend_bar = TextureRect.new()
	_legend_bar.custom_minimum_size = Vector2(0, 12)
	_legend_bar.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_legend_bar.stretch_mode = TextureRect.STRETCH_SCALE
	_legend_box.add_child(_legend_bar)
	var ends := HBoxContainer.new()
	_legend_box.add_child(ends)
	_legend_low = _label(ends, "", 12)
	_legend_low.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_legend_high = _label(ends, "", 12)
	_legend_box.visible = false

	# Season panel, right.
	var season := _panel(Control.PRESET_TOP_RIGHT, Vector2(-16, 16), Vector2(420, 0))
	_label(season, "Last season", 16)
	var rain := _stat(season, "Precipitation", Color.WHITE)
	_rain_value = rain[0]
	_rain_detail = _label(season, "", 12, DIM_TEXT)
	_flux_detail = _label(season, "", 12, DIM_TEXT)
	var et := _stat(season, "Evapotranspiration", Color.WHITE)
	_et_value = et[0]
	_label(season, "Outlet discharge as depth over the basin", 13, DIM_TEXT)
	var sim_row := _stat(season, "Simulated", SIM_COLOR, 1.0)
	_runoff_sim_value = sim_row[0]
	_runoff_sim_bar = sim_row[1]
	var obs_row := _stat(season, "Observed", OBS_COLOR, 1.0)
	_runoff_obs_value = obs_row[0]
	_runoff_obs_bar = obs_row[1]
	_daily_chart = LineChart.new()
	_daily_chart.heading = "Daily discharge, m3/s (blue simulated, orange observed)"
	season.add_child(_daily_chart)
	_history_chart = LineChart.new()
	_history_chart.heading = "Mean discharge per season, m3/s (blue sim., orange obs.)"
	season.add_child(_history_chart)
	_balance_label = _label(season, "", 11, DIM_TEXT)

	# Footer, bottom left.
	var foot := _panel(Control.PRESET_BOTTOM_LEFT, Vector2(16, -16), Vector2(0, 0))
	_footer = _label(foot, "", 12, DIM_TEXT)
	var spin: Dictionary = sim.spinup()
	_footer.text = "Drag to pan, wheel to zoom. %d units, %.0f km2. PET: %s per unit. Parameters: %s. Spin-up: %d cycles%s." % [
		sim.unit_count(), sim.area_km2(), sim.pet_method(), sim.params_source(),
		spin["cycles"], "" if spin["converged"] else " (not converged)"]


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
	_head_value.text = "%.1f m" % sim.catchment_head() if sim.has_groundwater() else "no aquifer"
	_storage_value.text = "%.0f mm" % sim.storage()

	if not sim.has_report():
		_rain_value.text = "-"
		_rain_detail.text = "Press Next season to simulate %s." % sim.current_season().to_lower()
		_flux_detail.text = ""
		return
	var info: Dictionary = sim.last_season()
	_rain_value.text = "%.0f mm" % info["precipitation"]
	_rain_detail.text = "%s %d, %s to %s: storage %.0f to %.0f mm" % [
		info["season"], info["year"], info["start"], info["end"],
		info["storage_start"], info["storage_end"]
	]
	_flux_detail.text = "Rain %.0f mm, snowfall %.0f mm, snow melt %.0f mm, recharge %.0f mm" % [
		info["rain"], info["snowfall"], info["melt"], info["recharge"]]
	_et_value.text = "%.0f mm" % info["evapotranspiration"]
	var q_sim: float = info["discharge"]
	var q_obs: float = info["observed_discharge"]
	var scale_max := maxf(maxf(q_sim, 0.0 if is_nan(q_obs) else q_obs), 1.0)
	_runoff_sim_value.text = "%.0f mm (%.1f m3/s)" % [q_sim, info["mean_discharge"]]
	_runoff_sim_bar.max_value = scale_max
	_runoff_sim_bar.value = q_sim
	if is_nan(q_obs):
		_runoff_obs_value.text = "no observation"
		_runoff_obs_bar.value = 0.0
	else:
		_runoff_obs_value.text = "%.0f mm (%.1f m3/s)" % [q_obs, info["mean_observed"]]
		_runoff_obs_bar.max_value = scale_max
		_runoff_obs_bar.value = q_obs
	_balance_label.text = "Water balance residual of the season: %.3f mm" % info["balance_error"]

	_daily_chart.series = [
		{"values": sim.daily_observed(), "color": OBS_COLOR},
		{"values": sim.daily_discharge(), "color": SIM_COLOR},
	]
	var sim_hist := PackedFloat32Array()
	var obs_hist := PackedFloat32Array()
	for h in history:
		sim_hist.append(h["mean_discharge"])
		obs_hist.append(h["mean_observed"])
	_history_chart.series = [
		{"values": obs_hist, "color": OBS_COLOR},
		{"values": sim_hist, "color": SIM_COLOR},
	]
	_daily_chart.queue_redraw()
	_history_chart.queue_redraw()


## Shows the legend of the selected layer; an empty `title` hides it.
func set_legend(title: String, low: String, high: String, ramp: Array) -> void:
	_legend_box.visible = title != ""
	if title == "":
		return
	_legend_title.text = title
	_legend_low.text = low
	_legend_high.text = high
	var gradient := Gradient.new()
	gradient.colors = PackedColorArray(ramp)
	gradient.offsets = PackedFloat32Array([0.0, 0.5, 1.0])
	var texture := GradientTexture1D.new()
	texture.gradient = gradient
	texture.width = 256
	_legend_bar.texture = texture


## Marks the button of layer `index` as pressed (for layer changes made from code).
func show_layer(index: int) -> void:
	for i in _layer_buttons.size():
		_layer_buttons[i].set_pressed_no_signal(i == index)
