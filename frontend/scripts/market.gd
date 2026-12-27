extends RefCounted
## Tab "Market" of the Economy window (docs/modules/market.md, section 5): the index of the share market with its record, the fan of
## possible paths, what moved it, the news of a season (market_news.gd), valuation and dividends, and the listed firms. It reads `UpstreamActions.market_season`,
## `market_history`, `market_firms` and `market_fan` (sim/upstream-godot/src/market_api.rs) through the cache of economy.gd and changes
## nothing: there is no lever on this tab.

const Style := preload("res://scripts/style.gd")
const Chart := preload("res://scripts/chart.gd")

const News := preload("res://scripts/market_news.gd")

## What the evidence allows to say (docs/modules/market.md, sections 2 and 4), one sentence each.
const NOTES := [
	"The market follows the profits and the surprises of the economic model and does not move the economy; shares cannot be bought.",
	"What you see is one path, drawn by the seed of this game, and not a forecast.",
]
## Parts of a change: key of `market_season`, name, words when it lifted and when it lowered the index, tooltip.
const PARTS := [
	["surprises", "News from the economy abroad", "the economy abroad did better than expected", "the economy abroad did worse than expected", "Growth and confidence in the euro area against what was expected of them."],
	["profits", "Profits of the firms", "the profits of the firms grew", "the profits of the firms fell", "Profits follow the output of the country, those of the season before included."],
	["reversion", "Return to the usual price", "shares had been cheap", "shares had been dear", "Shares that are dear for their profits lose a part of that every season, cheap ones gain it back."],
	["unexplained", "Moods without a known cause", "the mood of the investors rose without a known cause", "the mood of the investors fell without a known cause", "In the real record too, most of the ups and downs cannot be explained by the economy."],
]
## Parts of the change of a share: key of `moves` in `market_firms`, name in the table, tooltip.
const FIRM_PARTS := [
	["sector", "its sector", "The index of its sector, banks and insurers or all other firms."],
	["business", "its profits", "The output of its industry in its state against that of the economy, and the money that the firm has kept."],
	["links", "a failed partner", "Deliveries and orders that went missing with a failed supplier or customer."],
	["own", "chance", "Drawn by the game: no data of single shares are used."],
]
## Changes below this count as none, percent.
const LEAST_CHANGE := 0.5
const CURVE := Vector2(96, 24)
const MOVED_BY := 96.0

var economy  # economy.gd


## The index and its change in one sentence with the largest part of the change.
static func headline(s: Dictionary) -> String:
	var change: float = s["change"]
	if absf(change) < LEAST_CHANGE:
		return "Share prices hardly moved this season"
	if not s["simulated"]:
		return ("Share prices rose by %.1f %% this season" if change > 0.0 else "Share prices fell by %.1f %% this season") % absf(change)
	var up := change > 0.0
	var most := cause(s)
	var why: String = PARTS[most][2 if up else 3]
	return ("Share prices rose by %.1f %%, mostly because %s" if up else "Share prices fell by %.1f %%, mostly because %s") % [absf(change), why]


## The part that did most in the direction of the change.
static func cause(s: Dictionary) -> int:
	var sign_of := signf(s["change"])
	var most := 0
	for i in PARTS.size():
		if s[PARTS[i][0]] * sign_of > s[PARTS[most][0]] * sign_of:
			most = i
	return most


## The parts of the change in percent of the index; they add up to the change.
static func parts(s: Dictionary) -> PackedFloat64Array:
	var points := 0.0
	for p in PARTS:
		points += s[p[0]]
	var scale: float = s["change"] / points if absf(points) > 1e-6 else 1.0
	var out := PackedFloat64Array()
	for p in PARTS:
		out.append(scale * s[p[0]])
	return out


func fill(p_economy, body: VBoxContainer) -> void:
	economy = p_economy
	var s: Dictionary = economy._read("market")
	var past: Dictionary = economy._read("market_past")
	Style.text(body, headline(s), "headline", true)
	for note in NOTES:
		Style.text(body, note, "small", true)
	var figures: Control = economy._line(body, Style.SPACE_5)
	economy._figure(figures, s["name"], Style.grouped(s["index"]), "points", "All listed firms together, after inflation. 100 points are the start of the record.")
	economy._figure(figures, "This season", economy.percent(s["change"]), "against the last one", "Change of the index since the last season, after inflation.")
	economy._figure(figures, "Price for the profits", economy.percent(s["valuation"]), "against the mean", "How dear shares are for the profits behind them, against the long-term mean.")
	economy._figure(figures, "Dividends", "%.1f" % s["dividend_yield"], "% of the price a year", "What the firms pay out to their owners in a year. Estimated from all firms of the country.")
	if s["simulated"] and s["stress"]:
		Style.text(body, "The market is nervous: large moves in both directions are likelier than usual.", "body", true)
	_index_chart(body, s, past)
	if s["simulated"]:
		_causes(body, s, past)
		News.fill(economy, body, past)
	var pair: Control = economy._pair(body)
	for c in [["Price for the profits", "Against the mean", "%", "valuation"], ["Dividends", "Dividends", "% of the price a year", "dividend_yield"]]:
		var chart: Control = economy._chart(pair, c[0], c[1], c[2])
		_lines(chart, past, c[3], "", Style.SERIES_PLAYER)
	_firms(body, past)


