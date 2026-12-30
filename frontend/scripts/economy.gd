extends Node
## Economy window (docs/modules/economy.md, "Window"): the overview of the economy with its history and the fan of possible
## paths, the states with a map colouring, the industries and the named firms, from `UpstreamActions.economy_season`,
## `economy_places`, `economy_detail`, `economy_firms` and `economy_fan` (sim/upstream-godot/src/economy2_view_api.rs and
## economy2_api.rs). It exists only in a game that runs the economic model; it reads and never changes the campaign.
##
## A season's figures are read once and kept until the next one (`refresh`). The history is one entry of `economy_season` a
## season, kept here and in the interface part of a save, and only with the model on.

const Language := preload("res://scripts/language.gd")
const Style := preload("res://scripts/style.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const Parts := preload("res://scripts/panel_parts.gd")
const Chart := preload("res://scripts/chart.gd")
const Market := preload("res://scripts/market.gd")
const Trade := preload("res://scripts/trade.gd")
const Travel := preload("res://scripts/travel.gd")

## Tabs in their order; `tabs` gives those of the running game.
const TABS := ["overview", "states", "industries", "trade", "travel", "firms", "market"]
const TEXTS := {
	"overview": "Overview",
	"states": "States",
	"industries": "Industries",
	"trade": "Trade",
	"travel": "Travel this season",
	"firms": "Firms",
	"market": "Market",
}
const SECTION_NAMES := {
	"A": "Farming, forestry and fishing",
	"B": "Mining",
	"C": "Manufacturing",
	"D": "Electricity and gas",
	"E": "Water, sewage and waste",
	"F": "Construction",
	"G": "Trade and car repair",
	"H": "Transport and post",
	"I": "Hotels and restaurants",
	"J": "Media, telecoms and computing",
	"K": "Banks and insurance",
	"L": "Real estate",
	"M": "Law, engineering and research",
	"N": "Rental, travel and office services",
	"O": "Public administration",
	"P": "Schools and universities",
	"Q": "Health and care",
	"R": "Arts, sport and leisure",
	"S": "Other services",
	"T": "Household staff",
}
## Causes of a loss in the order of the model (`economy2::shock`).
const CAUSE_NAMES := {
	0: "Floods",
	1: "Lack of water",
	2: "Power cuts",
	3: "Failed waterworks",
	4: "Missing deliveries",
	5: "Missing orders",
	6: "Missing imports",
	7: "Failed firms",
	8: "Interrupted transport",
}
## What the map can show by state: key of `economy_places` -> [button, title on the map, ramp].
const MAPS := {
	"loss": ["Lost output", "Lost output by state", Style.RAMP_FIND],
	"value_added": ["Value added", "Value added by state", Style.RAMP_USE],
	"jobs": ["Jobs", "Jobs by state", Style.RAMP_USE],
}
## Tools whose place the exposure line of the build panel speaks about: against missing water, against floods.
const WATER_TOOLS := ["reservoir", "wells", "pipeline", "treatment", "desalination", "emergency_power", "elevated_storage", "infiltration_basin", "injection_well", "bank_filtration"]
const FLOOD_TOOLS := ["flood_protection", "floodplain", "storm_water", "reservoir"]
const FIRM_ROWS := 25
const FAILURE_ROWS := 12
## Least loss worth a mention, million EUR (the pages of the chain of causes begin at a loss of 1 million).
const LEAST_LOSS := 0.05
## Years of the fan.
const FAN_YEARS := 15

var api  # UpstreamActions
var layout  # layout.gd
var views  # views.gd
var explain  # explain.gd, for the links to causes
var analysis  # analysis.gd: its search gives way to the colours of this window
var panels  # action_panels.gd
var transport  # transport_map.gd: the closed roads, railways and river sections on the map
var tab := "overview"
var history: Array = []  # one entry of economy_season per season
var failures: Array = []  # [time, name, fictional, product name, state]
var map_shows := ""  # key of MAPS while the map is coloured
var calls := 0  # calls of the extension so far (checks: none while nothing changes)

var _market := Market.new()
var _trade := Trade.new()
var _cache := {}
var _state := -1  # state the industries and firms are shown for, -1 all
var _section := ""  # section of the firms, "" all
var _open := {}  # unfolded sections and parts
var _sort := {"states": ["value_added", false], "industries": ["value_added", false]}
var _search := ""
var _all_firms := false
var _firm_rows: VBoxContainer
var _unit_states := PackedInt32Array()
var _chip: PanelContainer
var _chip_label: Label
var _chip_key: ColourKey
var _chip_low: Label
var _chip_high: Label


func setup(p_api, p_layout, p_views) -> void:
	api = p_api
	layout = p_layout
	views = p_views
	name = "Economy"
	if not on():
		return
	_build_chip()
	views.find_changed.connect(func(by: String):
		if by != name:
			map_shows = ""
			_chip.visible = false)


## The game runs the economic model.
func on() -> bool:
	return api != null and api.economy_on()


## The window has something to show: the model runs, and the quarterly accounts or the table of the industries have begun.
func unlocked() -> bool:
	return on() and not _read("season").is_empty() and (_read("season")["cycle"] or structure())


## The season lies in the years of the table of the industries (`structure_year`): figures by state, industry and firm, jobs and
## losses rest on it and are not shown for earlier years.
func structure() -> bool:
	var s: Dictionary = _read("season")
	return not s.is_empty() and s["time"] >= s["structure_from"]


## What the entry says: when the window opens, nothing once it has.
func entry_tip() -> String:
	if unlocked():
		return ""
	var s: Dictionary = _read("season")
	if s.is_empty():
		return "The first figures come with the first quarterly accounts of the economy."
	return "The quarterly accounts of the economy begin in %d. The window opens then." % s["cycle_from"]


## The tabs of this season: the market joins when it runs and its record has begun, the others with the table of the industries. Without the
## travel of persons its tab holds only the recorded tickets, which need no such table.
func tabs() -> Array:
	return TABS.filter(func(id):
		if id == "market":
			return api.market_on() and not _read("market").is_empty()
		if id == "travel" and not api.economy_travel_on() and Travel.TicketHistory.on(self):
			return true
		return id == "overview" or structure())


## A season was played: its figures join the history (main.gd, before the refresh).
func record_season() -> void:
	if not on():
		return
	_cache.clear()
	var s: Dictionary = _read("season")
	if s.is_empty() or (not history.is_empty() and history[-1]["time"] >= s["time"]):
		return
	history.append(s)
	for f in _read("firms").get("failed", []):
		failures.append([s["time"], f["name"], f["fictional"], _industry_name(f["product"]), f["state"]])


## New figures after a season or a load.
func refresh() -> void:
	if not on():
		return
	_cache.clear()
	if history.is_empty():
		record_season()
	if map_shows != "":
		show_map(map_shows)
	if transport != null:
		transport.highlighted = ""
		transport.refresh()


## Part of a save, empty without the model (the save then stays as it was).
func save_state() -> Dictionary:
	return {"history": history, "failures": failures} if on() else {}


func restore_state(state: Dictionary) -> void:
	if on() and state.has("history"):
		history = state["history"]
		failures = state.get("failures", [])


## The results of the extension, each read once a season.
func _read(what: String) -> Dictionary:
	if not _cache.has(what):
		calls += 1
		match what:
			"season":
				_cache[what] = api.economy_season()
			"places":
				_cache[what] = api.economy_places()
				Language.add_names(PackedStringArray(_cache[what].get("states", []).map(func(s): return s["name"])))
			"detail":
				_cache[what] = api.economy_detail()
			"firms":
				_cache[what] = api.economy_firms()
				Language.add_names(PackedStringArray(_cache[what].get("firms", []).map(func(f): return f["name"])))
			"fan":
				_cache[what] = api.economy_fan(FAN_YEARS)
			"market":
				_cache[what] = api.market_season()
			"market_past":
				_cache[what] = api.market_history()
			"market_fan":
				_cache[what] = api.market_fan(FAN_YEARS)
			"market_firms":
				_cache[what] = {"firms": api.market_firms()}
				Language.add_names(PackedStringArray(_cache[what]["firms"].map(func(f): return f["name"])))
			"trade":
				_cache[what] = api.economy_trade()
			"transport":
				_cache[what] = api.economy_transport()
				var places := PackedStringArray()
				for l in _cache[what].get("links", []):
					places.append_array([l["from"], l["to"]])
				Language.add_names(places)
			"transport_detours":
				_cache[what] = api.economy_transport_detours()
			"travel":
				_cache[what] = api.economy_travel()
			"travel_lines":
				_cache[what] = api.economy_travel_lines()
				var ends := PackedStringArray()
				for l in _cache[what].get("lines", []):
					ends.append_array([l["from"], l["to"]])
				Language.add_names(ends)
			"travel_change":
				_cache[what] = api.economy_travel_change()
			"tickets":
				_cache[what] = {"list": api.economy_ticket_list()}
			"ticket_history":
				_cache[what] = api.economy_ticket_history()
				Language.add_names(PackedStringArray(_cache[what].get("tickets", []).map(func(t): return t["name"]).filter(func(n): return n != "")))
			"ticket_lines":
				_cache[what] = {"lines": api.economy_ticket_lines()}
			"chain_losses":
				_cache[what] = api.economy_chain_losses()
				Language.add_names(PackedStringArray((_cache[what]["firms"] + _cache[what]["closed"]).map(func(f): return f["name"])))
			_:
				# "links:<state>:<industry>", "firm_links:<firm>" and "market_news:<seasons ago>": one entry for every choice of the player.
				var parts := what.split(":")
				if parts[0] == "market_news":
					_cache[what] = api.market_news(int(parts[1]))
				elif parts[0] == "links":
					_cache[what] = api.economy_links(int(parts[1]), int(parts[2]))
				else:
					_cache[what] = api.economy_firm_links(int(parts[1]))
					Language.add_names(PackedStringArray((_cache[what]["customers"] + _cache[what]["suppliers"]).map(func(f): return f["name"])))
	return _cache[what]


func _industry_name(product: String) -> String:
	for i in _read("places").get("industries", []):
		if i["product"] == product:
			return i["name"]
	return product


# ---------------------------------------------------------------------------------------------
# The window
# ---------------------------------------------------------------------------------------------

## Fills the window. `p_panels` is action_panels.gd.
func fill(p_panels, window: VBoxContainer) -> void:
	panels = p_panels
	# The figures at the right end keep clear of the scroll bar.
	var margin := MarginContainer.new()
	margin.add_theme_constant_override("margin_right", Style.SPACE_4)
	margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	window.add_child(margin)
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 6)
	margin.add_child(body)
	if not unlocked():
		Style.text(body, "The first figures come with the first season.", "body", true)
		return
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_1)
	body.add_child(row)
	var shown := tabs()
	if not tab in shown:
		tab = shown[0]
	for id in shown:
		var b := _button(row, TEXTS[id], func(): open_tab(id))
		b.toggle_mode = true
		b.set_pressed_no_signal(id == tab)
		b.name = "Tab_" + id
	Style.gap(body, Style.SPACE_1)
	match tab:
		"overview":
			_fill_overview(body)
		"states":
			_fill_states(body)
		"industries":
			_fill_industries(body)
		"trade":
			_trade.fill(self, body)
		"travel":
			Travel.fill(self, body)
		"firms":
			_fill_firms(body)
		"market":
			_market.fill(self, body)


