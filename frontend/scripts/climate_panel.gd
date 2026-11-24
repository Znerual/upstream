extends CanvasLayer
## Climate panel and time indicator.
##
## A badge at the bottom left says which kind of weather the game is on (the observed record up
## to 2023, simulated weather after it) and opens the climate window: global temperature and CO2,
## the player's country (emissions, the energy transition law), the other countries and the
## summit with its pledge, and, with the research nodes "Regional climate downscaling" and
## "Greenhouse-gas attribution and scenario module", the temperature to 2100. Everything comes from
## the Rust extension (`UpstreamClimate`, `sim/upstream-godot/src/climate_api.rs`); the rules are
## in `climate_game.rs` and `docs/modules/climate-game.md`.

const Style := preload("res://scripts/style.gd")
const Native := preload("res://scripts/native.gd")

const PANEL_BG := Style.PAPER_PANEL
const WINDOW_BG := Style.PAPER
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const GOOD := Style.INK
const BAD := Style.ALERT
const WARN := Style.CAUTION
const RECORD_COLOR := Color(0.55, 0.75, 1.0)
const SIM_COLOR := Color(0.98, 0.70, 0.35)
const TEMP_COLOR := Color(0.95, 0.45, 0.35)
const PLUME_COLOR := Color(0.95, 0.45, 0.35, 0.22)
const CUT_COLOR := Style.INK
const WINDOW_WIDTH := 800.0
const PLEDGES := [-1.0, 0.1, 0.2, 0.3, 0.5]

## Kind of the law of the player's emissions (regions/common/policies.toml, kind
## energy_transition, as `UpstreamActions.policies` names it).
const ENERGY_KIND := "EnergyTransition"

var sim
var layout  # layout.gd
var controller  # actions.gd or null
var climate  # UpstreamClimate
var _badge_label: Label
var _badge_button: Button
var _badge_panel: HBoxContainer
var _window: PanelContainer
var _body: VBoxContainer
var _open := false
var _scroll: ScrollContainer


## Line chart of the global temperature: history, the plume of the climate sensitivity range and
## an optional second path (a deeper cut), over the years 1950 to the horizon.
class TempChart:
	extends Control

	var years := PackedFloat32Array()
	var temperature := PackedFloat32Array()
	var plume := {}
	var alt := {}
	var horizon := 2100.0
	var now := 2000.0

	func _init() -> void:
		custom_minimum_size = Vector2(0, 170)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func _x(year: float, area: Rect2) -> float:
		return area.position.x + area.size.x * (year - 1950.0) / (horizon - 1950.0)

	func _y(value: float, area: Rect2) -> float:
		return area.end.y - area.size.y * clampf(value / 4.0, 0.0, 1.0)

	func _draw() -> void:
		var font := ThemeDB.fallback_font
		var dim := Style.INK_2
		draw_string(font, Vector2(4, 13), "Global mean temperature, K above 1850-1900", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, dim)
		var area := Rect2(Vector2(34, 22), size - Vector2(44, 40))
		draw_rect(area, Color(1, 1, 1, 0.05))
		for v in [0, 1, 2, 3, 4]:
			var y := _y(float(v), area)
			draw_line(Vector2(area.position.x, y), Vector2(area.end.x, y), Color(1, 1, 1, 0.08))
			draw_string(font, Vector2(8, y + 4), "%d" % v, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, dim)
		for yr in [1950, 2000, 2023, 2050, 2100]:
			var x := _x(float(yr), area)
			draw_string(font, Vector2(x - 14, area.end.y + 14), "%d" % yr, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, dim)
		# End of the record: the weather is simulated to the right of the line.
		var x_record := _x(2024.0, area)
		draw_line(Vector2(x_record, area.position.y), Vector2(x_record, area.end.y), Color(1, 1, 1, 0.25))
		draw_string(font, Vector2(x_record + 4, area.position.y + 11), "simulated weather", HORIZONTAL_ALIGNMENT_LEFT, -1, 10, Color(0.98, 0.70, 0.35))
		if plume.get("ok", false):
			var py: PackedFloat32Array = plume["years"]
			var poly := PackedVector2Array()
			for i in py.size():
				poly.append(Vector2(_x(py[i], area), _y(plume["high"][i], area)))
			for i in range(py.size() - 1, -1, -1):
				poly.append(Vector2(_x(py[i], area), _y(plume["low"][i], area)))
			if poly.size() >= 3:
				draw_colored_polygon(poly, Color(0.95, 0.45, 0.35, 0.22))
			_line(plume["years"], plume["central"], area, Color(0.95, 0.45, 0.35, 0.9), 1.5)
		if alt.get("ok", false):
			_line(alt["years"], alt["central"], area, Color(0.45, 0.85, 0.55), 2.0)
		_line(years, temperature, area, Color(0.95, 0.45, 0.35), 2.0)

	func _line(ys: PackedFloat32Array, vs: PackedFloat32Array, area: Rect2, color: Color, width: float) -> void:
		var pts := PackedVector2Array()
		for i in ys.size():
			pts.append(Vector2(_x(ys[i], area), _y(vs[i], area)))
		if pts.size() >= 2:
			draw_polyline(pts, color, width, true)


