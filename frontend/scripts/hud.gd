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
##
## Attention (docs/ui-design.md): the Season tab is a front page. The outcome of the season is
## ranked into stories (`season_stories`) by alert level and size; the first is the lead story with
## a headline, a deck and its place on the map (`focus_requested`, views.gd `set_focus`), then the
## key figures, the other stories, and the accounts and measurements folded below.

signal next_season_pressed
## The player asked for the introduction again (About window); main.gd opens it.
signal intro_requested
## The player asked for the guided tour (About window); main.gd starts it.
signal tour_requested
## The map should show these units in focus with a callout (empty units: clear the focus).
signal focus_requested(units: PackedInt32Array, kicker: String, line: String)
signal politics_requested  # the Politics window, after an election that needs an answer

const Style := preload("res://scripts/style.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const Language := preload("res://scripts/language.gd")
const Energy := preload("res://scripts/energy.gd")
const Food := preload("res://scripts/food.gd")
const ActionPanels := preload("res://scripts/action_panels.gd")
const DataPaths := preload("res://scripts/data_paths.gd")
const Audio := preload("res://scripts/audio.gd")
const MapDetail := preload("res://scripts/map_detail.gd")
const Chart := preload("res://scripts/chart.gd")
const Advisors := preload("res://scripts/advisors.gd")
const Licence := preload("res://scripts/licence.gd")
## Button of the season summary when an election waits for an answer.
const OFFER_TEXT := "Answer in the window Politics"
## Key figures of the front page: quantity and unit of their history charts.
const FIGURE_AXES := {
	"delivered": ["Water delivered", "% of the demand"],
	"safe": ["Safe drinking water", "% of the people"],
	"money": ["Reserve (below zero: debt)", "million EUR"],
	"approval": ["Approval", "points of 100"],
}

const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const GOOD := Style.INK
const BAD := Style.ALERT
const WARN := Style.CAUTION
const SIM_COLOR := Style.SERIES_MODEL
const OBS_COLOR := Style.SERIES_RECORD
const NOTE_COLOR := Style.INK_2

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

var season_page: VBoxContainer  # Season page of the right dock (run_panel.gd adds its strip)
var run_panel  # run_panel.gd or null
var explain  # explain.gd (chain of causes) or null
var advisors  # advisors.gd or null
var _title: Label
var _subtitle: Label
var _next_button: Button
var _report: VBoxContainer  # rebuilt on every refresh
var _daily_chart: Chart
var _history_chart: Chart
var _summary_panel: PanelContainer
var _summary_box: VBoxContainer
var _about: PanelContainer
var _about_body: VBoxContainer
var _hover_text := ""
var _safe_history := PackedFloat32Array()  # safe share of every season played (story ranking)
var _open_sections := {}  # folded sections of the front page that the player opened
var _lead := {}  # lead story of the last season
## Key figures per season played (record_season): water delivered and safe water in percent,
## reserve (negative: debt) in million EUR, approval.
var _figure_history := {"delivered": PackedFloat64Array(), "safe": PackedFloat64Array(), "money": PackedFloat64Array(), "approval": PackedFloat64Array()}
## Place names of units (sites.gd `place_of`); set by main.gd, null without settlements.
var sites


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
	# The type roles of the design system (style.gd): headings in the handwriting, text in the sans.
	return Style.label_sized(parent, text, font_size, color, wrap)


func _button(parent: Control, text: String, callback: Callable) -> Button:
	var b := Button.new()
	b.text = Style.units(text)
	b.add_theme_font_size_override("font_size", 13)
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


## A row of the report: name on the left, value on the right (wraps when long).
func _row(parent: Control, title: String, value: String, color := TEXT) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	var name_label := Style.text(row, title, "label")
	name_label.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var v := Style.text(row, value, "data", true, color)
	v.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT


func _section(parent: Control, title: String) -> void:
	Style.gap(parent, Style.SPACE_2)
	Style.text(parent, title, "kicker")
	Style.rule(parent, Style.HAIRLINE, Style.INK)


func _clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


func _build() -> void:
	# Top bar: season, date and the Next season button.
	var group: HBoxContainer = layout.top_time
	var names := VBoxContainer.new()
	names.add_theme_constant_override("separation", 0)
	group.add_child(names)
	_title = Style.text(names, "", "headline")
	_subtitle = Style.text(names, "", "small")
	_next_button = Button.new()
	_next_button.theme_type_variation = "PrimaryButton"
	_next_button.text = "Next season"
	_next_button.tooltip_text = "Play the season: the simulation runs its days, your orders take effect, and a summary follows."
	_next_button.custom_minimum_size = Vector2(0, 36)
	_next_button.pressed.connect(func(): next_season_pressed.emit())
	group.add_child(_next_button)

	# Season report, first tab of the right dock.
	var season: VBoxContainer = layout.add_page("Season")
	season_page = season
	_report = VBoxContainer.new()
	_report.add_theme_constant_override("separation", 4)
	season.add_child(_report)
	_daily_chart = Chart.new("Date", "Discharge", "m³/s", 170.0)
	_daily_chart.title = "Daily discharge at the outlet"
	_daily_chart.visible = false
	season.add_child(_daily_chart)
	_history_chart = Chart.new("Year", "Mean discharge", "m³/s", 170.0)
	_history_chart.title = "Outlet discharge per season" if dev_truth else "Your measured outlet discharge per season"
	_history_chart.visible = false
	season.add_child(_history_chart)

	# Summary of the season that just ended: top of the map area.
	var made: Array = layout.add_region_panel(false, 520, 0.6)
	_summary_panel = made[0]
	_summary_box = made[1]
	_summary_panel.visible = false

	# Status line and the About window with the technical details.
	layout.about_button.pressed.connect(toggle_about)
	_about = layout.add_window(Vector2(560, 420), Style.PAPER)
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
	var group: HBoxContainer = layout.top_figures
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
	Language.choice_into(_about_body)
	Audio.settings_into(_about_body)
	var rows := [
		["Area", "%.0f km2 in %d unit catchments, %.0f km2 of them governed by the player" % [sim.area_km2(), sim.unit_count(), sim.own_area_km2()]],
		["Weather record", period + "; simulated weather after it where the package has a climate layer"],
		["Evaporation", "%s, per unit from the daily forcing" % sim.pet_method()],
		["Model parameters", sim.params_source()],
		["Spin-up", "%d cycles of the first year%s" % [spin["cycles"], "" if spin["converged"] else " (not converged)"]],
		["Computing", _compute_text()],
		["Player actions", "towns, water demand and budget" if api != null else "none (landscape-only package)"],
		["Society model", "the catchment stands for the country; its water volumes are scaled by %.0f" % api.treasury().get("scale", 1.0) if api != null else "none"],
		["Borders", "; ".join(terrain.border_sources()) if not terrain.border_sources().is_empty() else "none in the package"],
		["Package", package_dir],
	]
	if Licence.line() != "":
		rows.append(["Licence", Licence.line()])
	for r in rows:
		_row(_about_body, r[0], r[1], TEXT)
	_label(_about_body, "The map shows only what your research and monitoring network allow; the model state underneath stays hidden. Developer mode: UPSTREAM_DEV_TRUTH=1 shows the true state in the Season tab.", 12, DIM_TEXT, true)
	_compute_choice(_about_body)
	var again := HBoxContainer.new()
	_about_body.add_child(again)
	_button(again, "Show the introduction", func():
		toggle_about()
		intro_requested.emit())
	if explain != null:
		_button(again, "Start the guided tour", func():
			toggle_about()
			tour_requested.emit())
	_fill_map_detail()


## "Map detail" in the About window when the map comes in more than one unit size (map_detail.gd):
## the detail in play and a button per other detail that remembers it and restarts the game.
func _fill_map_detail() -> void:
	var list := MapDetail.variants(package_dir)
	if list.size() < 2:
		return
	Style.gap(_about_body, Style.SPACE_2)
	_label(_about_body, "Map detail", 15)
	for v in list:
		var playing: bool = v["dir"] == package_dir.simplify_path()
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", Style.SPACE_2)
		_about_body.add_child(row)
		var text := _label(row, "%s: %s" % [MapDetail.label(v), MapDetail.summary(v)], 13, TEXT if playing else DIM_TEXT, true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		if playing:
			_label(row, "in play", 13, DIM_TEXT)
		else:
			var detail := MapDetail.detail_of(list, v["dir"])
			_button(row, "Restart with it", func():
				MapDetail.remember(detail)
				OS.set_restart_on_exit(true, OS.get_cmdline_args())
				get_tree().quit(0))
	_label(_about_body, "The choice is remembered for the next start; the season you are in is not kept.", 12, DIM_TEXT, true)


## The computing path of the About window: where the previews run and with how many members.
func _compute_text() -> String:
	var c: Dictionary = sim.compute_info()
	var text: String = c.get("label", "Computing on the CPU")
	if api != null:
		text += "; previews with %d members" % int(c.get("members", 0))
	return text + " (%s)" % c.get("reason", "")


const COMPUTE_CHOICES := [["auto", "Automatic"], ["gpu", "Graphics card (GPU)"], ["cpu", "Processor (CPU)"]]

## The setting of the computing path, saved for the next start.
func _compute_choice(parent: Control) -> void:
	var c: Dictionary = sim.compute_info()
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	Style.text(row, "Previews at the next start", "label")
	var options := OptionButton.new()
	options.add_theme_font_size_override("font_size", 13)
	for i in COMPUTE_CHOICES.size():
		options.add_item(COMPUTE_CHOICES[i][1])
		options.set_item_metadata(i, COMPUTE_CHOICES[i][0])
		if COMPUTE_CHOICES[i][0] == c.get("saved", "auto"):
			options.select(i)
	options.item_selected.connect(_on_compute_selected.bind(options))
	row.add_child(options)
	var note := "The seasons always run on the processor, with the same results on every computer. Automatic takes the graphics card for the previews when they are faster or larger there."
	if str(c.get("environment", "")) != "":
		note += " UPSTREAM_COMPUTE=%s overrides the setting." % c["environment"]
	_label(parent, note, 12, DIM_TEXT, true)


func _on_compute_selected(i: int, options: OptionButton) -> void:
	sim.set_compute_setting(str(options.get_item_metadata(i)))


# ---------------------------------------------------------------------------------------------
# Season loop
# ---------------------------------------------------------------------------------------------

## Stores the last season in the history charts.
func record_season() -> void:
	history.append(sim.last_season())
	if api != null:
		var outcome: Dictionary = api.outcome()
		_safe_history.append(float(outcome.get("safe_share", 1.0)))
		# The key figures of every season, for their history charts (a click on a figure).
		var bal := _balance(outcome)
		var why: Dictionary = outcome.get("why", {})
		_figure_history["delivered"].append(100.0 * float(outcome.get("reliability", NAN)))
		_figure_history["safe"].append(100.0 * float(outcome.get("safe_share", NAN)))
		_figure_history["money"].append(-bal[1] if not is_nan(bal[1]) else NAN)
		_figure_history["approval"].append(float(why.get("after", NAN)))
	# The player's own reading of the outlet discharge (NaN: not measured), for the chart.
	var reading := _outlet_reading()
	measured_history.append(reading[0] if reading[1] >= KIND_ESTIMATED else NAN)


## What a save keeps of the report windows: the seasons of the history charts and the sections the
## player has opened (saves.gd; given back by `restore_state`).
func save_state() -> Dictionary:
	return {"history": history, "measured": measured_history, "safe": _safe_history, "figures": _figure_history, "open": _open_sections}


func restore_state(state: Dictionary) -> void:
	history.assign(state.get("history", []))
	measured_history = state.get("measured", PackedFloat32Array())
	_safe_history = state.get("safe", PackedFloat32Array())
	_figure_history.merge(state.get("figures", {}), true)
	_open_sections = state.get("open", {})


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
	_title.text = Style.units(layout.season_name(sim.current_season(), sim.current_year(), sim.current_date()))
	if sim.can_advance():
		_subtitle.text = Style.units("Next turn starts %s" % sim.current_date())
		_subtitle.tooltip_text = "One turn is one season."
		_subtitle.mouse_filter = Control.MOUSE_FILTER_STOP
	else:
		_subtitle.text = "End of the weather data reached."
	_next_button.disabled = not sim.can_advance()
	if run_panel != null:
		_refresh_run()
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

## The run (run_panel.gd): its strip; a run that has ended stops the seasons; a sandbox or free play
## is named next to the date.
func _refresh_run() -> void:
	run_panel.refresh()
	var s: Dictionary = api.run_status()
	if s.get("phase", "") == "ended":
		_next_button.disabled = true
		_subtitle.text = "The run is over"
	elif s.get("no_loss", false):
		_subtitle.text = "Sandbox" if s["mode"] == "sandbox" else "Free play"
		_subtitle.add_theme_color_override("font_color", Style.CAUTION)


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
	var outcome: Dictionary = api.outcome() if api != null else {}
	if api == null:
		_label(_report, layout.season_name(info["season"], info["year"], info["start"]), 16)
		_label(_report, "%s to %s, %d days" % [info["start"], info["end"], info["days"]], 12, DIM_TEXT)
		_refresh_simulated(info)
		return
	var stories := season_stories()
	_lead = stories[0] if not stories.is_empty() else {}
	_front_masthead(info)
	if not _lead.is_empty():
		_lead_story(_report, _lead)
	_figures(outcome)
	if advisors != null:
		advisors.fill(_report, refresh)
	if stories.size() > 1:
		_section(_report, "Also this season")
		for story in stories.slice(1, 7):
			_brief(_report, story)
	# Every message of the season, folded (the briefs above group them).
	var messages: Array = outcome.get("messages", []).filter(func(m): return m["kind"] != "shortage")
	if messages.size() > 2 or stories.size() > 7:
		var all := _fold(_report, "messages", "All messages of the season (%d)" % (messages.size() + maxi(stories.size() - 7, 0)))
		if all != null:
			for story in stories.slice(7):
				Style.text(all, story["headline"], "small", true)
			for m in messages:
				Style.text(all, str(m["text"]), "small", true)
	# Progressive disclosure: the accounts and the measurements are folded.
	var accounts := _fold(_report, "accounts", "The accounts")
	if accounts != null:
		_accounts(accounts, outcome)
	var measured := _fold(_report, "measurements", "Your measurements")
	if measured != null:
		var hints := PackedStringArray()
		for m in _measurements():
			_row(measured, m[0], m[1], m[2])
			if m[3] != "":
				hints.append(m[3])
		if not hints.is_empty():
			var text := "; ".join(hints) + "."
			Style.text(measured, text.substr(0, 1).to_upper() + text.substr(1), "small", true)
	var seen := _visible_lines()
	if not seen.is_empty():
		_section(_report, "Seen from the ground")
		for line in seen:
			Style.text(_report, line, "body", true)
	_history_chart.clear_series()
	_history_chart.add_line(_season_times(), measured_history, SIM_COLOR, "", 2.0, true, _season_names())
	_history_chart.visible = _valid_count(measured_history) >= 2


## Head of the front page: "Season report" lettered by hand, the season and its dates between rules.
func _front_masthead(info: Dictionary) -> void:
	var name := Style.text(_report, "Season report", "headline")
	name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	Style.rule(_report, Style.RULE_HEAVY, Style.INK, true)
	var line := HBoxContainer.new()
	_report.add_child(line)
	var season := Style.text(line, layout.season_name(info["season"], info["year"], info["start"]), "kicker", false, Style.INK)
	season.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	Style.text(line, "%s to %s · season report no. %d" % [_short_date(info["start"]), _short_date(info["end"]), history.size()], "kicker")
	Style.rule(_report, Style.HAIRLINE, Style.INK)
	Style.gap(_report, Style.SPACE_1)


## "1 Dec" from "1950-12-01".
static func _short_date(date: String) -> String:
	var months := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
	var parts := date.split("-")
	if parts.size() != 3:
		return date
	return "%d %s" % [int(parts[2]), months[clampi(int(parts[1]) - 1, 0, 11)]]


## The lead story: level kicker, headline, deck and the link to its place on the map.
func _lead_story(parent: Control, story: Dictionary) -> void:
	var level: int = story["level"]
	var kicker: String = Style.level_word(level)
	kicker = (kicker + " · " if kicker != "" else "") + str(story["kicker"])
	Style.text(parent, kicker, "kicker", false, Style.level_color(level) if level >= Style.Level.CAUTION else Style.INK_2)
	Style.text(parent, story["headline"], "headline", true)
	if story["deck"] != "":
		Style.text(parent, story["deck"], "deck", true)
	var units: PackedInt32Array = story["units"]
	if not units.is_empty():
		var link := Button.new()
		link.theme_type_variation = "LinkLikeButton"
		link.text = Style.units("Show on the map: %s" % story["place"] if story["place"] != "" else "Show on the map")
		link.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		link.pressed.connect(func(): focus_requested.emit(units, story["kicker"], story["callout"]))
		parent.add_child(link)
	_class_mark(parent, story)
	_why_link(parent, story)


## Connects the chain of causes and the advisors (main.gd).
func attach_explain(p_explain) -> void:
	explain = p_explain
	advisors = Advisors.new(api, explain)


## The mark of the rule behind a message on damages (class_mark.gd).
func _class_mark(parent: Control, story: Dictionary) -> void:
	if story["kicker"] == "Flood":
		ClassMark.add(parent, "flood_damage")
	elif story["kicker"] == "Hazard":
		ClassMark.add(parent, "works_damage")


## A link "Why?" under a story that the chain of causes explains.
func _why_link(parent: Control, story: Dictionary) -> void:
	var id: String = story.get("cause", "")
	if id == "" or explain == null or not explain.has_cause(id):
		return
	var link := Button.new()
	link.theme_type_variation = "LinkLikeButton"
	link.text = "Why?"
	link.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	link.pressed.connect(func():
		hide_summary()
		explain.open(id))
	parent.add_child(link)
	var target: String = {"transport": "transport:", "avalanche": "danger:"}.get(id, "")
	if target != "":
		var map := Button.new()
		map.name = "ToMap"
		map.theme_type_variation = "LinkLikeButton"
		map.text = "Show on the map"
		map.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		map.pressed.connect(func():
			hide_summary()
			explain.open_target(target))
		parent.add_child(map)


## Key figures in a 2 x 2 grid: serif numerals, coloured only past an alert threshold, with the
## change against the season before.
func _figures(outcome: Dictionary) -> void:
	if outcome.is_empty():
		return
	_section(_report, "The figures")
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	grid.add_theme_constant_override("v_separation", Style.SPACE_2)
	_report.add_child(grid)
	var rel: float = outcome["reliability"]
	var safe: float = outcome["safe_share"]
	_figure(grid, "Water delivered", "%.1f %%" % (100.0 * rel), "of the demand", _share_level(rel), "delivered")
	var before := _safe_history[_safe_history.size() - 2] if _safe_history.size() >= 2 else NAN
	var safe_note := "of the people" if is_nan(before) or absf(safe - before) < 0.0005 else "%+.1f points" % (100.0 * (safe - before))
	_figure(grid, "Safe drinking water", "%.0f %%" % (100.0 * safe), safe_note, _share_level(safe), "safe")
	var bal := _balance(outcome)
	if not is_nan(bal[0]):
		var debt: float = bal[1]
		_figure(grid, "Debt" if debt > 0.0 else "Reserve", controller.meur(absf(debt)), "%s%s this season" % ["+" if bal[0] >= 0.0 else "-", controller.meur(absf(bal[0]))], Style.Level.NOTICE, "money")
	var why: Dictionary = outcome.get("why", {})
	if not why.is_empty():
		var after: float = why["after"]
		_figure(grid, "Approval", "%.0f" % after, "%+.0f since last season" % (after - float(why["before"])), Style.Level.CAUTION if after < 40.0 else Style.Level.NOTICE, "approval")


## A key figure; a click opens its history over the seasons played as an enlarged, zoomable chart
## (`key` of FIGURE_AXES).
func _figure(grid: GridContainer, name: String, value: String, note: String, level: int, key := "") -> void:
	var panel := PanelContainer.new()
	panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var calm := Style.ink_box(Color.TRANSPARENT, Color.TRANSPARENT, 0.0, Style.InkBox.Edge.NONE, 3)
	var lit := Style.ink_box(Style.PAPER_SUNK, Color.TRANSPARENT, 0.0, Style.InkBox.Edge.NONE, 3, true)
	panel.add_theme_stylebox_override("panel", calm)
	grid.add_child(panel)
	var cell := VBoxContainer.new()
	cell.add_theme_constant_override("separation", 0)
	cell.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_child(cell)
	Style.text(cell, name, "kicker")
	Style.text(cell, value, "figure", false, Style.level_color(level) if level >= Style.Level.CAUTION else Style.INK)
	Style.text(cell, note, "small")
	for label in cell.get_children():
		label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if key == "" or not _figure_history.has(key):
		return
	panel.mouse_filter = Control.MOUSE_FILTER_STOP
	panel.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	panel.tooltip_text = "Click: %s over the seasons played, enlarged" % name.to_lower()
	panel.mouse_entered.connect(func(): panel.add_theme_stylebox_override("panel", lit))
	panel.mouse_exited.connect(func(): panel.add_theme_stylebox_override("panel", calm))
	panel.gui_input.connect(func(e: InputEvent):
		if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
			open_figure(key))


## The history of a key figure as an enlarged chart (Chart.enlarge); UPSTREAM_FIGURE=key opens it
## in screenshot runs.
func open_figure(key: String) -> void:
	if not FIGURE_AXES.has(key):
		return
	var quantity: String = FIGURE_AXES[key][0]
	var unit: String = FIGURE_AXES[key][1]
	var values: PackedFloat64Array = _figure_history.get(key, PackedFloat64Array())
	var chart := Chart.new("Season", quantity, unit, 400.0)
	chart.min_x_span = 1.0
	chart.add_line(_season_times(), values, Style.SERIES_PLAYER, quantity, 2.0, true, _season_names())
	if key in ["delivered", "safe"]:
		chart.y_include = PackedFloat64Array([100.0])
	Chart.enlarge(chart, quantity, get_tree())


## Alert level of a share that should be 100 %: caution below 99 %, critical below 90 %.
static func _share_level(share: float) -> int:
	if share < 0.9:
		return Style.Level.CRITICAL
	if share < 0.99:
		return Style.Level.CAUTION
	return Style.Level.NOTICE


## A story in brief: a marker of its level, the headline in bold sans and the deck.
func _brief(parent: Control, story: Dictionary) -> void:
	var level: int = story["level"]
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_2)
	parent.add_child(row)
	var mark := ColorRect.new()
	mark.custom_minimum_size = Vector2(3, 0)
	mark.color = Style.level_color(level) if level >= Style.Level.CAUTION else (Style.INK if level == Style.Level.NOTICE else Style.RULE)
	row.add_child(mark)
	var text := VBoxContainer.new()
	text.add_theme_constant_override("separation", 0)
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(text)
	Style.text(text, story["headline"], "data", true, Style.INK if level >= Style.Level.NOTICE else Style.INK_2)
	if story["deck"] != "":
		Style.text(text, story["deck"], "small", true)
	_class_mark(text, story)
	_why_link(text, story)
	Style.gap(parent, Style.SPACE_1)


## A folded section: a quiet toggle button; returns the box to fill when open, else null.
func _fold(parent: Control, key: String, title: String) -> VBoxContainer:
	var open: bool = _open_sections.get(key, false)
	Style.gap(parent, Style.SPACE_1)
	var toggle := Button.new()
	toggle.theme_type_variation = "QuietButton"
	toggle.alignment = HORIZONTAL_ALIGNMENT_LEFT
	toggle.text = Style.units("%s  %s" % ["▾" if open else "▸", title])
	toggle.pressed.connect(func():
		_open_sections[key] = not open
		refresh())
	parent.add_child(toggle)
	Style.rule(parent)
	if not open:
		return null
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 2)
	parent.add_child(box)
	return box