## Opens the window on the tab `id` (links from elsewhere).
func show_tab(id: String) -> void:
	tab = id
	if explain != null:
		explain.action_panels.open_window("economy")
		explain.action_panels.refill(false)


func open_tab(id: String) -> void:
	tab = id
	_again(false)


## Opens the tab Firms with the firm `firm` alone in the list (the tab Market).
func open_firm(firm: String) -> void:
	_search = firm
	_state = -1
	_section = ""
	_all_firms = false
	open_tab("firms")


## Fills the window again after a click; a tab starts at its top.
func _again(keep_place := true) -> void:
	if panels != null:
		panels.refill.call_deferred(keep_place)


func _button(parent: Control, text: String, callback: Callable, look := "") -> Button:
	var b := Button.new()
	b.text = Style.units(text)
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", 13)
	if look != "":
		b.theme_type_variation = look
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _line(parent: Control, gap := Style.SPACE_2) -> HBoxContainer:
	var r := HBoxContainer.new()
	r.add_theme_constant_override("separation", gap)
	parent.add_child(r)
	return r


## A cell of a table; `width` 0 takes the rest of the row.
func _cell(row: Control, text: String, width: float, role := "data", tip := "") -> Label:
	var l := Style.text(row, text, role)
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	if width > 0.0:
		l.custom_minimum_size = Vector2(width, 0)
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	else:
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.custom_minimum_size = Vector2(80, 0)
	_tip(l, tip)
	return l


