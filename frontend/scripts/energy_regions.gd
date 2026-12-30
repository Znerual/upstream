extends RefCounted
## Section "Federal states and borders" of the Energy window: the electricity of every federal state over the last four seasons, the net
## flow over every border, and the states as colours on the map. All figures come from `UpstreamActions.power_regions`
## (`sim/upstream-godot/src/power_regions.rs`); what they mean and what was tested: docs/modules/power.md, section 7.

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Parts := preload("res://scripts/panel_parts.gd")
const Economy := preload("res://scripts/economy.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const MAP := "energy_regions"  # owner of the colours on the map (views.gd set_find)
const COLUMNS := [["demand", "Consumption"], ["hydro", "Hydropower"], ["wind_solar", "Wind, solar"], ["thermal", "Thermal"], ["other", "Biomass, other"], ["surplus", "Balance"]]
const NAME_WIDTH := 130.0
## The grid inside the country as history and as quoted figures (docs/modules/power.md, section 5): nothing of it is simulated. They are
## shown from the year after the last figure, so that the player reads nothing from the future.
const LINES_FROM := 2026
const SALZBURG_LINE := "The 380 kV line from St. Peter to the Tauern substation is 128 km long and cost about 1,000 million EUR. It has been in full service since April 2025 and closed a gap in the 380 kV ring (APG, BMWET)."
const CONGESTION := "Congestion on the lines inside the country is not simulated. Measures against congestion cost 29 million EUR in 2016, 149 million EUR in 2019 and 89 million EUR in 2025 (ENTSO-E Transparency Platform). Power plants were redispatched on 215 days in 2025, the largest part of it for German operators (APG)."
const FIGURE_WIDTH := 96.0

var api  # UpstreamActions or null
var views  # views.gd
var map_on := false
var _panels
var _chip: Control
var _chip_low: Label
var _chip_high: Label


func setup(p_api, p_views, layout) -> void:
	api = p_api
	views = p_views
	if layout == null or not on():
		return
	var made: Array = layout.add_region_panel(false, 0, 0.3)
	_chip = made[0]
	_chip.visible = false
	Style.text(made[1], "Electricity balance by federal state", "title")
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_1)
	made[1].add_child(row)
	_chip_low = Style.text(row, "", "small")
	var key := Economy.ColourKey.new()
	key.ramp = _ramp()
	key.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(key)
	_chip_high = Style.text(row, "", "small")
	var actions := Parts.actions(made[1])
	Parts.button(actions, "Back to the table", func():
		if _panels != null:
			_panels.open_window("energy"))
	Parts.hide(actions, clear_map)
	views.find_changed.connect(func(by: String):
		if by != MAP:
			map_on = false
			_chip.visible = false)


## The region has the tables and the package holds the whole country.
func on() -> bool:
	return api != null and not api.power_unit_states().is_empty()


## Need is red, surplus blue.
static func _ramp() -> Array:
	return Style.RAMP_DIVERGING


func fill(panels, body: VBoxContainer) -> void:
	_panels = panels
	if api == null:
		return
	var r: Dictionary = api.power_regions()
	if not r.get("available", false):
		return
	body.add_child(HSeparator.new())
	Style.text(body, "Federal states and borders", "title")
	_states(body, r)
	_borders(body, r)
	_lines(body, r)


func _states(body: VBoxContainer, r: Dictionary) -> void:
	if r["states"].is_empty():
		match r.get("states_missing", ""):
			"seasons":
				_note(body, "The federal states follow after four seasons.")
			"before":
				_note(body, "The energy balances of the federal states name the sources from %d on. Earlier years are not shown." % r["first_year"])
			"after":
				_note(body, "The energy balances of the federal states end in %d. A forecast of the shares missed two of its seven tests, so later years are not shown." % r["last_year"])
		return
	_note(body, "GWh over the last four seasons. The states share the figures of your country as in the energy balance of the year (Statistik Austria). Your own plants count in their state.")
	ClassMark.add(body, "power_states")
	var head := _line(body)
	_cell(head, "State", NAME_WIDTH, true)
	for c in COLUMNS:
		_cell(head, c[1], FIGURE_WIDTH, true)
	Language.add_names(PackedStringArray(r["states"].map(func(s): return s["name"])))
	for s in r["states"]:
		var row := _line(body)
		row.name = "State" + str(body.get_child_count())
		_cell(row, s["name"], NAME_WIDTH)
		for c in COLUMNS:
			var signed: bool = c[0] == "surplus"
			_cell(row, ("+" if signed and s[c[0]] >= 0.5 else "") + Style.grouped(s[c[0]]), FIGURE_WIDTH)
	_note(body, "Balance: generation less consumption. A minus means that the state takes electricity from others.")
	if _chip != null:
		var b := Parts.button(body, "Show the balance on the map", func():
			panels_close()
			show_map())
		b.name = "ShowStates"
		b.tooltip_text = "Colours every region of the map by its state. The window closes; a note on the map leads back."