## Line chart of the player's country: emissions with the law (solid) and without (grey).
class EmissionsChart:
	extends Control

	var years := PackedFloat32Array()
	var actual := PackedFloat32Array()
	var bau := PackedFloat32Array()

	func _init() -> void:
		custom_minimum_size = Vector2(0, 110)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func _draw() -> void:
		var font := ThemeDB.fallback_font
		var dim := Style.INK_2
		draw_string(font, Vector2(4, 13), "Emissions of your country, MtCO2e per year (grey: without the energy transition law)", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, dim)
		var area := Rect2(Vector2(34, 22), size - Vector2(44, 30))
		draw_rect(area, Color(1, 1, 1, 0.05))
		if years.size() < 2:
			return
		var top := 10.0
		for v in bau:
			top = maxf(top, v)
		top = ceilf(top / 10.0) * 10.0
		draw_string(font, Vector2(4, area.position.y + 10), "%d" % top, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, dim)
		draw_string(font, Vector2(4, area.end.y), "0", HORIZONTAL_ALIGNMENT_LEFT, -1, 11, dim)
		var first := years[0]
		var last := maxf(years[years.size() - 1], first + 1.0)
		for pair in [[bau, Color(0.7, 0.72, 0.76, 0.8)], [actual, Color(0.45, 0.85, 0.55)]]:
			var pts := PackedVector2Array()
			for i in years.size():
				var x: float = area.position.x + area.size.x * (years[i] - first) / (last - first)
				var y: float = area.end.y - area.size.y * pair[0][i] / top
				pts.append(Vector2(x, y))
			draw_polyline(pts, pair[1], 2.0, true)
		draw_string(font, Vector2(area.position.x, area.end.y + 12), "%d" % first, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, dim)
		draw_string(font, Vector2(area.end.x - 28, area.end.y + 12), "%d" % last, HORIZONTAL_ALIGNMENT_LEFT, -1, 11, dim)


func setup(p_sim, p_controller, p_layout) -> void:
	layout = p_layout
	sim = p_sim
	controller = p_controller
	layer = 3
	climate = Native.make("UpstreamClimate")
	climate.bind(sim)
	if not climate.available():
		return
	_build_badge()
	_build_window()
	refresh()


func available() -> bool:
	return climate != null and climate.available()


# ---------------------------------------------------------------------------------------------
# Building blocks
# ---------------------------------------------------------------------------------------------

func _label(parent: Control, text: String, font_size := 13, color := TEXT, wrap := false) -> Label:
	var label := Label.new()
	# Headings (16 px and up) are set in the headline serif (style.gd type scale).
	if font_size >= 16:
		label.add_theme_font_override("font", Style.font("serif_bold"))
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(100, 0)
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