func _tip(c: Control, tip: String) -> void:
	if tip != "":
		c.tooltip_text = Style.units(tip)
		c.mouse_filter = Control.MOUSE_FILTER_STOP


## A link "Why?" as wide as its column, so that the rows stay in line without one.
func _why(row: Control, id: String) -> void:
	var place := HBoxContainer.new()
	place.custom_minimum_size = Vector2(62, 0)
	place.alignment = BoxContainer.ALIGNMENT_END
	row.add_child(place)
	if id == "" or explain == null or not explain.has_cause(id):
		return
	_button(place, "Why?", func():
		panels._close_window()
		explain.open(id), "LinkLikeButton")


## Million EUR with as many digits as it needs.
static func meur(v: float) -> String:
	return "%.1f" % v if absf(v) < 10.0 else Style.grouped(v)


## "+1.2 %", "0.0 %": a deviation in percent.
static func percent(v: float) -> String:
	return ("%+.1f %%" % v) if absf(v) >= 0.05 else "0.0 %"


static func _lost(v: float) -> String:
	return meur(v) if v >= LEAST_LOSS else "-"


## The largest cause of a loss, "" without one.
static func _cause(causes: PackedFloat64Array) -> String:
	var most := -1
	for k in causes.size():
		if causes[k] >= LEAST_LOSS and (most < 0 or causes[k] > causes[most]):
			most = k
	return CAUSE_NAMES[most] if most >= 0 else ""


func _country_loss() -> float:
	return _read("season")["loss"]


# ---------------------------------------------------------------------------------------------
# Overview
# ---------------------------------------------------------------------------------------------

## What the season means in one line.
static func headline(s: Dictionary) -> String:
	if not s["cycle"]:
		return "The economy grows along its record"
	if s["crisis"]:
		return "A crisis holds the economy down"
	if s["gap"] >= 1.0:
		return "The economy runs above its normal level"
	if s["gap"] <= -1.0:
		return "The economy runs below its normal level"
	return "The economy runs at its normal level"


## What the figures rest on: the record, the years of the forecast, or the simulation.
static func basis(s: Dictionary) -> String:
	if not s["cycle"]:
		return "Quarterly accounts begin in %d. Until then this window shows sizes and losses, no ups and downs." % s["cycle_from"]
	if not s["active"]:
		return "Total output follows the record and the official forecast until %d. The swings shown here are an estimate beside it and change nothing in the game." % (int(s["simulated_from"]) - 1)
	return "Since %d the economy is simulated. It is one of many possible paths, drawn for this campaign, and it acts on money, jobs and water use." % s["simulated_from"]


func _fill_overview(body: VBoxContainer) -> void:
	var s: Dictionary = _read("season")
	Style.text(body, headline(s), "headline", true)
	Style.text(body, basis(s), "small", true)
	if s["active"]:
		ClassMark.add(body, "economy_path")
	if not structure():
		Style.text(body, "Jobs, losses, states, industries, trade and firms follow in %d, the year of the tables behind them." % s["structure_from"], "small", true)
	var figures := _line(body, Style.SPACE_5)
	_figure(figures, "Economic output", "%.0f" % (s["gdp"] / 1000.0), "billion EUR a year", "Everything the country produces in a year, at the prices of 2020: the gross domestic product.")
	if s["cycle"]:
		_figure(figures, "Against normal", percent(s["gap"]), "difference", "How far the output of the country is above or below the level at which firms and workers are normally busy (the output gap).")
	if structure():
		_figure(figures, "Jobs", "%.2f" % (s["jobs"] / 1.0e6), "million", "Employed people. The model takes the jobs of 2022 and moves them with the output, with a delay.")
	if s["cycle"] and s.has("inflation"):
		_figure(figures, "Inflation", "%+.1f" % s["inflation"], "points against normal", "How much faster or slower than normal consumer prices rose in the last four seasons.")
	if structure():
		_figure(figures, "Lost output", _lost(s["loss"]), "million EUR", "Output lost this season to floods, missing water and power cuts, with the deliveries and orders that then went missing.")
		if s["loss"] >= LEAST_LOSS:
			var line := _line(body)
			_causes(line, s["causes"])
			_why(line, "loss")
	if not s["cycle"]:
		_size_chart(body)
		return
	_gap_chart(body, s)
	var pair := _pair(body)
	var mood := _chart(pair, "Confidence", "Confidence", "points against the mean")
	_add(mood, "industry", Style.SERIES_MODEL, "Firms")
	_add(mood, "consumers", Style.SERIES_WARM, "Households")
	var demand := _chart(pair, "What is bought", "Demand", "% against the trend")
	_add(demand, "consumption", Style.SERIES_WARM, "Households")
	_add(demand, "investment", Style.SERIES_MODEL, "Investment")
	_add(demand, "exports", Style.SERIES_EXTRA, "Exports")
	_add(demand, "government", Style.SERIES_COMPARE, "Public sector")
	Style.text(body, "Confident firms invest more and confident households buy more. The orders pass through the industries of all states.", "small", true)
	var more := _fold(body, "more", "Prices, wages, interest and jobs")
	if more == null:
		return
	pair = _pair(more)
	if s.has("inflation"):
		var prices := _chart(pair, "Inflation", "Inflation", "points against normal")
		_add(prices, "inflation", Style.SERIES_WARM, "")
		var wages := _chart(pair, "Wages", "Wages", "% against the trend")
		_add(wages, "wage", Style.SERIES_MODEL, "Paid")
		_add(wages, "real_wage", Style.SERIES_WARM, "After inflation")
		pair = _pair(more)
	var rate := _chart(pair, "Interest and unemployment", "Against normal", "points")
	_add(rate, "interest", Style.SERIES_MODEL, "Interest rate")
	_add(rate, "unemployment", Style.SERIES_WARM, "Unemployment")
	if structure():
		var jobs := _chart(pair, "Jobs", "Jobs", "million")
		_add(jobs, "jobs", Style.SERIES_MODEL, "", 1.0e-6, s["structure_from"])


