extends CanvasLayer
## Heads-up display: season header, "Next season" button, season panel and two runoff
## charts. The map views (selector, legend, inspector) are in views.gd; the basin-state panel
## of the true model state was removed with them. Reads everything from the Rust extension (`UpstreamSim`,
## `UpstreamTerrain`); it holds no hydrology.

signal next_season_pressed

const PANEL_BG := Color(0.10, 0.13, 0.18, 0.80)
const TEXT := Color(0.92, 0.94, 0.97)
const DIM_TEXT := Color(0.66, 0.72, 0.80)
const SIM_COLOR := Color(0.36, 0.67, 1.0)
const OBS_COLOR := Color(1.0, 0.66, 0.25)

var sim
var terrain
var history: Array[Dictionary] = []
var layout  # layout.gd

var _title: Label
var _subtitle: Label
var _button: Button
var _footer: Label
var _rain_value: Label
var _rain_detail: Label
var _flux_detail: Label
var _et_value: Label
var _runoff_sim_value: Label
var _runoff_obs_value: Label
var _runoff_sim_bar: ProgressBar
var _runoff_obs_bar: ProgressBar
var _balance_label: Label
var _daily_chart: LineChart
var _history_chart: LineChart


## Line chart of one or more series; NaN values break the line.
class LineChart:
	extends Control

	var heading := ""
	var series: Array[Dictionary] = []  # {values: PackedFloat32Array, color: Color}

	func _init() -> void:
		custom_minimum_size = Vector2(0, 130)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func _draw() -> void:
		var font := ThemeDB.fallback_font
		var head_height := font.get_multiline_string_size(heading, HORIZONTAL_ALIGNMENT_LEFT, size.x - 8.0, 12).y
		font.draw_multiline_string(get_canvas_item(), Vector2(4, 12), heading, HORIZONTAL_ALIGNMENT_LEFT, size.x - 8.0, 12, -1, Color(0.66, 0.72, 0.80))
		var area := Rect2(Vector2(34, head_height + 8.0), Vector2(size.x - 42.0, size.y - head_height - 16.0))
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


func setup(p_sim, p_terrain, p_layout) -> void:
	sim = p_sim
	terrain = p_terrain
	layout = p_layout
	_build()


func _label(parent: Control, text: String, font_size := 14, color := TEXT, wrap := false) -> Label:
	var label := Label.new()
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(100, 0)
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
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
	var value := _label(row, "-", 14)
	value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	value.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	value.custom_minimum_size = Vector2(120, 0)
	value.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var bar: ProgressBar = null
	if bar_max > 0.0:
		bar = _bar(parent, bar_max, color)
	return [value, bar]


func _build() -> void:
	# Top bar: season, date and the Next season button.
	var group: HBoxContainer = layout.add_top_group(12)
	var names := VBoxContainer.new()
	names.add_theme_constant_override("separation", 0)
	group.add_child(names)
	_title = _label(names, "", 22)
	_subtitle = _label(names, "", 12, DIM_TEXT)
	_button = Button.new()
	_button.text = "Next season"
	_button.custom_minimum_size = Vector2(0, 36)
	_button.add_theme_font_size_override("font_size", 15)
	_button.pressed.connect(func(): next_season_pressed.emit())
	group.add_child(_button)

	# Season report, first tab of the right dock. The charts stay hidden until they have data.
	var season: VBoxContainer = layout.add_page("Season")
	_label(season, "Last season", 16)
	var rain := _stat(season, "Precipitation", Color.WHITE)
	_rain_value = rain[0]
	_rain_detail = _label(season, "", 12, DIM_TEXT, true)
	_flux_detail = _label(season, "", 12, DIM_TEXT, true)
	var et := _stat(season, "Evapotranspiration", Color.WHITE)
	_et_value = et[0]
	_label(season, "Outlet discharge" if not dev_truth else "Outlet discharge as depth over the basin", 13, DIM_TEXT)
	var sim_row := _stat(season, "Your measurement" if not dev_truth else "Simulated (truth)", SIM_COLOR, 1.0)
	_runoff_sim_value = sim_row[0]
	_runoff_sim_bar = sim_row[1]
	var obs_row := _stat(season, "Historic record" if dev_truth else "", OBS_COLOR, 1.0)
	_runoff_obs_value = obs_row[0]
	_runoff_obs_bar = obs_row[1]
	_daily_chart = LineChart.new()
	_daily_chart.heading = "Daily discharge, m3/s (blue simulated, orange observed)" if dev_truth else ""
	_daily_chart.visible = false
	season.add_child(_daily_chart)
	_history_chart = LineChart.new()
	_history_chart.heading = "Mean discharge per season, m3/s (blue sim., orange obs.)" if dev_truth else "Your measured outlet discharge per season, m3/s"
	_history_chart.visible = false
	season.add_child(_history_chart)
	_balance_label = _label(season, "", 11, DIM_TEXT, true)

	# Status line along the bottom edge.
	var spin: Dictionary = sim.spinup()
	layout.set_status("Drag to pan, wheel to zoom. %d units, %.0f km2. PET: %s per unit. Parameters: %s. Spin-up: %d cycles%s." % [
		sim.unit_count(), sim.area_km2(), sim.pet_method(), sim.params_source(),
		spin["cycles"], "" if spin["converged"] else " (not converged)"])