# ---------------------------------------------------------------------------------------------
# The index
# ---------------------------------------------------------------------------------------------

## The record in grey and the simulated seasons in `color`; one line of both meets at the last quarter of the record.
func _lines(chart: Control, past: Dictionary, key: String, label: String, color: Color) -> void:
	var n: int = past["time"].size()
	var from: int = mini(past["simulated_from"], n)
	chart.add_line(past["time"].slice(0, from), past[key].slice(0, from), Style.SERIES_RECORD, "Record" if label != "" else "", 2.0, false, past["quarter"].slice(0, from))
	if from < n:
		var start := maxi(from - 1, 0)
		chart.add_line(past["time"].slice(start), past[key].slice(start), color, label, 2.0, false, past["quarter"].slice(start))


func _index_chart(body: Control, s: Dictionary, past: Dictionary) -> void:
	var sectors: bool = economy._open.get("sectors", false)
	var row: Control = economy._line(body, Style.SPACE_1)
	for choice in [["All shares", false], ["Banks and other firms", true]]:
		var b: Button = economy._button(row, choice[0], func():
			economy._open["sectors"] = choice[1]
			economy._again())
		b.name = "Sectors" if choice[1] else "Index"
		b.toggle_mode = true
		b.set_pressed_no_signal(sectors == choice[1])
	var c: Control = economy._chart(body, s["name"], "Index", "points", 230.0)
	c.log_y = true
	c.max_y_ticks = 6
	if sectors:
		var names: PackedStringArray = past["quarter"]
		c.add_line(past["time"], past["others"], Style.SERIES_EXTRA, "Other firms", 2.0, false, names)
		c.add_line(past["time"], past["financials"], Style.SERIES_MODEL, "Banks and insurers", 2.0, false, names)
	else:
		_lines(c, past, "index", "So far", Style.SERIES_PLAYER)
	if past["simulated_from"] < past["time"].size():
		c.add_marker(past["time"][past["simulated_from"]], "simulated from here")
	_crises(c, past["time"][0])
	var ago := News.chosen(economy) if s["simulated"] else 0
	if ago > 0:
		c.add_marker(past["time"][past["time"].size() - 1 - ago], "season of the news below")
	if s["simulated"] and not sectors:
		# A value of the fan is the index in the last season of its year.
		var fan: Dictionary = economy._read("market_fan")
		var x := PackedFloat64Array([s["time"]])
		var ends := {}
		for q in ["p05", "p25", "p75", "p95"]:
			ends[q] = PackedFloat64Array([s["index"]])
		for i in fan["year"].size():
			var at: float = fan["year"][i] + 0.75
			if at > s["time"]:
				x.append(at)
				for q in ends:
					ends[q].append(fan[q][i])
		c.add_band(x, ends["p05"], ends["p95"], Style.SERIES_COMPARE, "9 of 10 possible paths")
		c.add_band(x, ends["p25"], ends["p75"], Style.SERIES_MODEL, "Half of the paths")
	Style.text(body, "The record is computed from the financial accounts of the country. It is not an official index. Equal steps in height are equal changes in percent.", "small", true)
	if s["simulated"] and not sectors:
		Style.text(body, "The bands show 200 possible paths from today on: a spread, not a forecast.", "small", true)


## Crises of the economy as thin lines; the word stands at the last one only, so that the words do not overlap.
func _crises(chart: Control, from: float) -> void:
	var starts := PackedFloat64Array()
	var before := false
	for h in economy.history:
		var now: bool = h.get("crisis", false)
		if now and not before and h["time"] >= from:
			starts.append(h["time"])
		before = now
	for i in starts.size():
		chart.add_marker(starts[i], "economic crisis" if i == starts.size() - 1 else "", Style.SERIES_WARM)