func _figure(row: Control, word: String, value: String, unit: String, tip: String) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 0)
	row.add_child(box)
	_tip(box, tip)
	Style.text(box, word, "kicker")
	Style.text(box, value, "figure")
	Style.text(box, unit, "small")
	for l in box.get_children():
		l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return box


## The causes of a loss in one line, the largest first.
func _causes(parent: Control, causes: PackedFloat64Array) -> void:
	var order := range(causes.size()).filter(func(k): return causes[k] >= LEAST_LOSS)
	order.sort_custom(func(a, b): return causes[a] > causes[b])
	var parts := PackedStringArray()
	for k in order:
		parts.append("%s: %s million EUR" % [CAUSE_NAMES[k], meur(causes[k])])
	if not parts.is_empty():
		Style.text(parent, " · ".join(parts), "small", true)


func _pair(parent: Control) -> HBoxContainer:
	return _line(parent, Style.SPACE_4)


func _chart(parent: Control, title: String, quantity: String, unit: String, height := 170.0) -> Control:
	var c := Chart.new("Year", quantity, unit, height)
	c.title = title
	c.min_x_span = 2.0
	c.max_y_ticks = 4
	parent.add_child(c)
	return c


## A line of the history; the years before the quarterly accounts have no swings and stay out.
func _add(chart: Control, key: String, color: Color, label: String, scale := 1.0, from := 0.0) -> void:
	var x := PackedFloat64Array()
	var y := PackedFloat64Array()
	for h in history:
		if h["cycle"] and h.has(key) and h["time"] >= from:
			x.append(h["time"])
			y.append(scale * h[key])
	chart.add_line(x, y, color, label)


## Economic output of every season so far, before the accounts by quarter begin.
func _size_chart(body: VBoxContainer) -> void:
	var c := _chart(body, "Economic output", "Economic output", "billion EUR a year", 200.0)
	var x := PackedFloat64Array()
	var y := PackedFloat64Array()
	for h in history:
		x.append(h["time"])
		y.append(h["gdp"] / 1000.0)
	c.add_line(x, y, Style.SERIES_PLAYER)


## Output against its normal level so far, and from the end of the record on the fan of possible paths.
func _gap_chart(body: VBoxContainer, s: Dictionary) -> void:
	var c := _chart(body, "Output against its normal level", "Difference", "%", 200.0)
	c.y_include = PackedFloat64Array([0.0])
	var ahead: bool = s["active"] or s["time"] >= s["simulated_from"] - 1.0
	_add(c, "gap", Style.SERIES_PLAYER, "So far" if ahead else "")
	if history[0]["time"] < s["simulated_from"] and s["time"] >= s["simulated_from"]:
		c.add_marker(s["simulated_from"], "simulated from here")
	if not ahead:
		return
	var fan: Dictionary = _read("fan")
	# The bands open at the present state.
	var share := func(key: String) -> PackedFloat64Array:
		var out := PackedFloat64Array([s["gap"]])
		for v in fan[key]:
			out.append(100.0 * (v - 1.0))
		return out
	# A value of the fan is the mean of its year.
	var middle := PackedFloat64Array([s["time"]])
	for y in fan["year"]:
		middle.append(y + 0.5)
	c.add_band(middle, share.call("p05"), share.call("p95"), Style.SERIES_COMPARE, "9 of 10 possible paths")
	c.add_band(middle, share.call("p25"), share.call("p75"), Style.SERIES_MODEL, "Half of the paths")
	Style.text(body, "The bands show 200 possible paths of the economy from today on. They are a spread, not a forecast: nobody knows which path comes. Your own decisions, floods and shortages are not in them.", "small", true)
	if not s["active"]:
		ClassMark.add(body, "economy_path")


## A part that folds away; null while it is folded.
func _fold(parent: Control, key: String, title: String) -> VBoxContainer:
	var is_open: bool = _open.get(key, false)
	var b := _button(parent, ("▾ " if is_open else "▸ ") + title, func():
		_open[key] = not is_open
		_again(), "QuietButton")
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	if not is_open:
		return null
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", Style.SPACE_1)
	parent.add_child(box)
	return box