func _borders(body: VBoxContainer, r: Dictionary) -> void:
	if r["borders"].is_empty():
		_note(body, "The record of the flows over the borders begins in %d." % r["first_border_year"])
		return
	Style.text(body, "Flow over the borders", "label")
	var head := _line(body)
	_cell(head, "Border", NAME_WIDTH, true)
	_cell(head, "Last season", FIGURE_WIDTH, true)
	_cell(head, "Four seasons", FIGURE_WIDTH, true)
	for b in r["borders"]:
		var row := _line(body)
		_cell(row, b["name"], NAME_WIDTH)
		_cell(row, _flow(b["season"]), FIGURE_WIDTH)
		_cell(row, _flow(b["year"]) if b.has("year") else "", FIGURE_WIDTH)
	_note(body, "Net flow in GWh, plus into the country, minus out of it. Gases of the steelworks are not counted as import here. An estimate: in the years up to %d a season is about 290 GWh off at each border, later more. Single hours, full lines and the flow between states are not simulated." % r["last_border_year"])


## The lines inside the country, once the last season played lies after the figures.
func _lines(body: VBoxContainer, r: Dictionary) -> void:
	if r["year"] < LINES_FROM:
		return
	Style.text(body, "Lines inside the country", "label")
	_note(body, SALZBURG_LINE)
	_note(body, CONGESTION)
	ClassMark.add(body, "grid_history")


func panels_close() -> void:
	if _panels != null:
		_panels._close_window()


## Largest balance of a state, GWh.
static func largest(states: Array) -> float:
	return states.reduce(func(top, s): return maxf(top, absf(s["surplus"])), 0.0)


## Place of a balance on the ramp of the map: 0.1 the largest surplus, 0.55 none, 1 the largest need.
static func shade(surplus: float, top: float) -> float:
	return 0.55 - 0.45 * clampf(surplus / top, -1.0, 1.0) if top > 0.0 else 0.55


func show_map() -> void:
	var states: Array = api.power_regions().get("states", [])
	var top := largest(states)
	if top <= 0.0:
		clear_map()
		return
	var units: PackedInt32Array = api.power_unit_states()
	var severity := PackedFloat32Array()
	severity.resize(units.size())
	var unknown := PackedByteArray()
	unknown.resize(units.size())
	for u in units.size():
		severity[u] = shade(states[units[u]]["surplus"], top) if units[u] >= 0 else 0.0
	views.set_find(severity, unknown, true, MAP, _ramp())
	map_on = true
	_chip_low.text = Style.units("+%s GWh" % Style.grouped(top))
	_chip_high.text = Style.units("%s GWh" % Style.grouped(-top))
	_chip.visible = true


func clear_map() -> void:
	map_on = false
	if _chip != null:
		_chip.visible = false
		views.set_find(PackedFloat32Array(), PackedByteArray(), false, MAP)


## A season was played or a game loaded.
func refresh() -> void:
	if map_on:
		show_map()


static func _flow(gwh: float) -> String:
	return ("+" if gwh >= 0.5 else "") + Style.grouped(gwh)


func _line(parent: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	return row


func _note(parent: Control, text: String) -> void:
	Style.text(parent, text, "small", true)


func _cell(row: Control, text: String, width: float, head := false) -> void:
	var l := Style.label_sized(row, text, 12, Style.INK_2 if head else Style.INK, false)
	l.custom_minimum_size = Vector2(width, 0)
	if width == FIGURE_WIDTH:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