## Revenue and the mandatory costs of the season (the Budget window has all lines).
func _accounts(box: VBoxContainer, outcome: Dictionary) -> void:
	var b: Dictionary = outcome.get("budget", {})
	if b.is_empty():
		return
	_row(box, "Revenue", "+" + controller.meur(b["tax"] + b["tariff"]))
	for line in ActionPanels.mandatory_lines(b, api.treasury()):
		if absf(line[1]) >= 0.005:
			_row(box, line[0], "-" + controller.meur(absf(line[1])))
	var bal := _balance(outcome)
	if not is_nan(bal[0]):
		_row(box, "Balance of the season", "%s%s" % ["+" if bal[0] >= 0.0 else "-", controller.meur(absf(bal[0]))])
		_row(box, "Treasury", _money(bal[1]))
	var why: Dictionary = outcome.get("why", {})
	var causes := _approval_causes(why, 3) if not why.is_empty() else ""
	if causes != "":
		Style.text(box, "Approval moved by: " + causes, "small", true)


# ---------------------------------------------------------------------------------------------
# Stories of the season (attention ranking)
# ---------------------------------------------------------------------------------------------

## The outcome of the last season as stories, most important first: {level (Style.Level), score,
## kicker, headline, deck, units (PackedInt32Array, the place on the map), place, callout}. Ranked
## by level, then by size; a problem that persists unchanged counts half, so news leads.
func season_stories() -> Array:
	var out := []
	if api == null or not sim.has_report():
		return out
	var outcome: Dictionary = api.outcome()
	if outcome.is_empty():
		return out
	var units: Array = outcome.get("units", [])
	# Day Zero of the capital.
	var cap: Dictionary = outcome.get("capital", {})
	var countdown: float = cap.get("countdown_days", -1.0)
	if countdown >= 0.0:
		var u := int(cap["unit"])
		out.append(_story(Style.Level.CRITICAL, 10.0, "Water supply", "Day Zero in %d days" % roundi(countdown),
			"The stored water of the largest town runs out at this rate; it holds %.1f million m3." % (float(cap["reserve_m3"]) / 1e6),
			PackedInt32Array([u]), "Day Zero in %d days" % roundi(countdown), "shortage:%d" % u))
	# Shortfalls of a sector.
	var short_units := []
	for e in units:
		if float(e["requested_m3"]) > 0.0 and float(e["reliability"]) < 0.99:
			short_units.append(e)
	short_units.sort_custom(func(a, b): return float(a["reliability"]) < float(b["reliability"]))
	var worst := PackedInt32Array()
	for e in short_units.slice(0, 3):
		worst.append(int(e["unit"]))
	for sector in outcome.get("sectors", []):
		var rel: float = sector["reliability"]
		if float(sector["requested_m3"]) <= 0.0 or rel >= 0.99:
			continue
		var reasons: Array = sector.get("reasons", [])
		var why_text: String = str(reasons[0]["text"]) if not reasons.is_empty() else ""
		var place := _place(worst[0]) if not worst.is_empty() else ""
		out.append(_story(_share_level(rel), 1.0 - rel, "Water supply",
			"%s received %.0f %% of their water" % [_sector_subject(sector["name"]), 100.0 * rel],
			why_text if why_text != "" else "%.0f of %.0f thousand m3 delivered." % [float(sector["delivered_m3"]) / 1000.0, float(sector["requested_m3"]) / 1000.0],
			worst, "%s: %.0f %% of its demand delivered" % [place if place != "" else "Worst unit", 100.0 * float(short_units[0]["reliability"])] if not short_units.is_empty() else "",
			"shortage" if worst.size() != 1 else "shortage:%d" % worst[0]))
	# Unsafe drinking water.
	var safe: float = outcome.get("safe_share", 1.0)
	if safe < 0.995:
		# The largest untreated supplies first: they are where the most people drink.
		var raw := []
		for e in units:
			if e.get("treatment", "") == "none" and float(e["requested_m3"]) > 0.0:
				raw.append(e)
		raw.sort_custom(func(a, b): return float(a["requested_m3"]) > float(b["requested_m3"]))
		var untreated := PackedInt32Array()
		for e in raw:
			untreated.append(int(e["unit"]))
		var before := _safe_history[_safe_history.size() - 2] if _safe_history.size() >= 2 else NAN
		var persisting := not is_nan(before) and absf(safe - before) < 0.005
		var deck := "Safe drinking water for %.0f %% of the people." % (100.0 * safe)
		if not untreated.is_empty():
			deck += " The public supply of %d unit%s is not treated; a drinking-water plant (Plant tool) disinfects it." % [untreated.size(), "" if untreated.size() == 1 else "s"]
		var unsafe := roundi(100.0 * (1.0 - safe))
		out.append(_story(_share_level(safe), (1.0 - safe) * (0.5 if persisting else 1.0), "Drinking water",
			"%d in 100 people drink unsafe water" % unsafe, deck, untreated.slice(0, 6),
			"untreated public supply" if not untreated.is_empty() else "", "disease"))
	# Approval.
	var why: Dictionary = outcome.get("why", {})
	if not why.is_empty():
		var delta: float = float(why["after"]) - float(why["before"])
		if absf(delta) >= 3.0:
			out.append(_story(Style.Level.CAUTION if delta < 0.0 else Style.Level.NOTICE, absf(delta) / 100.0, "Politics",
				"Approval %s from %.0f to %.0f" % ["falls" if delta < 0.0 else "rises", why["before"], why["after"]],
				"Mainly: " + _approval_causes(why, 3) + ".", PackedInt32Array(), "", "approval"))
	# Ecological status, only when a reach changed its class (energy.gd).
	var eco: Dictionary = api.ecology_status()
	for b in Energy.river_briefs(eco):
		var worse: bool = b[3]
		var reaches := PackedInt32Array()
		for u in b[4]:
			reaches.append(int(u))
		out.append(_story(Style.Level.CAUTION if worse else Style.Level.NOTICE, 0.03 if worse else 0.01,
			"Rivers", b[1], b[2], reaches.slice(0, 6), ""))
	# Energy, only when it matters (energy.gd): the mix the player moved, rivers under strain
	# below the plants, the hydropower the laws cost.
	for b in Energy.briefs(api.energy_status()):
		var stressed: bool = b[0] == "RIVERS"
		out.append(_story(Style.Level.CAUTION if stressed else Style.Level.NOTICE, 0.05 if stressed else 0.001,
			String(b[0]).capitalize(), b[1], b[2], PackedInt32Array(), ""))
	# Food, only in a harvest year with a price spike or a poor or good harvest (food.gd).
	for b in Food.briefs(api.food_status()):
		var worse: bool = b[3]
		out.append(_story(Style.Level.CAUTION if worse else Style.Level.NOTICE, 0.04 if worse else 0.005,
			"Food", b[1], b[2], PackedInt32Array(), ""))
	# Messages of the season: shortages are told above, the rest as briefs; many messages of one
	# kind (floods in many units on a country map) make one brief, the rest wait in the fold
	# "All messages of the season".
	var by_kind := {}
	var order: Array[String] = []
	for m in outcome.get("messages", []):
		var kind: String = m["kind"]
		if kind == "shortage":
			continue
		if not by_kind.has(kind):
			by_kind[kind] = []
			order.append(kind)
		by_kind[kind].append(str(m["text"]))
	for kind in order:
		var cause: String = {"flood": "flood", "health": "disease", "blackout": "outage", "transport": "transport", "avalanche": "avalanche"}.get(kind, "")
		var level := Style.Level.NOTE
		if kind in ["day_zero", "health"]:
			level = Style.Level.CRITICAL
		elif kind in ["flood", "flash_flood", "turbidity", "hazard", "blackout", "transport", "avalanche"]:
			level = Style.Level.CAUTION
		elif kind in ["finished", "research", "law", "politics"]:
			level = Style.Level.NOTICE
		var texts: Array = by_kind[kind]
		if texts.size() <= 2:
			for t in texts:
				out.append(_story(level, 0.0, kind.capitalize(), t, "", PackedInt32Array(), "", cause))
		else:
			out.append(_story(level, 0.01 * texts.size(), kind.capitalize(), "%d %s messages this season" % [texts.size(), kind.replace("_", " ")],
				"%s; and %d more in All messages below." % [texts[0].trim_suffix("."), texts.size() - 1], PackedInt32Array(), "", cause))
	out.sort_custom(func(a, b): return a["level"] > b["level"] or (a["level"] == b["level"] and a["score"] > b["score"]))
	if out.is_empty() or out[0]["level"] < Style.Level.NOTICE:
		var rel: float = outcome["reliability"]
		out.push_front(_story(Style.Level.NOTICE, 0.0, "The season", "A quiet season",
			"%.1f %% of the water demand delivered; safe drinking water for %.0f %% of the people." % [100.0 * rel, 100.0 * safe],
			PackedInt32Array(), ""))
	return out


