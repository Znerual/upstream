extends CanvasLayer
## Heads-up display of the season loop:
##
##   top bar       season, date and the Next season button; for a package without towns and water
##                 demand a note that it is a landscape-only package
##   Season tab    the season report (first tab of the right dock): supply, money and approval with
##                 its main causes, the player's own measurements (precipitation, evaporation, outlet
##                 discharge, each with its value or why it is not known), the events of the season
##                 and the chart of the measured outlet discharge
##   summary       after Next season a compact summary of the season at the top of the map area,
##                 dismissible, never blocking (see `show_summary` for automated runs)
##   status line   catchment name and area, the unit under the mouse
##   About window  technical details of the map and the model (units, PET method, parameters,
##                 spin-up, forcing period), opened from the status line
##
## The map views (selector, legend, inspector) are in views.gd. Reads everything from the Rust
## extension (`UpstreamSim`, `UpstreamTerrain`, `UpstreamActions` through actions.gd); it holds no
## hydrology. Developer mode (UPSTREAM_DEV_TRUTH=1) shows the true model state and the historic
## gauge record in the Season tab instead of the player's measurements.

signal next_season_pressed
## The player asked for the introduction again (About window); main.gd opens it.
signal intro_requested

const ActionPanels := preload("res://scripts/action_panels.gd")
const DataPaths := preload("res://scripts/data_paths.gd")

const TEXT := Color(0.92, 0.94, 0.97)
const DIM_TEXT := Color(0.66, 0.72, 0.80)
const GOOD := Color(0.45, 0.85, 0.55)
const BAD := Color(0.95, 0.42, 0.38)
const WARN := Color(0.98, 0.76, 0.35)
const SIM_COLOR := Color(0.36, 0.67, 1.0)
const OBS_COLOR := Color(1.0, 0.66, 0.25)
const NOTE_COLOR := Color(0.62, 0.80, 0.98)

## Station types of the player's network that measure precipitation.
const RAIN_STATIONS := ["rain_gauge", "weather_station", "weather_radar", "satellite_precipitation"]
const KIND_MEASURED := 3
const KIND_ESTIMATED := 2
const KIND_MODEL := 4

var sim
var terrain
var layout  # layout.gd
var controller  # actions.gd or null (landscape-only package)
var api  # UpstreamActions or null
var package_dir := ""
var catchment := ""
var history: Array[Dictionary] = []
var measured_history := PackedFloat32Array()
var dev_truth := OS.get_environment("UPSTREAM_DEV_TRUTH") == "1"

var _title: Label
var _subtitle: Label
var _next_button: Button
var _report: VBoxContainer  # rebuilt on every refresh
var _daily_chart: LineChart
var _history_chart: LineChart
var _summary_panel: PanelContainer
var _summary_box: VBoxContainer
var _about: PanelContainer
var _about_body: VBoxContainer
var _hover_text := ""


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


func setup(p_sim, p_terrain, p_layout, p_dir: String) -> void:
	sim = p_sim
	terrain = p_terrain
	layout = p_layout
	package_dir = p_dir
	catchment = DataPaths.catchment_title(p_dir)
	_build()


## Connects the player actions (actions.gd): the season report adds supply, money, approval and
## the events of the season. A package without demand tables has none; the top bar then says
## that it is a landscape-only package.
func attach_actions(p_controller) -> void:
	controller = p_controller
	api = controller.api if controller != null else null
	if controller == null:
		_show_landscape_note()


# ---------------------------------------------------------------------------------------------
# Building blocks
# ---------------------------------------------------------------------------------------------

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