## What moved the index this season, and the way of the index within it.
func _causes(body: Control, s: Dictionary, past: Dictionary) -> void:
	var pair: Control = economy._pair(body)
	var left := VBoxContainer.new()
	left.add_theme_constant_override("separation", Style.SPACE_1)
	left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pair.add_child(left)
	Style.text(left, "What moved it this season", "title")
	economy._units(left, [["", 0.0], ["% of the index", 90.0]])
	var values := parts(s)
	for i in PARTS.size():
		var row: Control = economy._line(left)
		economy._cell(row, PARTS[i][1], 0, "label", PARTS[i][4])
		economy._cell(row, economy.percent(values[i]), 90)
	Style.rule(left, Style.HAIRLINE, Style.INK)
	var sum: Control = economy._line(left)
	economy._cell(sum, "Together", 0)
	economy._cell(sum, economy.percent(s["change"]), 90)
	var weeks: PackedFloat64Array = past.get("weeks", PackedFloat64Array())
	if weeks.is_empty() or past["index"].size() < 2:
		return
	var chart := Chart.new("Week of the season", "Index", "points", 170.0)
	chart.title = "Within the season"
	chart.whole_years = true
	chart.max_y_ticks = 4
	pair.add_child(chart)
	var y := PackedFloat64Array([past["index"][-2]])
	y.append_array(weeks)
	chart.add_line(range(y.size()), y, Style.SERIES_PLAYER)
	chart.tooltip_text = "Only the first and the last point are results. The way between them is drawn by chance."


# ---------------------------------------------------------------------------------------------
# The listed firms
# ---------------------------------------------------------------------------------------------

func _firms(body: Control, past: Dictionary) -> void:
	Style.gap(body, Style.SPACE_1)
	Style.text(body, "Listed firms", "title")
	var firms: Array = economy._read("market_firms")["firms"].duplicate()
	if firms.is_empty():
		Style.text(body, "Single firms are shown from the simulated years on. Real prices of single shares are not used.", "body", true)
		return
	if firms.any(func(f): return not f["fictional"]):
		Style.text(body, "The names are real, the prices are not: every firm starts at 100 with the simulated years, and what follows is drawn by the game. It says nothing about the real share.", "small", true)
	firms.sort_custom(func(a, b): return a["index"] > b["index"] or (a["index"] == b["index"] and a["name"] < b["name"]))
	var head: Control = economy._line(body)
	economy._cell(head, "Firm", 0, "small")
	economy._cell(head, "Industry", 0, "small")
	economy._cell(head, "Share price", 90, "small", "100 is the price at the start of the simulated years, or at the listing of a new firm. After inflation.")
	economy._cell(head, "This season", 84, "small")
	economy._cell(head, "Moved by", MOVED_BY, "small", "What did most in the direction of the change. Point at a word to see all parts.")
	economy._cell(head, "So far", CURVE.x, "small", "The course since the start. Click a curve to enlarge it.")
	economy._units(body, [["", 0.0], ["", 0.0], ["100 at the start", 90.0], ["% change", 84.0], ["", MOVED_BY], ["", CURVE.x]])
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for f in firms:
		var row: Control = economy._line(body)
		row.set_meta("firm", f["name"])
		var name: String = economy.firm_name(f["name"], f["fictional"])
		var where: String = "%s, %s" % [f["industry"], f["state"]]
		var l: Label = null
		if f["failed"]:
			l = economy._cell(row, name, 0, "data", where)
		else:
			_firm_link(row, f["name"], name, where)
		economy._cell(row, f["industry"], 0, "label", f["industry"])
		if f["failed"]:
			l.draw.connect(_strike.bind(l))
			economy._cell(row, "insolvent", 90 + 84 + MOVED_BY + 2 * Style.SPACE_2, "label", "The share is worthless. After some years a new firm takes its place on the list.")
		else:
			var h: PackedFloat32Array = f["history"]
			var before := h[-2] if h.size() > 1 else 100.0
			economy._cell(row, Style.grouped(f["index"]), 90)
			var change: float = 100.0 * (f["index"] / before - 1.0) if before > 0.0 else 0.0
			economy._cell(row, economy.percent(change) if before > 0.0 else "new", 84)
			economy._cell(row, moved_by(f["moves"], change), MOVED_BY, "label", moved_tip(f["moves"], change))
		var curve := Course.new()
		var part := listing(f["history"])
		curve.values = f["history"].slice(part.x, part.y)
		curve.opened.connect(_enlarge.bind(f, name))
		row.add_child(curve)
		Style.rule(body, Style.HAIRLINE, Style.RULE)


