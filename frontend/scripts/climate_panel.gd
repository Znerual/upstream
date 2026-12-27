extends CanvasLayer
## Climate panel and time indicator.
##
## A badge at the bottom left says which kind of weather the game is on (the observed record up
## to 2023, simulated weather after it) and opens the climate window: global temperature and CO2,
## the player's country (emissions, the carbon price; the electricity mix is in the Energy window), the other countries and the
## summit with its pledge, and, with the research nodes "Regional climate downscaling" and
## "Greenhouse-gas attribution and scenario module", the temperature to 2100. Everything comes from
## the Rust extension (`UpstreamClimate`, `sim/upstream-godot/src/climate_api.rs`); the rules are
## in `climate_game.rs` and `docs/modules/climate-game.md`.

const Style := preload("res://scripts/style.gd")
const Native := preload("res://scripts/native.gd")
const Chart := preload("res://scripts/chart.gd")
const ActionPanels := preload("res://scripts/action_panels.gd")
const Politics := preload("res://scripts/politics.gd")

const PANEL_BG := Style.PAPER_PANEL
const WINDOW_BG := Style.PAPER
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const GOOD := Style.INK
const BAD := Style.ALERT
const WARN := Style.CAUTION
const RECORD_COLOR := Style.SERIES_RECORD
const SIM_COLOR := Style.SERIES_MODEL
const TEMP_COLOR := Style.SERIES_WARM
const PLUME_COLOR := Color(Style.SERIES_WARM, 0.22)
const CUT_COLOR := Style.INK
const WINDOW_WIDTH := 800.0

## Kind of the climate law of the player (regions/common/policies.toml, kind carbon_price, as
## `UpstreamActions.policies` names it). The electricity mix, the hydropower laws and the wind and
## solar programme are in the Energy window (energy.gd).
const ENERGY_KIND := "CarbonPrice"

var sim
var layout  # layout.gd
var controller  # actions.gd or null
var climate  # UpstreamClimate
var world: Container  # tray "World" of the top bar (action_panels.gd), set by main.gd
var _badge_label: Label
var _badge_button: Button
var _badge_panel: HBoxContainer
var _window: PanelContainer
var _body: VBoxContainer
var _open := false
var _scroll: ScrollContainer


## Global mean temperature (the shared chart, chart.gd): the record and the simulated years, the
## plume of the climate sensitivity range and an optional second path (a deeper cut), over the years
## 1950 to the horizon, with the end of the weather record marked.
static func temperature_chart(years, temperature, plume: Dictionary, alt: Dictionary, horizon: float, record_end: float) -> Control:
	var chart := Chart.new("Year", "Global mean temperature", "°C above 1850–1900", 190.0)
	chart.x_min = 1950.0
	chart.x_max = horizon
	if not plume.get("ok", false) and years.size() > 0:
		# Without the projection there is nothing to show to 2100: the axis follows the years
		# played, so the curve is not squeezed into the left edge.
		chart.x_max = minf(horizon, maxf(float(years[years.size() - 1]) + 20.0, 1970.0))
	if plume.get("ok", false):
		chart.add_band(plume["years"], plume["low"], plume["high"], TEMP_COLOR, "Range, sensitivity 2.5 to 4 °C")
		chart.add_line(plume["years"], plume["central"], Color(TEMP_COLOR, 0.9), "Central path", 1.5)
	if alt.get("ok", false):
		chart.add_line(alt["years"], alt["central"], CUT_COLOR, "Your country 80 % lower", 2.0)
	chart.add_line(years, temperature, TEMP_COLOR, "So far" if plume.get("ok", false) else "", 2.0)
	if record_end <= chart.x_max:
		chart.add_marker(record_end, "simulated weather", SIM_COLOR)
	return chart