func _button(parent: Control, text: String, callback: Callable, toggle := false) -> Button:
	var b := Button.new()
	b.text = text
	b.toggle_mode = toggle
	b.add_theme_font_size_override("font_size", 13)
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


func _stat(parent: Control, title: String, value: String, color := TEXT) -> void:
	var box := VBoxContainer.new()
	box.custom_minimum_size = Vector2(180, 0)
	parent.add_child(box)
	_label(box, title, 12, DIM_TEXT)
	_label(box, value, 20, color)


func _build_badge() -> void:
	# Top bar group: the button of the climate window and the era of the weather.
	_badge_panel = layout.add_top_group(8)
	_badge_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	# The button first, so that it follows the other window buttons of the top bar.
	_badge_button = _button(_badge_panel, "Climate", toggle, true)
	_badge_label = _label(_badge_panel, "", 13)


func _build_window() -> void:
	_window = layout.add_window(Vector2(WINDOW_WIDTH, 760), WINDOW_BG)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", 5)
	_window.add_child(outer)
	var header := HBoxContainer.new()
	outer.add_child(header)
	var titles := VBoxContainer.new()
	titles.add_theme_constant_override("separation", 0)
	titles.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(titles)
	_label(titles, "Climate", 18)
	_label(titles, "Global warming, emissions and climate summits", 12, DIM_TEXT)
	_button(header, "Close", toggle_off)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_scroll = scroll
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(scroll)
	_body = VBoxContainer.new()
	_body.add_theme_constant_override("separation", 6)
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_body)


func toggle() -> void:
	_open = not _open
	_window.visible = _open
	_badge_button.set_pressed_no_signal(_open)
	refresh()


func toggle_off() -> void:
	if _open:
		toggle()


func open() -> void:
	if not _open:
		toggle()


## Scrolls the window to its end (screenshots of the summit section).
func scroll_to_end() -> void:
	await get_tree().process_frame
	_scroll.scroll_vertical = 100000


# ---------------------------------------------------------------------------------------------
# Refresh
# ---------------------------------------------------------------------------------------------

func refresh() -> void:
	if not available():
		return
	var era: Dictionary = climate.era()
	var year: int = era.get("year", 0)
	if era.get("simulated", false):
		_badge_label.text = "%d  simulated weather" % year
		_badge_label.add_theme_color_override("font_color", Style.SERIES_MODEL)
		_badge_panel.tooltip_text = "Weather after %s is generated by the weather generator (record statistics, warming of the climate model)." % era.get("record_end", "")
	else:
		_badge_label.text = "%d  observed record" % year
		_badge_label.add_theme_color_override("font_color", Style.INK_2)
		_badge_panel.tooltip_text = "Observed weather up to %s, then simulated weather to %d." % [era.get("record_end", ""), era.get("horizon", 2100)]
	if _open:
		_fill()