# ---------------------------------------------------------------------------------------------
# Tables of states and industries
# ---------------------------------------------------------------------------------------------

## Columns of both tables: key, head, width, tooltip, unit.
const COLUMNS := [
	["value_added", "Value added", 104, "Million EUR a year at the prices of 2020: what is produced, without what was bought from others.", "million EUR a year"],
	["jobs", "Jobs", 78, "Employed people: those of 2022, moved with the output.", "persons"],
	["output", "Against normal", 104, "Output against its long-term trend.", "% against the trend"],
	["loss", "Lost", 84, "Output lost this season, million EUR: by floods, missing water and power cuts, and by the deliveries and orders that then went missing.", "million EUR a season"],
]


func _head(body: Control, table: String, first: String, last: String) -> void:
	var row := _line(body)
	var add := func(key: String, text: String, width: float, tip: String):
		var on_it: bool = _sort[table][0] == key
		var b := _button(row, text + ((" ▴" if _sort[table][1] else " ▾") if on_it else ""), func():
			_sort[table] = [key, not _sort[table][1] if on_it else key == "name"]
			_again(), "QuietButton")
		b.add_theme_font_size_override("font_size", 12)
		b.tooltip_text = Style.units((tip + "\n" if tip != "" else "") + "Click: sort by this column.")
		if width > 0.0:
			b.custom_minimum_size = Vector2(width, 0)
			b.alignment = HORIZONTAL_ALIGNMENT_RIGHT
		else:
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	add.call("name", first, 0.0, "")
	for c in COLUMNS:
		add.call(c[0], c[1], c[2], c[3])
	if last != "":
		add.call("water", last, 84.0, "Share of the water that industry uses.")
	else:
		var l := _cell(row, "Main cause", 130, "small")
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
	_why(row, "")
	var units := [["", 0.0]]
	for c in COLUMNS:
		units.append([c[4], c[2]])
	units.append(["% of the water of industry", 84.0] if last != "" else ["", 130.0])
	_why(_units(body, units), "")
	Style.rule(body, Style.HAIRLINE, Style.INK)


## The line under the heads of a table with the unit of every column of figures: [unit, width].
func _units(body: Control, columns: Array) -> HBoxContainer:
	var row := _line(body)
	row.name = "Units"
	row.set_meta("figures", columns.filter(func(c): return c[0] != "").size())
	for c in columns:
		var l := _cell(row, c[0], c[1], "caption")
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return row


func _sorted(table: String, list: Array) -> Array:
	var key: String = _sort[table][0]
	var up: bool = _sort[table][1]
	var out := list.duplicate()
	out.sort_custom(func(a, b):
		if a[key] == b[key]:
			return Language.text(a["name"]) < Language.text(b["name"])
		if key == "name":
			return (Language.text(a["name"]) < Language.text(b["name"])) == up
		return a[key] < b[key] if up else a[key] > b[key])
	return out


func _values(row: Control, d: Dictionary, role := "data") -> void:
	_cell(row, Style.grouped(d["value_added"]), COLUMNS[0][2], role)
	_cell(row, Style.grouped(d["jobs"]), COLUMNS[1][2], role)
	_cell(row, percent(100.0 * (d["output"] - 1.0)) if d["value_added"] > 0.0 else "-", COLUMNS[2][2], role)
	_cell(row, _lost(d["loss"]), COLUMNS[3][2], role)


func _page(cell: int) -> String:
	return "loss:%d" % cell if cell >= 0 else ""


func _fill_states(body: VBoxContainer) -> void:
	var states: Array = _read("places")["states"]
	var maps := HFlowContainer.new()
	maps.add_theme_constant_override("h_separation", Style.SPACE_1)
	body.add_child(maps)
	Style.text(maps, "Show on the map:", "label")
	for key in MAPS:
		var b := _button(maps, MAPS[key][0], func():
			panels._close_window()
			show_map(key))
		b.name = "Map_" + key
		b.disabled = key == "loss" and _largest("loss") < LEAST_LOSS
		b.tooltip_text = "Nothing was lost this season." if b.disabled else "Colours every region of the map by its state. The window closes; a note on the map leads back."
	_head(body, "states", "State", "")
	for s in _sorted("states", states):
		var row := _line(body)
		var at := states.find(s)
		var b := _button(row, s["name"], func():
			_state = at
			open_tab("industries"), "LinkLikeButton")
		b.tooltip_text = "Click: the industries of this state"
		var rest := Control.new()
		rest.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		rest.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(rest)
		_values(row, s)
		_cell(row, _cause(s["causes"]), 130, "small").horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
		_why(row, _page(s["cell"]) if s["loss"] >= LEAST_LOSS else "")
		Style.rule(body, Style.HAIRLINE, Style.RULE)
	var season: Dictionary = _read("season")
	var row := _line(body)
	_cell(row, "All states", 0)
	var all := _sum(states)
	all["loss"] = _country_loss()
	_values(row, all)
	_cell(row, _cause(season["causes"]), 130, "small").horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
	_why(row, "loss" if _country_loss() >= LEAST_LOSS else "")
	_unnamed(body, states)
	Style.text(body, "Why? opens the industry of the state that lost most. Click a state to see all its industries.", "small", true)


## What the loss of the country has beside the cells: the model names no cell with a very small loss, and firms elsewhere that
## took over orders gain.
func _unnamed(body: Control, rows: Array) -> void:
	var named := 0.0
	for r in rows:
		named += maxf(r["loss"], 0.0)
	var rest := _country_loss() - named
	if rest >= LEAST_LOSS:
		Style.text(body, "Another %s million EUR were lost in many places, each too small to name." % meur(rest), "small", true)
	elif rest <= -LEAST_LOSS:
		Style.text(body, "Firms elsewhere gained %s million EUR in all from orders that others could not fill." % meur(-rest), "small", true)