## Emissions of the player's country with its energy policy (mix and carbon price) and without it.
static func emissions_chart(years, actual, bau) -> Control:
	var chart := Chart.new("Year", "Emissions of your country", "Mt CO2 equivalent per year", 150.0)
	chart.min_x_span = 10.0
	chart.add_line(years, bau, Chart.SERIES_GREY, "Without your energy policy")
	chart.add_line(years, actual, Chart.SERIES_GREEN, "With your laws")
	chart.end_labels = true
	return chart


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
	# The type roles of the design system (style.gd): headings in the handwriting, text in the sans.
	return Style.label_sized(parent, text, font_size, color, wrap)


func _button(parent: Control, text: String, callback: Callable, toggle := false) -> Button:
	var b := Button.new()
	b.text = Style.units(text)
	b.toggle_mode = toggle
	b.add_theme_font_size_override("font_size", 13)
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


func _stat(parent: Control, title: String, value: String, color := TEXT, tip := "") -> void:
	var box := VBoxContainer.new()
	box.custom_minimum_size = Vector2(180, 0)
	parent.add_child(box)
	if tip != "":
		# The plain title on the figure, the technical term in the tooltip.
		box.tooltip_text = Style.units(tip)
		box.mouse_filter = Control.MOUSE_FILTER_STOP
		box.mouse_default_cursor_shape = Control.CURSOR_HELP
	_label(box, title, 12, DIM_TEXT)
	_label(box, value, 20, color)


func _build_badge() -> void:
	# The button of the climate window and the era of the weather: in the tray "World" of the top bar; a
	# package without player actions has no such tray and gets them in the bar itself.
	_badge_panel = HBoxContainer.new()
	_badge_panel.add_theme_constant_override("separation", 8)
	_badge_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	if world == null:
		world = layout.top_tools
	world.add_child(_badge_panel)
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
		_badge_label.text = Style.units("%d simulated" % year)
		_badge_label.add_theme_color_override("font_color", Style.SERIES_MODEL)
		_badge_panel.tooltip_text = "Simulated weather: after %s the weather generator makes it (record statistics, warming of the climate model)." % era.get("record_end", "")
	else:
		_badge_label.text = Style.units("%d record" % year)
		_badge_label.add_theme_color_override("font_color", Style.INK_2)
		_badge_panel.tooltip_text = "Observed record: the weather as measured up to %s, then simulated weather to %d." % [era.get("record_end", ""), era.get("horizon", 2100)]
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
	_stat(row, "Global warming %d" % st["year"], "%+.2f °C" % st["temperature"], TEMP_COLOR, "Global mean surface temperature against 1850–1900 (a difference in K equals one in °C).")
	_stat(row, "CO2 in the air", "%.0f ppm" % st["co2"], TEXT, "Atmospheric CO2 concentration, parts per million.")
	_stat(row, "World CO2 emissions", "%.1f Gt a year" % st["world_co2_gt"])
	_stat(row, "Extra heat trapped", "%.2f W/m2" % st["erf"], TEXT, "Effective radiative forcing: the extra energy the greenhouse gases and aerosols keep in the climate system against 1750, in watts per square metre of the Earth's surface.")
	var kind := "observed record" if not era.get("simulated", false) else "simulated weather"
	var warm := ""
	if era.get("simulated", false):
		warm = " The weather of the coming season carries %+.2f °C of global warming against %s." % [era["warming_k"], era["record_end"].substr(0, 4)]
	_label(_body, "Weather now: %s.%s Up to the record's end the temperature and CO2 are observed values; after it they follow the climate model with the emissions of all countries." % [kind, warm], 12, DIM_TEXT, true)

	# Temperature chart with the plume that knowledge allows.
	var plume: Dictionary = climate.plume(-1.0) if level >= 1 else {}
	var alt: Dictionary = climate.plume(0.2) if level >= 2 else {}
	var record_end := float(String(era.get("record_end", "2023")).substr(0, 4)) + 1.0
	_body.add_child(temperature_chart(hist["years"], hist["temperature"], plume, alt, float(era.get("horizon", 2100)), record_end))
	if level == 0:
		_label(_body, "Research \"Regional climate downscaling and CMIP6 ensembles\" to see the temperature to 2100 and its range.", 12, WARN, true)
	elif level == 1:
		_label(_body, "Red band: the likely range of the warming at the emissions of today (climate sensitivity 2.5 to 4 °C for a doubling of CO2). Research \"Greenhouse-gas attribution and scenario module\" to see other emission paths.", 12, DIM_TEXT, true)
	else:
		_label(_body, "Red band: the likely range of the warming at the emissions of today (climate sensitivity 2.5 to 4 °C for a doubling of CO2); ink line: your country with its emissions 80 % lower (the other countries as they are now).", 12, DIM_TEXT, true)

	_fill_atlantic()
	_fill_country(st, hist)
	_fill_others(st)
	_fill_summit()
	_fill_weight(st)