func _story(level: int, score: float, kicker: String, headline: String, deck: String, units: PackedInt32Array, callout: String, cause := "") -> Dictionary:
	var place := _place(units[0]) if not units.is_empty() else ""
	var where := place
	if units.size() > 1:
		where += " and %d more unit%s" % [units.size() - 1, "" if units.size() == 2 else "s"]
	if deck != "":
		deck = deck.substr(0, 1).to_upper() + deck.substr(1)
	return {"cause": cause, "level": level, "score": score, "kicker": kicker, "headline": headline, "deck": deck,
		"units": units, "place": place, "callout": (where + ": " + callout) if place != "" and callout != "" and not callout.begins_with(place) else callout}


## A unit as the player knows it: its town, else "Unit N near <town>", else "Unit N".
func _place(unit: int) -> String:
	var name: String = sites.place_of(unit) if sites != null else ""
	if name.begins_with("near "):
		return "Unit %d %s" % [unit, name]
	return name if name != "" else "Unit %d" % unit


## Subject of a sector in a headline ("Farms", "Households").
static func _sector_subject(name: String) -> String:
	match name:
		"Agriculture":
			return "Farms"
		"Industry and services":
			return "Industry and services"
		"Livestock":
			return "Livestock farms"
	return name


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
	_history_chart.title = "Outlet discharge per season"
	_season_history_lines("Model")
	_history_chart.visible = history.size() >= 2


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
	var observed: PackedFloat64Array = Chart.floats(sim.daily_observed())
	var simulated: PackedFloat64Array = Chart.floats(sim.daily_discharge())
	var days := PackedFloat64Array()
	for i in maxi(observed.size(), simulated.size()):
		days.append(Chart.year_of_date(info["start"], i + 0.5))
	_daily_chart.title = "Daily discharge at the outlet, %s" % layout.season_name(info["season"], info["year"], info["start"]).to_lower()
	_daily_chart.clear_series()
	_daily_chart.add_line(days, observed, OBS_COLOR, "Gauge record")
	_daily_chart.add_line(days, simulated, SIM_COLOR, "Simulated")
	_season_history_lines("Simulated")