## Stores the last season in the history charts.
func record_season() -> void:
	history.append(sim.last_season())
	# The player's own reading of the outlet discharge (NaN: not measured), for the chart.
	var reading := _outlet_reading()
	measured_history.append(reading[0] if reading[1] >= KIND_ESTIMATED else NAN)


## Developer mode (UPSTREAM_DEV_TRUTH=1) shows the true model state and the historic gauge
## record next to each other. In normal play the panel shows only what the player's
## monitoring network measures; the model truth stays hidden.
var dev_truth := OS.get_environment("UPSTREAM_DEV_TRUTH") == "1"
var measured_history := PackedFloat32Array()


## Station types of the player's network that measure precipitation.
const RAIN_STATIONS := ["rain_gauge", "weather_station", "weather_radar", "satellite_precipitation"]
const KIND_MEASURED := 3
const KIND_ESTIMATED := 2
const KIND_MODEL := 4


func _count_stations(types: Array) -> int:
	var n := 0
	for s in sim.stations():
		if s["type"] in types and not s["failed"]:
			n += 1
	return n


## The player's reading of the outlet discharge from the rivers view: [value m3/s, kind].
func _outlet_reading() -> Array:
	var frame: Dictionary = sim.view_frame("rivers")
	var outlet: int = sim.outlet_unit()
	if frame.is_empty() or outlet < 0 or outlet >= frame["unit_kind"].size():
		return [NAN, 1]
	return [frame["unit_value"][outlet], frame["unit_kind"][outlet]]


func refresh() -> void:
	_title.text = "%s %d" % [sim.current_season(), sim.current_year()]
	if sim.can_advance():
		_subtitle.text = "Next turn starts %s" % sim.current_date()
		_subtitle.tooltip_text = "One turn is one season."
		_subtitle.mouse_filter = Control.MOUSE_FILTER_STOP
	else:
		_subtitle.text = "End of the forcing data reached."
	_button.disabled = not sim.can_advance()

	if not sim.has_report():
		_rain_value.text = "-"
		_rain_detail.text = "Press Next season to simulate %s." % sim.current_season().to_lower()
		_flux_detail.text = ""
		return
	if dev_truth:
		_refresh_truth()
	else:
		_refresh_measured()


## Normal play: only measured or estimated values, with their source.
func _refresh_measured() -> void:
	var info: Dictionary = sim.last_season()
	var gauges := _count_stations(RAIN_STATIONS)
	_rain_detail.text = "%s %d, %s to %s" % [info["season"], info["year"], info["start"], info["end"]]
	if gauges > 0:
		_rain_value.text = "%.0f mm" % info["precipitation"]
		_flux_detail.text = "Measured by %d station%s. Rain %.0f mm, snowfall %.0f mm." % [
			gauges, "" if gauges == 1 else "s", info["rain"], info["snowfall"]]
	else:
		_rain_value.text = "not measured"
		_flux_detail.text = "Build rain gauges to measure precipitation."
	if "hydrological_model" in sim.owned_nodes():
		_et_value.text = "%.0f mm (model estimate)" % info["evapotranspiration"]
	else:
		_et_value.text = "not known"
	var reading := _outlet_reading()
	var q: float = reading[0]
	var kind: int = reading[1]
	# The historic gauge record belongs to developer mode only.
	_runoff_obs_value.get_parent().visible = false
	_runoff_obs_bar.visible = false
	if kind == KIND_MEASURED and not is_nan(q):
		_runoff_sim_value.text = "%.1f m3/s (measured)" % q
	elif (kind == KIND_ESTIMATED or kind == KIND_MODEL) and not is_nan(q):
		_runoff_sim_value.text = "about %.1f m3/s (estimate)" % q
	else:
		_runoff_sim_value.text = "not measured (no gauge)"
		q = NAN
	_runoff_sim_bar.max_value = maxf(q if not is_nan(q) else 0.0, 1.0)
	_runoff_sim_bar.value = q if not is_nan(q) else 0.0
	_balance_label.text = ""
	_daily_chart.series = []
	_history_chart.series = [{"values": measured_history, "color": SIM_COLOR}]
	_daily_chart.visible = false
	_history_chart.visible = _valid_count(measured_history) >= 2
	_daily_chart.queue_redraw()
	_history_chart.queue_redraw()


func _valid_count(values: PackedFloat32Array) -> int:
	var n := 0
	for v in values:
		if not is_nan(v):
			n += 1
	return n


## Developer mode: true model state against the historic record.
func _refresh_truth() -> void:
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

	_daily_chart.visible = true
	_history_chart.visible = history.size() >= 2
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