## The Atlantic overturning circulation, only in a sandbox with a collapse.
func _fill_atlantic() -> void:
	var a: Dictionary = climate.amoc()
	if a.is_empty():
		return
	_body.add_child(HSeparator.new())
	_label(_body, "Atlantic circulation", 15)
	if a["year"] < a["onset_year"]:
		_label(_body, "It carries about %.0f million m³ of water a second north and warms Europe. In this sandbox its collapse begins in %d." % [a["present_sv"], a["onset_year"]], 13, TEXT, true)
	else:
		_label(_body, "In %d it has lost %.0f %% of its strength: %.0f of %.0f million m³ a second are left. %s" % [a["year"], 100.0 * a["lost"], a["left_sv"], a["present_sv"],
			"The decline goes on to %d, to a loss of %.0f %%." % [a["end_year"], 100.0 * a["strength"]] if a["year"] < a["end_year"] else "It stays in this weak state."], 13, TEXT, true)
		var parts := PackedStringArray()
		for s in a["seasons"]:
			parts.append("%s %+.1f °C and %+.0f %% precipitation" % [s["name"], s["temperature_k"], 100.0 * s["precipitation"]])
		_label(_body, "Change of your weather beside the global warming: %s." % ", ".join(parts), 13, TEXT, true)
		if a["contained"] > 0.005:
			_label(_body, "%.0f %% of the loss come with the warming itself and are part of its patterns." % (100.0 * a["contained"]), 12, DIM_TEXT, true)
	_label(_body, a["probability"], 12, DIM_TEXT, true)