func _fill() -> void:
	_clear(_body)
	var st: Dictionary = climate.status()
	var era: Dictionary = climate.era()
	if st.is_empty():
		_label(_body, "The climate has not run yet.", 13, DIM_TEXT)
		return
	var hist: Dictionary = climate.history()
	var level: int = climate.knowledge_level()

	# Global state.
	var row := HBoxContainer.new()
	_body.add_child(row)
	_stat(row, "Global temperature %d" % st["year"], "%+.2f K" % st["temperature"], TEMP_COLOR)
	_stat(row, "Atmospheric CO2", "%.0f ppm" % st["co2"])
	_stat(row, "World CO2 emissions", "%.1f GtCO2/yr" % st["world_co2_gt"])
	_stat(row, "Radiative forcing", "%.2f W/m2" % st["erf"])
	var kind := "observed record" if not era.get("simulated", false) else "simulated weather"
	var warm := ""
	if era.get("simulated", false):
		warm = " The weather of the coming season carries %+.2f K of global warming against %s." % [era["warming_k"], era["record_end"].substr(0, 4)]
	_label(_body, "Weather now: %s.%s Up to the record's end the temperature and CO2 are observed values; after it they follow the climate model with the emissions of all countries." % [kind, warm], 12, DIM_TEXT, true)

	# Temperature chart with the plume that knowledge allows.
	var chart := TempChart.new()
	chart.years = hist["years"]
	chart.temperature = hist["temperature"]
	chart.horizon = float(era.get("horizon", 2100))
	if level >= 1:
		chart.plume = climate.plume(-1.0)
	if level >= 2:
		chart.alt = climate.plume(0.2)
	_body.add_child(chart)
	if level == 0:
		_label(_body, "Research \"Regional climate downscaling and CMIP6 ensembles\" to see the temperature to 2100 and its range.", 12, WARN, true)
	elif level == 1:
		_label(_body, "Red band: climate sensitivity 2.5 to 4 K at the emissions of today. Research \"Greenhouse-gas attribution and scenario module\" to see other emission paths.", 12, DIM_TEXT, true)
	else:
		_label(_body, "Red band: climate sensitivity 2.5 to 4 K at the emissions of today; green line: your country at the full energy transition (the other countries as they are now).", 12, DIM_TEXT, true)

	_fill_country(st, hist)
	_fill_others(st)
	_fill_summit()
	_fill_weight(st)


func _fill_country(st: Dictionary, hist: Dictionary) -> void:
	_body.add_child(HSeparator.new())
	_label(_body, "Your country", 15)
	var chart := EmissionsChart.new()
	chart.years = hist["years"]
	chart.actual = hist["player_mt"]
	chart.bau = hist["player_bau_mt"]
	_body.add_child(chart)
	_label(_body, "%.0f MtCO2e in %d (%.0f without the energy transition law), %.0f %% of the emissions of 1950." % [st["player_mt"], st["year"], st["player_bau_mt"], 100.0 * st["index"]], 13, TEXT, true)
	if controller == null:
		return
	var api = controller.api
	var law := {}
	for p in api.policies():
		if p["kind"] == ENERGY_KIND:
			law = p
	if law.is_empty():
		return
	var id: String = law["id"]
	var head := HBoxContainer.new()
	_body.add_child(head)
	var title := _label(head, law["name"], 14)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var state := PackedStringArray()
	if law["pending"]:
		state.append("changes in %d season%s" % [law["pending_seasons"], "" if law["pending_seasons"] == 1 else "s"])
	if law["planned"]:
		state.append("change queued")
	if not state.is_empty():
		_label(head, ", ".join(state), 12, WARN if law["planned"] else DIM_TEXT)
	_label(_body, law["explain"], 12, DIM_TEXT, true)
	var in_force := _label(_body, "In force: " + law["level_text"], 12, TEXT, true)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	_body.add_child(row)
	var slider := HSlider.new()
	slider.min_value = law["min"]
	slider.max_value = law["max"]
	slider.step = (law["max"] - law["min"]) / 20.0
	slider.value = law["level"]
	slider.custom_minimum_size = Vector2(220, 20)
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(slider)
	var level_label := _label(row, "", 13, CUT_COLOR, true)
	var info := _label(_body, "", 12, DIM_TEXT, true)
	# The slider snaps to its steps; within half a step of the level in force it means that level.
	var read := func() -> float:
		return law["level"] if absf(slider.value - law["level"]) < 0.5 * slider.step else slider.value
	var update := func():
		var level: float = read.call()
		var same: bool = level == law["level"]
		level_label.text = api.policy_level_text(id, level) + (" (in force)" if same else "")
		in_force.visible = not same
		var q: Dictionary = api.quote_policy(id, level, "")
		if q["ok"]:
			info.text = "Enacting costs %.1f political capital (you have %.0f), takes effect %d seasons after the next one, costs %s." % [q["capital"], q["have_capital"], q["delay_seasons"], controller.meur(q["money_meur"])]
			info.add_theme_color_override("font_color", DIM_TEXT)
		else:
			var err: String = q["error"]
			info.text = "This is the law in force; choose another setting." if err == "no change" else err.substr(0, 1).to_upper() + err.substr(1) + "."
			info.add_theme_color_override("font_color", BAD if err != "no change" else DIM_TEXT)
	slider.value_changed.connect(func(_v: float): update.call())
	update.call()
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 8)
	_body.add_child(buttons)
	_button(buttons, "Enact at end of turn", func():
		var err: String = api.plan_policy(id, read.call(), "")
		if err != "":
			info.text = err
			info.add_theme_color_override("font_color", BAD)
		else:
			_fill())
	if law["planned"]:
		_button(buttons, "Cancel queued change", func():
			api.unplan_policy(id)
			_fill())