## Times (middle of each season, in years) and names of the seasons in the history.
func _season_times() -> PackedFloat64Array:
	var out := PackedFloat64Array()
	for h in history:
		out.append(Chart.year_of_date(h["start"], 45.0))
	return out


func _season_names() -> PackedStringArray:
	var out := PackedStringArray()
	for h in history:
		out.append(layout.season_name(h["season"], h["year"], h["start"]))
	return out


## The history chart with the gauge record and the simulated season means (landscape-only
## package and developer mode).
func _season_history_lines(model_name: String) -> void:
	var sim_hist := PackedFloat64Array()
	var obs_hist := PackedFloat64Array()
	for h in history:
		sim_hist.append(h["mean_discharge"])
		obs_hist.append(h["mean_observed"])
	_history_chart.clear_series()
	_history_chart.add_line(_season_times(), obs_hist, OBS_COLOR, "Gauge record", 2.0, false, _season_names())
	_history_chart.add_line(_season_times(), sim_hist, SIM_COLOR, model_name, 2.0, false, _season_names())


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
	var season: String = layout.season_name(info["season"], info["year"], info["start"])
	if api == null:
		Style.text(_summary_box, season + " · the season in the model", "kicker")
		Style.text(_summary_box, "Precipitation %.0f mm (snow %.0f), melt %.0f mm, outlet discharge %.1f m3/s." % [
			info["precipitation"], info["snowfall"], info["melt"], info["mean_discharge"]], "body", true)
		for line in _visible_lines():
			Style.text(_summary_box, line, "small", true)
		_summary_buttons()
		_summary_panel.visible = true
		Audio.cue("page")
		return
	# The front-page teaser: the lead story of the season and its place on the map.
	var stories := season_stories()
	var lead: Dictionary = stories[0]
	var level: int = lead["level"]
	var word := Style.level_word(level)
	Style.text(_summary_box, "%s%s · %s" % [word + " · " if word != "" else "", season, lead["kicker"]], "kicker", false,
		Style.level_color(level) if level >= Style.Level.CAUTION else Style.INK_2)
	Style.text(_summary_box, lead["headline"], "title", true)
	if lead["deck"] != "":
		Style.text(_summary_box, lead["deck"], "small", true)
	_class_mark(_summary_box, lead)
	var more := stories.size() - 1
	if more > 0:
		Style.text(_summary_box, "%d more stor%s in the season report." % [more, "y" if more == 1 else "ies"], "caption")
	_summary_buttons()
	_summary_panel.visible = true
	Audio.cue("warn" if level >= Style.Level.CRITICAL else "page")
	focus_requested.emit(lead["units"], lead["kicker"], lead["callout"])


func _summary_buttons() -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_2)
	_summary_box.add_child(row)
	# An election that waits for an answer: one way to the window Politics (politics.gd).
	if api != null and api.treasury().get("offers", 0) > 0:
		var answer := Button.new()
		answer.text = OFFER_TEXT
		answer.pressed.connect(func():
			hide_summary()
			politics_requested.emit())
		row.add_child(answer)
	var read := Button.new()
	read.theme_type_variation = "LinkLikeButton"
	read.text = "Read the season report"
	read.pressed.connect(func():
		layout.show_page("Season")
		layout.set_collapsed(false, false)
		hide_summary())
	row.add_child(read)
	var dismiss := Button.new()
	dismiss.theme_type_variation = "LinkLikeButton"
	dismiss.text = "Dismiss"
	dismiss.pressed.connect(dismiss_summary)
	row.add_child(dismiss)


func hide_summary() -> void:
	_summary_panel.visible = false


func dismiss_summary() -> void:
	hide_summary()
	focus_requested.emit(PackedInt32Array(), "", "")


func summary_visible() -> bool:
	return _summary_panel.visible