func _fill_country(st: Dictionary, hist: Dictionary) -> void:
	_body.add_child(HSeparator.new())
	_label(_body, "Your country", 15)
	_body.add_child(emissions_chart(hist["years"], hist["player_mt"], hist["player_bau_mt"]))
	_label(_body, "%.0f Mt CO2 equivalent in %d (%.0f without your energy policy), %.0f %% of the emissions of 1950." % [st["player_mt"], st["year"], st["player_bau_mt"], 100.0 * st["index"]], 13, TEXT, true)
	var land := float(st.get("land_mt", 0.0))
	if absf(land) >= 0.0005:
		_label(_body, "Peat soils you rewetted or drained change this by %+.0f thousand t CO2 equivalent a year (IPCC 2013 Wetlands Supplement)." % (1000.0 * land), 13, TEXT, true)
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
		level_label.text = Style.units(api.policy_level_text(id, level) + (" (in force)" if same else ""))
		in_force.visible = not same
		var q: Dictionary = api.quote_policy(id, level, "")
		if q["ok"]:
			info.text = ActionPanels.law_cost(q, controller, api.policy_level_text(id, q["level"])) + Politics.law_tail(q)
			info.add_theme_color_override("font_color", WARN if q.get("breaks", "") != "" else DIM_TEXT)
		else:
			var err: String = q["error"]
			info.text = Style.units("This is the law in force; choose another setting." if err == "no change" else err.substr(0, 1).to_upper() + err.substr(1) + ".")
			info.add_theme_color_override("font_color", BAD if err != "no change" else DIM_TEXT)
	slider.value_changed.connect(func(_v: float): update.call())
	update.call()
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 8)
	_body.add_child(buttons)
	_button(buttons, "Table a motion" if law["by_motion"] else "Enact at end of turn", func():
		var err: String = api.plan_policy(id, read.call(), "")
		if err != "":
			info.text = Style.units(err)
			info.add_theme_color_override("font_color", BAD)
		else:
			controller.orders_changed.emit()
			_fill())
	if law["planned"]:
		_button(buttons, "Cancel queued change", func():
			api.unplan_policy(id)
			controller.orders_changed.emit()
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
		_fill_pledge(float(s["plan"]))
	else:
		_label(_body, "No summit is open. Summits are held every five years.", 13, DIM_TEXT)
	for x in s.get("summits", []):
		var pledge := "stayed away" if x["pledge"] < 0.0 else "pledged %.0f %%" % (100.0 * x["pledge"])
		var result := ""
		if x["pledge"] >= 0.0:
			result = ", not yet judged" if x["achieved"] < 0.0 else ", %.0f %% fulfilled" % (100.0 * x["achieved"])
			if x.has("standing_change"):
				result += ", standing %+.0f" % x["standing_change"]
		_label(_body, "%d: %s%s (standing then %.0f of 100)" % [x["year"], pledge, result, x["reputation"]], 12, DIM_TEXT)


## The pledge of an open summit: a slider, what the pledge would do to the standing when it is kept,
## half kept or missed, what staying away costs, and what the country managed lately.
func _fill_pledge(plan: float) -> void:
	if controller == null:
		return
	var api = controller.api
	if not api.treasury().get("administers", true):
		_label(_body, "The government speaks for the country at this summit. It pledges what the trend of the last five years gives.", 12, DIM_TEXT, true)
		return
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	_body.add_child(row)
	var slider := HSlider.new()
	slider.name = "Pledge"
	slider.min_value = 0.01
	slider.max_value = 0.6
	slider.step = 0.01
	slider.value = plan if plan > 0.0 else 0.1
	slider.custom_minimum_size = Vector2(260, 20)
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(slider)
	var level := _label(row, "", 13, SIM_COLOR)
	var effect := _label(_body, "", 12, TEXT, true)
	var q: Dictionary = api.pledge_outlook(0.1)
	if q.has("recent"):
		_label(_body, "Over the last five years your emissions changed by %+.0f %%." % (100.0 * q["recent"]), 12, DIM_TEXT, true)
	var show := func():
		var o: Dictionary = api.pledge_outlook(slider.value)
		level.text = Style.units("A cut of %.0f %% in five years" % (100.0 * slider.value))
		effect.text = Style.units("Your standing in the world at the next summit: kept %+.1f, half kept %+.1f, missed %+.1f; staying away %+.1f. A small promise earns little." % [o["kept"], o["half"], o["missed"], o["away"]])
	slider.value_changed.connect(func(_v: float): show.call())
	show.call()
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 8)
	_body.add_child(buttons)
	_button(buttons, "Pledge this cut", func(): _pledge(slider.value))
	if plan > 0.0:
		_button(buttons, "Stay away instead", func(): _pledge(-1.0))
		_label(_body, "Pledged when the season ends: a cut of %.0f %%." % (100.0 * plan), 12, WARN)
	else:
		_label(_body, "No pledge chosen: you stay away, and that costs standing.", 12, BAD)


func _pledge(cut: float) -> void:
	climate.set_pledge(cut)
	controller.orders_changed.emit()
	_fill()


func _fill_weight(st: Dictionary) -> void:
	_body.add_child(HSeparator.new())
	_label(_body, "How your country counts", 15)
	_label(_body, "Your country emits about %.2f %% of the world's greenhouse gases. In this game its emissions count %.0fx (a leading bloc that follows you), because at the real size nothing you do could be seen in the global climate. Effect on the global temperature so far: %+.3f °C with this weight and the other countries' reactions; %+.4f °C for your emissions alone at the real size." % [100.0 * st["share"], st["weight"], st["effect_k"], st["real_effect_k"]], 12, DIM_TEXT, true)