func _fill_others(st: Dictionary) -> void:
	_body.add_child(HSeparator.new())
	_label(_body, "Other countries", 15)
	var head := HBoxContainer.new()
	_body.add_child(head)
	for t in [["Group", 260], ["Emissions against their baseline", 260], ["Aimed cut", 200]]:
		var l := _label(head, t[0], 12, DIM_TEXT)
		l.custom_minimum_size = Vector2(t[1], 0)
	for a in st["ai"]:
		var row := HBoxContainer.new()
		_body.add_child(row)
		var cells := [[a["name"], 260], ["%.0f %%" % (100.0 * a["index"]), 260], ["%.0f %%" % (100.0 * a["target_cut"]), 200]]
		for c in cells:
			var l := _label(row, c[0], 13)
			l.custom_minimum_size = Vector2(c[1], 0)
	_label(_body, "They follow your pledges at the climate summits, the more the better your standing; their emissions glide to the aimed cut over some years.", 12, DIM_TEXT, true)


func _fill_summit() -> void:
	_body.add_child(HSeparator.new())
	_label(_body, "Climate summits", 15)
	var s: Dictionary = climate.summits()
	if s.get("open", false):
		_label(_body, "A summit is open. Pledge a cut of your emissions; the pledge is judged at the next summit, and staying away costs standing. The pledge is handed over when the season ends.", 13, WARN, true)
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 6)
		_body.add_child(row)
		for p in PLEDGES:
			var text := "Stay away" if p < 0.0 else "Pledge %.0f %%" % (100.0 * p)
			var pick := func():
				climate.set_pledge(p)
				_fill()
			var b := _button(row, text, pick, true)
			b.set_pressed_no_signal(absf(s["plan"] - p) < 1e-9)
		if s["plan"] < 0.0:
			_label(_body, "No pledge chosen: you count as a free rider.", 12, BAD)
	else:
		_label(_body, "No summit is open. Summits are held every five years.", 13, DIM_TEXT)
	for x in s.get("summits", []):
		var pledge := "stayed away" if x["pledge"] < 0.0 else "pledged %.0f %%" % (100.0 * x["pledge"])
		var result := ""
		if x["pledge"] >= 0.0:
			result = ", not yet judged" if x["achieved"] < 0.0 else ", %.0f %% fulfilled" % (100.0 * x["achieved"])
		_label(_body, "%d: %s%s (standing %.0f)" % [x["year"], pledge, result, x["reputation"]], 12, DIM_TEXT)


func _fill_weight(st: Dictionary) -> void:
	_body.add_child(HSeparator.new())
	_label(_body, "How your country counts", 15)
	_label(_body, "Your country emits about %.2f %% of the world's greenhouse gases. In this game its emissions count %.0fx (a leading bloc that follows you), because at the real size nothing you do could be seen in the global climate. Effect on the global temperature so far: %+.3f K with this weight and the other countries' reactions; %+.4f K for your emissions alone at the real size." % [100.0 * st["share"], st["weight"], st["effect_k"], st["real_effect_k"]], 12, DIM_TEXT, true)