func _largest(key: String) -> float:
	var top := 0.0
	for s in _read("places")["states"]:
		top = maxf(top, s[key])
	return top


## Sum of rows; the output is the mean by the value added at the trend.
static func _sum(rows: Array) -> Dictionary:
	var out := {"value_added": 0.0, "jobs": 0.0, "loss": 0.0, "water": 0.0, "output": 1.0, "cell": -1}
	var normal := 0.0
	var most := 0.0
	for r in rows:
		for key in ["value_added", "jobs", "loss", "water"]:
			out[key] += r[key]
		if r["output"] > 0.0:
			normal += r["value_added"] / r["output"]
		if r["cell"] >= 0 and r["loss"] > most:
			most = r["loss"]
			out["cell"] = r["cell"]
	if normal > 0.0:
		out["output"] = out["value_added"] / normal
	return out


## The industries of the chosen state, or of the country.
func _industries() -> Array:
	var places: Dictionary = _read("places")
	var all: Array = places["industries"]
	if _state < 0:
		return all
	var cells: Dictionary = places["cells"]
	var out := []
	for i in all.size():
		var c := _state * all.size() + i
		out.append({"name": all[i]["name"], "product": all[i]["product"], "section": all[i]["section"],
			"output": cells["output"][c], "value_added": cells["value_added"][c], "jobs": cells["jobs"][c],
			"loss": cells["loss"][c], "water": cells["water"][c], "cell": c if cells["loss"][c] > 0.0 else -1})
	return out


func _state_choice(row: Control) -> void:
	var choice := OptionButton.new()
	choice.focus_mode = Control.FOCUS_NONE
	choice.add_theme_font_size_override("font_size", 13)
	choice.add_item("All states")
	for s in _read("places")["states"]:
		choice.add_item(s["name"])
	choice.select(_state + 1)
	choice.item_selected.connect(func(i: int):
		_state = i - 1
		_all_firms = false
		_again())
	row.add_child(choice)


func _fill_industries(body: VBoxContainer) -> void:
	var list := _industries()
	var line := _line(body)
	Style.text(line, "Industries of", "label").size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_state_choice(line)
	var losers := list.filter(func(i): return i["loss"] >= LEAST_LOSS)
	losers.sort_custom(func(a, b): return a["loss"] > b["loss"])
	if losers.is_empty():
		Style.text(body, "No industry lost output to floods, missing water or power cuts this season.", "body", true)
	else:
		Style.text(body, "Lost most this season", "title")
		for i in losers.slice(0, 3):
			var row := _line(body)
			_cell(row, i["name"], 0)
			_cell(row, "%s million EUR" % meur(i["loss"]), 130)
			_why(row, _page(i["cell"]))
	Style.gap(body, Style.SPACE_1)
	_head(body, "industries", "Industry", "Water")
	var sections := []
	for id in SECTION_NAMES:
		var rows := list.filter(func(i): return i["section"] == id)
		if rows.is_empty():
			continue
		var sum := _sum(rows)
		sum["name"] = SECTION_NAMES[id]
		sum["section"] = id
		sum["rows"] = rows
		sections.append(sum)
	for s in _sorted("industries", sections):
		var single: bool = s["rows"].size() == 1
		var is_open: bool = _open.get(s["section"], false) and not single
		var row := _line(body)
		if single:
			_cell(row, SECTION_NAMES[s["section"]], 0)
		else:
			var b := _button(row, ("▾ " if is_open else "▸ ") + s["name"], func():
				_open[s["section"]] = not is_open
				_again(), "QuietButton")
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b.tooltip_text = "%d industries" % s["rows"].size()
		_values(row, s)
		_water(row, s)
		_why(row, _page(s["cell"]) if s["loss"] >= LEAST_LOSS else "")
		if is_open:
			for i in _sorted("industries", s["rows"]):
				var inner := _line(body)
				var indent := Control.new()
				indent.custom_minimum_size = Vector2(Style.SPACE_3, 0)
				inner.add_child(indent)
				_cell(inner, i["name"], 0, "label")
				_values(inner, i, "label")
				_water(inner, i, "label")
				_why(inner, _page(i["cell"]) if i["loss"] >= LEAST_LOSS else "")
		Style.rule(body, Style.HAIRLINE, Style.RULE)
	if _state < 0:
		_unnamed(body, sections)
	var asked: float = _read("places")["industrial_water_m3"]
	if asked > 0.0:
		Style.text(body, "Industry asked for %.1f million m3 of water this season. The column Water shows who uses it in the whole country: output times the water each product needs." % (asked / 1.0e6), "small", true)


func _water(row: Control, d: Dictionary, role := "data") -> void:
	_cell(row, "%.1f %%" % (100.0 * d["water"]) if d["water"] >= 0.0005 else "-", 84, role)


# ---------------------------------------------------------------------------------------------
# Firms
# ---------------------------------------------------------------------------------------------

## The name of a firm: a real one always says that its future is simulated.
static func firm_name(firm: String, fictional: bool) -> String:
	return firm if fictional else "%s (simulated)" % firm