## The name of a listed firm as a link to its row in the tab Firms.
func _firm_link(row: Control, firm: String, name: String, tip: String) -> void:
	var b: Button = economy._button(row, name, func(): economy.open_firm(firm), "LinkLikeButton")
	b.name = "Firm"
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	b.custom_minimum_size = Vector2(80, 0)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.tooltip_text = tip + "\n" + "Click: show it in the tab Firms"


## The parts of the change of a share in percent; they add up to `change`. Empty for a share without them (new or failed).
static func firm_parts(moves: Dictionary, change: float) -> PackedFloat64Array:
	var out := PackedFloat64Array()
	if moves.is_empty():
		return out
	var points := 0.0
	for p in FIRM_PARTS:
		points += moves[p[0]]
	for p in FIRM_PARTS:
		out.append(moves[p[0]] * (change / points if absf(points) > 1e-6 else 1.0))
	return out


## What did most in the direction of the change, "-" when the share hardly moved.
static func moved_by(moves: Dictionary, change: float) -> String:
	var values := firm_parts(moves, change)
	if values.is_empty() or absf(change) < LEAST_CHANGE:
		return "-"
	var most := 0
	for i in values.size():
		if values[i] * signf(change) > values[most] * signf(change):
			most = i
	return FIRM_PARTS[most][1]


## All parts of the change, one a line.
static func moved_tip(moves: Dictionary, change: float) -> String:
	var values := firm_parts(moves, change)
	var lines := PackedStringArray()
	for i in values.size():
		if FIRM_PARTS[i][0] != "links" or values[i] != 0.0:
			lines.append("%s: %+.1f %%. %s" % [FIRM_PARTS[i][1], values[i], FIRM_PARTS[i][2]])
	return "\n".join(lines)


## The part of the history of a share that belongs to the present listing (or to the last one of a failed firm): first and end.
static func listing(history: PackedFloat32Array) -> Vector2i:
	var end := history.size()
	while end > 0 and history[end - 1] <= 0.0:
		end -= 1
	var start := end
	while start > 0 and history[start - 1] > 0.0:
		start -= 1
	return Vector2i(start, end)


## A line through every line of the text of `l`.
static func _strike(l: Label) -> void:
	var line := l.get_line_height()
	var width := l.get_theme_font("font").get_string_size(l.tr(l.text), HORIZONTAL_ALIGNMENT_LEFT, -1, l.get_theme_font_size("font_size")).x
	var y := (l.size.y - line * l.get_line_count()) / 2.0
	for i in l.get_line_count():
		var end := minf(width - i * l.size.x, l.size.x) if l.get_line_count() > 1 else minf(width, l.size.x)
		if end > 0.0:
			l.draw_line(Vector2(0, y + line * (i + 0.55)), Vector2(end, y + line * (i + 0.55)), Style.INK, 1.2)


func _enlarge(f: Dictionary, name: String) -> void:
	var big := Chart.new("Year", "Share price", "100 at the start", 400.0)
	big.title = name
	big.min_x_span = 2.0
	big.max_y_ticks = 9
	var x := PackedFloat64Array()
	var part := listing(f["history"])
	for i in range(part.x, part.y):
		x.append(f["from"] + i / 4.0)
	big.add_line(x, f["history"].slice(part.x, part.y), Style.SERIES_PLAYER)
	Chart.enlarge(big, name, economy.get_tree())


## The course of a share in a row of the table, on a logarithmic scale; a click opens it as a chart.
class Course:
	extends Control

	signal opened

	var values := PackedFloat32Array()

	func _init() -> void:
		custom_minimum_size = CURVE
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		tooltip_text = "Click: enlarge"

	func _gui_input(event: InputEvent) -> void:
		if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
			opened.emit()
			accept_event()

	func _draw() -> void:
		var low := INF
		var high := -INF
		for v in values:
			low = minf(low, log(v))
			high = maxf(high, log(v))
		if values.size() < 2 or high < low:
			return
		# Small moves stay small: the curve is at least a doubling high.
		var middle := (low + high) / 2.0
		var half := maxf((high - low) / 2.0, log(2.0) / 2.0)
		var at := func(i: int) -> Vector2:
			return Vector2(size.x * i / (values.size() - 1), 2.0 + (size.y - 4.0) * (middle + half - log(values[i])) / (2.0 * half))
		for i in range(1, values.size()):
			draw_line(at.call(i - 1), at.call(i), Style.SERIES_PLAYER, 1.2, true)