func _button(parent: Control, text: String, callback: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.add_theme_font_size_override("font_size", 13)
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


## A row of the report: name on the left, value on the right (wraps when long).
func _row(parent: Control, title: String, value: String, color := TEXT) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	var name_label := _label(row, title, 13, DIM_TEXT)
	name_label.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var v := _label(row, value, 13, color, true)
	v.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT


func _section(parent: Control, title: String) -> void:
	var gap := Control.new()
	gap.custom_minimum_size = Vector2(0, 2)
	parent.add_child(gap)
	_label(parent, title, 14, TEXT)


func _clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


func _build() -> void:
	# Top bar: season, date and the Next season button.
	var group: HBoxContainer = layout.add_top_group(12)
	var names := VBoxContainer.new()
	names.add_theme_constant_override("separation", 0)
	group.add_child(names)
	_title = _label(names, "", 22)
	_subtitle = _label(names, "", 12, DIM_TEXT)
	_next_button = Button.new()
	_next_button.text = "Next season"
	_next_button.tooltip_text = "Play the season: the simulation runs its days, your orders take effect, and a summary follows."
	_next_button.custom_minimum_size = Vector2(0, 36)
	_next_button.add_theme_font_size_override("font_size", 15)
	_next_button.pressed.connect(func(): next_season_pressed.emit())
	group.add_child(_next_button)

	# Season report, first tab of the right dock.
	var season: VBoxContainer = layout.add_page("Season")
	_report = VBoxContainer.new()
	_report.add_theme_constant_override("separation", 4)
	season.add_child(_report)
	_daily_chart = LineChart.new()
	_daily_chart.heading = "Daily discharge, m3/s (blue simulated, orange observed)"
	_daily_chart.visible = false
	season.add_child(_daily_chart)
	_history_chart = LineChart.new()
	_history_chart.heading = "Mean discharge per season, m3/s (blue sim., orange obs.)" if dev_truth else "Your measured outlet discharge per season, m3/s"
	_history_chart.visible = false
	season.add_child(_history_chart)

	# Summary of the season that just ended: top of the map area.
	var made: Array = layout.add_region_panel(false, 460, 0.6)
	_summary_panel = made[0]
	_summary_box = made[1]
	_summary_panel.visible = false

	# Status line and the About window with the technical details.
	layout.about_button.pressed.connect(toggle_about)
	_about = layout.add_window(Vector2(560, 420), Color(0.09, 0.115, 0.16, 0.985))
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", 6)
	_about.add_child(outer)
	var header := HBoxContainer.new()
	outer.add_child(header)
	var title := _label(header, "About this map", 18)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_button(header, "Close", toggle_about)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(scroll)
	_about_body = VBoxContainer.new()
	_about_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_about_body.add_theme_constant_override("separation", 4)
	scroll.add_child(_about_body)
	_update_status()


## Top-bar note of a package without towns and water demand: the player watches the landscape.
func _show_landscape_note() -> void:
	var group: HBoxContainer = layout.add_top_group(8)
	var note := _label(group, "Landscape package: no towns, water use or budget here. Watch rain, snow, ice and rivers season by season.", 13, NOTE_COLOR)
	note.tooltip_text = "This catchment was exported without population and water-demand tables, so building, research, laws and the budget are not part of it. The water cycle runs in full."
	note.mouse_filter = Control.MOUSE_FILTER_STOP


# ---------------------------------------------------------------------------------------------
# Status line and About window
# ---------------------------------------------------------------------------------------------

## The unit under the mouse (views.gd), -1 for none: its line in the status bar.
## Status line of the hovered unit; `country` is the neighbour that owns a foreign unit ("" for
## the player's own units).
func set_hover(unit: int, view_id: String, country := "") -> void:
	_hover_text = ""
	if unit >= 0:
		var info: Dictionary = sim.view_inspect(view_id, unit)
		var rows: Array = info.get("rows", [])
		if not rows.is_empty():
			_hover_text = "Unit %s" % rows[0][1]
			if country != "":
				_hover_text += " (%s, simulated, not governed)" % country
			if rows.size() > 1 and view_id != "terrain":
				_hover_text += "  |  %s: %s" % [rows[1][0], rows[1][1]]
	_update_status()


func _update_status() -> void:
	var text := "%s, %.0f km2" % [catchment, sim.own_area_km2()]
	if sim.own_area_km2() < sim.area_km2() - 0.5:
		text += " (map %.0f km2 with the foreign rivers)" % sim.area_km2()
	if _hover_text != "":
		text += "  |  " + _hover_text
	layout.set_status(text)


func toggle_about() -> void:
	_about.visible = not _about.visible
	if _about.visible:
		_fill_about()


func _fill_about() -> void:
	_clear(_about_body)
	var spin: Dictionary = sim.spinup()
	var basin = JSON.parse_string(FileAccess.get_file_as_string(package_dir.path_join("basin.json")))
	var period := ""
	if basin is Dictionary:
		period = "%s to %s" % [basin.get("first_date", "?"), basin.get("last_date", "?")]
	_label(_about_body, catchment, 15)
	var rows := [
		["Area", "%.0f km2 in %d unit catchments, %.0f km2 of them governed by the player" % [sim.area_km2(), sim.unit_count(), sim.own_area_km2()]],
		["Weather record", period + "; simulated weather after it where the package has a climate layer"],
		["Evaporation", "%s, per unit from the daily forcing" % sim.pet_method()],
		["Model parameters", sim.params_source()],
		["Spin-up", "%d cycles of the first year%s" % [spin["cycles"], "" if spin["converged"] else " (not converged)"]],
		["Player actions", "towns, water demand and budget" if api != null else "none (landscape-only package)"],
		["Society model", "the catchment stands for the country; its water volumes are scaled by %.0f" % api.treasury().get("scale", 1.0) if api != null else "none"],
		["Borders", "; ".join(terrain.border_sources()) if not terrain.border_sources().is_empty() else "none in the package"],
		["Package", package_dir],
	]
	for r in rows:
		_row(_about_body, r[0], r[1], TEXT)
	_label(_about_body, "The map shows only what your research and monitoring network allow; the model state underneath stays hidden. Developer mode: UPSTREAM_DEV_TRUTH=1 shows the true state in the Season tab.", 12, DIM_TEXT, true)
	var again := HBoxContainer.new()
	_about_body.add_child(again)
	_button(again, "Show the introduction", func():
		toggle_about()
		intro_requested.emit())


# ---------------------------------------------------------------------------------------------
# Season loop
# ---------------------------------------------------------------------------------------------

## Stores the last season in the history charts.
func record_season() -> void:
	history.append(sim.last_season())
	# The player's own reading of the outlet discharge (NaN: not measured), for the chart.
	var reading := _outlet_reading()
	measured_history.append(reading[0] if reading[1] >= KIND_ESTIMATED else NAN)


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
	_title.text = layout.season_name(sim.current_season(), sim.current_year(), sim.current_date())
	if sim.can_advance():
		_subtitle.text = "Next turn starts %s" % sim.current_date()
		_subtitle.tooltip_text = "One turn is one season."
		_subtitle.mouse_filter = Control.MOUSE_FILTER_STOP
	else:
		_subtitle.text = "End of the weather data reached."
	_next_button.disabled = not sim.can_advance()
	_clear(_report)
	_daily_chart.visible = false
	_history_chart.visible = false
	if not sim.has_report():
		_label(_report, "%s lies ahead" % layout.season_name(sim.current_season(), sim.current_year(), sim.current_date()), 16)
		var what := "Look at the map, place your first orders, then press Next season to play the season." if api != null else "Press Next season to play the season and watch the water move through the landscape."
		_label(_report, "Nothing has happened yet. %s Its report appears here." % what, 12, DIM_TEXT, true)
		return
	if dev_truth:
		_refresh_truth()
	else:
		_refresh_report()
	_update_status()


# ---------------------------------------------------------------------------------------------
# Season report
# ---------------------------------------------------------------------------------------------

## Lines of the player's measurements: [name, value, colour, hint].
func _measurements() -> Array:
	var info: Dictionary = sim.last_season()
	var out := []
	var gauges := _count_stations(RAIN_STATIONS)
	if gauges > 0:
		out.append(["Precipitation", "%.0f mm (rain %.0f, snow %.0f)" % [info["precipitation"], info["rain"], info["snowfall"]], TEXT,
			"Measured by %d station%s." % [gauges, "" if gauges == 1 else "s"]])
	else:
		out.append(["Precipitation", "not measured", DIM_TEXT, "rain gauges measure precipitation" if api != null else ""])
	if "hydrological_model" in sim.owned_nodes():
		out.append(["Evapotranspiration", "about %.0f mm (model)" % info["evapotranspiration"], TEXT, ""])
	else:
		out.append(["Evapotranspiration", "not known", DIM_TEXT, "an operational hydrological model (research) estimates evaporation" if api != null else ""])
	var reading := _outlet_reading()
	var q: float = reading[0]
	var kind: int = reading[1]
	if kind == KIND_MEASURED and not is_nan(q):
		out.append(["Outlet discharge", "%.1f m3/s (measured)" % q, TEXT, ""])
	elif (kind == KIND_ESTIMATED or kind == KIND_MODEL) and not is_nan(q):
		out.append(["Outlet discharge", "about %.1f m3/s (estimate)" % q, TEXT, ""])
	else:
		out.append(["Outlet discharge", "not measured", DIM_TEXT, "a stream gauge at the outlet measures its discharge" if api != null else ""])
	return out


## What can be seen from the ground without instruments: the statement of the glacier view (empty
## when the basin has no glaciers).
func _visible_lines() -> PackedStringArray:
	var out := PackedStringArray()
	for id in ["glaciers"]:
		if not id in sim.view_ids():
			continue
		var info: Dictionary = sim.view_info(id)
		if info.is_empty() or info["locked"]:
			continue
		var frame: Dictionary = sim.view_frame(id)
		var statement: String = frame.get("statement", "")
		if statement != "" and not statement.begins_with("There are no"):
			out.append(statement)
	return out


## Main causes of the approval change: up to `count` causes by size, as text.
func _approval_causes(why: Dictionary, count: int) -> String:
	var causes: Array = why.get("causes", []).duplicate()
	causes.sort_custom(func(a, b): return absf(a["points"]) > absf(b["points"]))
	var parts := PackedStringArray()
	for c in causes.slice(0, count):
		if absf(c["points"]) >= 0.05:
			parts.append("%s %+.1f" % [c["cause"], c["points"]])
	return ", ".join(parts)


## Balance of the season in million EUR (positive: the reserve grew) and the debt after it.
func _balance(outcome: Dictionary) -> Array:
	var b: Dictionary = outcome.get("budget", {})
	if b.is_empty():
		return [NAN, NAN]
	return [b["debt_before"] - b["debt_after"], b["debt_after"]]


func _money(debt: float) -> String:
	if debt < 0.0:
		return "reserve " + controller.meur(-debt)
	return "debt " + controller.meur(debt)


func _refresh_report() -> void:
	var info: Dictionary = sim.last_season()
	_label(_report, layout.season_name(info["season"], info["year"], info["start"]), 16)
	_label(_report, "%s to %s, %d days" % [info["start"], info["end"], info["days"]], 12, DIM_TEXT)
	var outcome: Dictionary = api.outcome() if api != null else {}
	if not outcome.is_empty():
		_section(_report, "Water supply")
		var rel: float = outcome["reliability"]
		_row(_report, "Demand delivered", "%.1f %%" % (100.0 * rel), GOOD if rel > 0.99 else (WARN if rel > 0.9 else BAD))
		_row(_report, "Safe drinking water", "%.0f %% of the people" % (100.0 * outcome["safe_share"]), GOOD if outcome["safe_share"] > 0.99 else WARN)
		_section(_report, "Money and approval")
		var bal := _balance(outcome)
		if not is_nan(bal[0]):
			_row(_report, "Season balance", "%s%s" % ["+" if bal[0] >= 0.0 else "-", controller.meur(absf(bal[0]))], GOOD if bal[0] >= 0.0 else WARN)
			_row(_report, "Treasury", _money(bal[1]))
			# Mandatory costs of the season, one line each (Budget window for the details).
			var b: Dictionary = outcome.get("budget", {})
			_row(_report, "Revenue", "+" + controller.meur(b["tax"] + b["tariff"]), GOOD)
			for line in ActionPanels.mandatory_lines(b, api.treasury()):
				if absf(line[1]) >= 0.005:
					_row(_report, line[0], "-" + controller.meur(absf(line[1])), TEXT)
		var why: Dictionary = outcome.get("why", {})
		if not why.is_empty():
			var delta: float = why["after"] - why["before"]
			_row(_report, "Approval", "%.0f to %.0f" % [why["before"], why["after"]], GOOD if delta >= 0.0 else WARN)
			var causes := _approval_causes(why, 3)
			if causes != "":
				_label(_report, "Main causes: " + causes, 12, DIM_TEXT, true)
	if api == null:
		_refresh_simulated(info)
		return
	_section(_report, "Your measurements")
	var hints := PackedStringArray()
	for m in _measurements():
		_row(_report, m[0], m[1], m[2])
		if m[3] != "":
			hints.append(m[3])
	if not hints.is_empty():
		var text := "; ".join(hints) + "."
		_label(_report, text.substr(0, 1).to_upper() + text.substr(1), 12, DIM_TEXT, true)
	var seen := _visible_lines()
	if not seen.is_empty():
		_section(_report, "Seen from the ground")
		for line in seen:
			_label(_report, line, 12, TEXT, true)
	var messages: Array = outcome.get("messages", [])
	if not messages.is_empty():
		_section(_report, "Events")
		for m in messages.slice(0, 8):
			_label(_report, m["text"], 12, ActionPanels.KIND_COLORS.get(m["kind"], TEXT), true)
		if messages.size() > 8:
			_label(_report, "... %d more (see Supply and Budget)" % (messages.size() - 8), 12, DIM_TEXT)
	_history_chart.series = [{"values": measured_history, "color": SIM_COLOR}]
	_history_chart.visible = _valid_count(measured_history) >= 2
	_history_chart.queue_redraw()


## A landscape-only package has no monitoring network to build: its report shows the season as the
## model simulated it, marked as such.
func _refresh_simulated(info: Dictionary) -> void:
	_section(_report, "The season in the model")
	_label(_report, "This package has no monitoring network; the values are the simulation's.", 12, DIM_TEXT, true)
	_row(_report, "Precipitation", "%.0f mm (rain %.0f, snow %.0f)" % [info["precipitation"], info["rain"], info["snowfall"]])
	_row(_report, "Snow and ice melt", "%.0f mm" % info["melt"])
	_row(_report, "Evapotranspiration", "%.0f mm" % info["evapotranspiration"])
	_row(_report, "Outlet discharge", "%.1f m3/s (%.0f mm)" % [info["mean_discharge"], info["discharge"]])
	var q_obs: float = info["mean_observed"]
	if not is_nan(q_obs):
		_row(_report, "Gauge record", "%.1f m3/s" % q_obs, OBS_COLOR)
	var seen := _visible_lines()
	if not seen.is_empty():
		_section(_report, "Ice")
		for line in seen:
			_label(_report, line, 12, TEXT, true)
	var sim_hist := PackedFloat32Array()
	var obs_hist := PackedFloat32Array()
	for h in history:
		sim_hist.append(h["mean_discharge"])
		obs_hist.append(h["mean_observed"])
	_history_chart.heading = "Outlet discharge per season, m3/s (blue model, orange gauge record)"
	_history_chart.series = [{"values": obs_hist, "color": OBS_COLOR}, {"values": sim_hist, "color": SIM_COLOR}]
	_history_chart.visible = history.size() >= 2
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
	_label(_report, "%s (model truth)" % layout.season_name(info["season"], info["year"], info["start"]), 16)
	_label(_report, "%s to %s: storage %.0f to %.0f mm" % [info["start"], info["end"], info["storage_start"], info["storage_end"]], 12, DIM_TEXT, true)
	_row(_report, "Precipitation", "%.0f mm" % info["precipitation"])
	_label(_report, "Rain %.0f mm, snowfall %.0f mm, snow melt %.0f mm, recharge %.0f mm" % [
		info["rain"], info["snowfall"], info["melt"], info["recharge"]], 12, DIM_TEXT, true)
	_row(_report, "Evapotranspiration", "%.0f mm" % info["evapotranspiration"])
	_row(_report, "Outlet discharge, simulated", "%.0f mm (%.1f m3/s)" % [info["discharge"], info["mean_discharge"]], SIM_COLOR)
	var q_obs: float = info["observed_discharge"]
	_row(_report, "Outlet discharge, historic record", "no observation" if is_nan(q_obs) else "%.0f mm (%.1f m3/s)" % [q_obs, info["mean_observed"]], OBS_COLOR)
	_label(_report, "Water balance residual of the season: %.3f mm" % info["balance_error"], 11, DIM_TEXT, true)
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


# ---------------------------------------------------------------------------------------------
# End-of-season summary
# ---------------------------------------------------------------------------------------------

## Shows the summary of the season that just ended at the top of the map area. It does not
## block: the map, the windows and Next season stay usable, and opening a window hides it.
func show_summary() -> void:
	_clear(_summary_box)
	if not sim.has_report():
		_summary_panel.visible = false
		return
	var info: Dictionary = sim.last_season()
	var outcome: Dictionary = api.outcome() if api != null else {}
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 6)
	_summary_box.add_child(head)
	var title := _label(head, "%s: season summary" % layout.season_name(info["season"], info["year"], info["start"]), 15)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_button(head, "Full report", func():
		layout.show_page("Season")
		layout.set_collapsed(false, false)
		hide_summary())
	_button(head, "Dismiss", hide_summary)
	if not outcome.is_empty():
		var rel: float = outcome["reliability"]
		var bal := _balance(outcome)
		var why: Dictionary = outcome.get("why", {})
		var parts := PackedStringArray()
		parts.append("Supply %.1f %%" % (100.0 * rel))
		if not is_nan(bal[0]):
			parts.append("balance %s%s" % ["+" if bal[0] >= 0.0 else "-", controller.meur(absf(bal[0]))])
		if not why.is_empty():
			parts.append("approval %.0f to %.0f" % [why["before"], why["after"]])
		_label(_summary_box, ", ".join(parts), 13, GOOD if rel > 0.99 else WARN, true)
		if not why.is_empty():
			var causes := _approval_causes(why, 2)
			if causes != "":
				_label(_summary_box, "Approval moved mainly by: " + causes, 12, DIM_TEXT, true)
	else:
		_label(_summary_box, "Precipitation %.0f mm (snow %.0f), melt %.0f mm, outlet discharge %.1f m3/s (model)." % [
			info["precipitation"], info["snowfall"], info["melt"], info["mean_discharge"]], 13, TEXT, true)
		for line in _visible_lines():
			_label(_summary_box, line, 12, TEXT, true)
	var messages: Array = outcome.get("messages", [])
	for m in messages.slice(0, 4):
		_label(_summary_box, m["text"], 12, ActionPanels.KIND_COLORS.get(m["kind"], TEXT), true)
	if messages.size() > 4:
		_label(_summary_box, "%d more events in the season report." % (messages.size() - 4), 12, DIM_TEXT)
	_summary_panel.visible = true


func hide_summary() -> void:
	_summary_panel.visible = false


func summary_visible() -> bool:
	return _summary_panel.visible