func _fill_firms(body: VBoxContainer) -> void:
	var f: Dictionary = _read("firms")
	var real: bool = f["firms"].any(func(x): return not x["fictional"])
	if real:
		var note := PanelContainer.new()
		note.add_theme_stylebox_override("panel", Style.story_box(Style.Level.NOTE))
		body.add_child(note)
		Style.text(note, "The names and sizes of large firms are real, their fate here is not: what happens to them is drawn by the game and says nothing about the real firm. The accounts of a real firm are not shown.", "body", true)
	var pair := _pair(body)
	var left := VBoxContainer.new()
	var right := VBoxContainer.new()
	for box in [left, right]:
		box.add_theme_constant_override("separation", Style.SPACE_1)
		box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		box.size_flags_stretch_ratio = 1.0
		pair.add_child(box)
	Style.gap(left, Style.SPACE_1)
	Style.gap(right, Style.SPACE_1)
	_fill_failures(left, f)
	_fill_rates(right)
	Style.text(body, "Named firms", "title")
	var tools := _line(body)
	var search := LineEdit.new()
	search.name = "FirmSearch"
	search.placeholder_text = "Search a firm"
	search.clear_button_enabled = true
	search.text = _search
	search.custom_minimum_size = Vector2(190, 0)
	search.add_theme_font_size_override("font_size", 13)
	search.text_changed.connect(func(t: String):
		_search = t
		_all_firms = false
		_fill_firm_rows())
	tools.add_child(search)
	_state_choice(tools)
	var used := {}
	for x in f["firms"]:
		used[x["product"].left(1)] = true
	var ids := SECTION_NAMES.keys().filter(func(id): return used.has(id))
	var choice := OptionButton.new()
	choice.focus_mode = Control.FOCUS_NONE
	choice.add_theme_font_size_override("font_size", 13)
	choice.add_item("All industries")
	for id in ids:
		choice.add_item(SECTION_NAMES[id])
	choice.select(ids.find(_section) + 1)
	choice.item_selected.connect(func(i: int):
		_section = "" if i == 0 else ids[i - 1]
		_all_firms = false
		_fill_firm_rows())
	tools.add_child(choice)
	_firm_rows = VBoxContainer.new()
	_firm_rows.add_theme_constant_override("separation", Style.SPACE_1)
	body.add_child(_firm_rows)
	_fill_firm_rows()


func _fill_failures(box: Control, f: Dictionary) -> void:
	Style.text(box, "Failed this season", "title")
	if f["failed"].is_empty():
		Style.text(box, "No named firm failed.", "body", true)
	for x in f["failed"]:
		Style.text(box, firm_name(x["name"], x["fictional"]), "data", true)
		Style.text(box, "%s, %s. A new firm takes its place." % [_industry_name(x["product"]), x["state"]], "small", true)
	var now: float = _read("season")["time"]
	var before := failures.filter(func(e): return e[0] < now)
	if before.is_empty():
		return
	var list := _fold(box, "failures", "Earlier failures (%d)" % before.size())
	if list == null:
		return
	before.reverse()
	if before.size() > FAILURE_ROWS:
		Style.text(list, "The latest %d:" % FAILURE_ROWS, "small", true)
	for e in before.slice(0, FAILURE_ROWS):
		Style.text(list, "%d: %s" % [int(e[0]), firm_name(e[1], e[2])], "label", true)
		Style.text(list, "%s, %s" % [e[3], e[4]], "small", true)


func _fill_rates(box: Control) -> void:
	var d: Dictionary = _read("detail")
	Style.text(box, "Insolvent and founded", "title")
	var ids: Array = d["insolvencies"].keys()
	ids.sort_custom(func(a, b): return d["insolvencies"][a] > d["insolvencies"][b])
	var list := _line(box)
	_cell(list, "of 100 firms a year", 0, "small")
	_cell(list, "insolvent", 80, "small", "Firms that cannot pay their debts, of 100 firms a year.")
	_cell(list, "founded", 80, "small", "New firms, of 100 firms a year.")
	Style.rule(box, Style.HAIRLINE, Style.INK)
	for id in ids:
		var row := _line(box)
		_cell(row, SECTION_NAMES.get(id, id), 0, "label")
		_cell(row, "%.1f" % d["insolvencies"][id], 80)
		_cell(row, "%.1f" % d["births"].get(id, 0.0), 80)


## The firms that match the search and the choices, the largest in their industry first.
func found_firms() -> Array:
	var places: Dictionary = _read("places")
	var state: String = "" if _state < 0 else places["states"][_state]["name"]
	var t := _search.strip_edges().to_lower()
	var out: Array = _read("firms")["firms"].filter(func(x):
		return (state == "" or x["state"] == state) and (_section == "" or x["product"].left(1) == _section) and (t == "" or t in x["name"].to_lower()))
	out.sort_custom(func(a, b): return a["share"] > b["share"] or (a["share"] == b["share"] and a["name"] < b["name"]))
	return out


func _fill_firm_rows() -> void:
	for c in _firm_rows.get_children():
		_firm_rows.remove_child(c)
		c.queue_free()
	var list := found_firms()
	if list.is_empty():
		Style.text(_firm_rows, "No firm matches.", "body")
		return
	var head := _line(_firm_rows)
	_cell(head, "Firm", 0, "small")
	_cell(head, "Industry", 0, "small")
	_cell(head, "State", 112, "small").horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
	_cell(head, "Share", 72, "small", "Share of the firm in the output of its industry in its state, 60 % at most: large firms also report what they make elsewhere.")
	_cell(head, "Its industry", 86, "small", "Output of its industry in its state against the long-term trend. The accounts of the firm itself are not known.")
	_units(_firm_rows, [["", 0.0], ["", 0.0], ["", 112.0], ["% of the industry", 72.0], ["% against the trend", 86.0]])
	Style.rule(_firm_rows, Style.HAIRLINE, Style.INK)
	var places: Dictionary = _read("places")
	var names := places["states"].map(func(s): return s["name"]) as Array
	var at := {}
	for i in places["industries"].size():
		at[places["industries"][i]["product"]] = i
	var n: int = at.size()
	for x in list.slice(0, list.size() if _all_firms else FIRM_ROWS):
		var row := _line(_firm_rows)
		var tip := firm_name(x["name"], x["fictional"])
		if x.has("equity"):
			tip += "\n" + "Own money: %.0f %% of all it owns. Cash: %.0f %%. An invented firm." % [x["equity"], x["cash"]]
		elif x["fictional"]:
			tip += "\n" + "An invented firm."
		_cell(row, firm_name(x["name"], x["fictional"]), 0, "data", tip)
		var industry: Dictionary = places["industries"][at[x["product"]]]
		_cell(row, industry["name"], 0, "label", industry["name"])
		_cell(row, x["state"], 112, "label").horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
		_cell(row, "%.0f %%" % (100.0 * x["share"]) if x["share"] >= 0.01 else "< 1 %", 72)
		_cell(row, percent(100.0 * (places["cells"]["output"][names.find(x["state"]) * n + at[x["product"]]] - 1.0)), 86)
		Style.rule(_firm_rows, Style.HAIRLINE, Style.RULE)
	if list.size() > FIRM_ROWS:
		_button(_firm_rows, "Show fewer" if _all_firms else "Show all %d" % list.size(), func():
			_all_firms = not _all_firms
			_fill_firm_rows.call_deferred(), "LinkLikeButton")


# ---------------------------------------------------------------------------------------------
# The map
# ---------------------------------------------------------------------------------------------

## Colours every region by the figure `key` (MAPS) of its state, with a note on the map.
func show_map(key: String) -> void:
	var states: Array = _read("places")["states"]
	var top := _largest(key)
	if top <= 0.0:
		clear_map()
		return
	if _unit_states.is_empty():
		_unit_states = api.economy_unit_states()
	if analysis != null and analysis.active():
		analysis.clear()
	var severity := PackedFloat32Array()
	severity.resize(_unit_states.size())
	var unknown := PackedByteArray()
	unknown.resize(_unit_states.size())
	for u in _unit_states.size():
		var s := _unit_states[u]
		# The ramp of the shader begins at 0.1; 0 stays without colour.
		severity[u] = 0.1 + 0.9 * states[s][key] / top if s >= 0 and states[s][key] > 0.0 else 0.0
	views.set_find(severity, unknown, true, name, MAPS[key][2])
	map_shows = key
	_chip_label.text = MAPS[key][1]
	_chip_low.text = "0"
	_chip_high.text = Style.units(("%s jobs" % Style.grouped(top)) if key == "jobs" else "%s million EUR" % meur(top))
	_chip_key.ramp = MAPS[key][2]
	_chip_key.queue_redraw()
	_chip.visible = true


func clear_map() -> void:
	map_shows = ""
	if _chip != null:
		_chip.visible = false
	views.set_find(PackedFloat32Array(), PackedByteArray(), false, name)


func _build_chip() -> void:
	var made: Array = layout.add_region_panel(false, 0, 0.3)
	_chip = made[0]
	_chip.visible = false
	_chip_label = Style.text(made[1], "", "title")
	var row := _line(made[1])
	_chip_low = Style.text(row, "", "small")
	_chip_key = ColourKey.new()
	_chip_key.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_chip_key)
	_chip_high = Style.text(row, "", "small")
	var actions := Parts.actions(made[1])
	Parts.button(actions, "Back to the table", func():
		tab = "states"
		if panels != null:
			panels.open_window("economy"))
	Parts.hide(actions, clear_map)


## The colours of the map from none to the largest value.
class ColourKey:
	extends Control

	var ramp: Array = Style.RAMP_USE

	func _init() -> void:
		custom_minimum_size = Vector2(120, 14)

	func _draw() -> void:
		var n := 24
		for i in n:
			var x := float(i) / (n - 1)
			var c: Color = ramp[0].lerp(ramp[1], x * 2.0) if x < 0.5 else ramp[1].lerp(ramp[2], x * 2.0 - 1.0)
			draw_rect(Rect2(size.x * i / n, 0, size.x / n + 1.0, size.y), c)
		draw_rect(Rect2(Vector2.ZERO, size), Style.RULE, false, 1.0)


# ---------------------------------------------------------------------------------------------
# Water decisions
# ---------------------------------------------------------------------------------------------

## What the economy around a planned work has to lose (build panel), "" when there is nothing to say. It is the rule of the loss
## model for the state of the work and what the last season lost there; the effect of the work itself is not computed.
func exposure_text(tool: String, units: PackedInt32Array) -> String:
	var water: bool = tool in WATER_TOOLS
	var flood: bool = tool in FLOOD_TOOLS
	if not (water or flood) or units.is_empty() or not structure():
		return ""
	var key := str(units)
	if not _cache.has(key):
		calls += 1
		_cache[key] = api.economy_exposure(units)
	var e: Dictionary = _cache[key]
	var lines := PackedStringArray()
	for s in e.get("states", []):
		if water and s["most"].size() == 3:
			lines.append("%s: each percent of missing water stops %s million EUR of output a season, most in %s." % [s["name"], meur(s["per_percent"]), ", ".join(s["most"])])
			if s["lost_water"] >= LEAST_LOSS:
				lines.append("Last season it was %s million EUR." % meur(s["lost_water"]))
		if flood:
			if s["lost_flood"] >= LEAST_LOSS:
				lines.append("%s: last season floods stopped %s million EUR of output." % [s["name"], meur(s["lost_flood"])])
			elif not water:
				lines.append("%s: every 10 million EUR of flood damage stop %s million EUR of output." % [s["name"], meur(10.0 * e["per_damage"])])
	return "\n".join(lines)


## The loss by missing water in the Supply window, with its page.
func add_supply_line(box: Control, p_panels) -> void:
	panels = p_panels
	if not structure():
		return
	var causes: PackedFloat64Array = _read("season")["causes"]
	var lost := causes[1] + causes[3]
	if lost < LEAST_LOSS:
		return
	var row := _line(box)
	Style.text(row, "Missing water stopped %s million EUR of output this season." % meur(lost), "body", true)
	_why(row, "loss")
	_button(row, "By state", func():
		tab = "states"
		panels.open_window("economy"), "LinkLikeButton")
