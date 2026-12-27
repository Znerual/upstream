extends RefCounted
## The readings "Load" and "Condition" of the map layer "Transport" (transport_map.gd; docs/modules/views.md, "Transport links"): how many
## persons use a road or a railway, how much of its capacity is in use, in what condition it is, and a panel for one line. It reads
## `UpstreamActions.economy_travel_lines` (sim/upstream-godot/src/travel_api.rs) through the cache of economy.gd and changes nothing.
##
## Every figure names its basis, because they differ much: a count, a timetable, a rule that fills a line without a count, or an
## estimate of the model. Red stays with the closures.

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Parts := preload("res://scripts/panel_parts.gd")

const READINGS := {"closures": "Closures", "load": "Traffic load", "condition": "Condition"}
const READING_TIPS := {
	"closures": "Lines closed or slowed this season, and the detours of the freight.",
	"load": "How many persons use a line, and how much of its capacity is in use.",
	"condition": "How worn a line is.",
}
const OFF := "This game does not simulate the travel of persons: that part of the economic model is switched off or has no data for this map."
const ABROAD := "Travellers from abroad are missing: lines to the border show far too few persons."
const RULE := "Dashed lines have no count. A rule fills their traffic, and it is probably too high."
const RULE_LINE := "This line has no count. A rule fills its traffic, and it is probably too high."
const BASE := "Counts, timetable and rules are those of 2024; the simulation moves them on. Railway times are the mean of all trains in that timetable; lines abroad and four lines at home have estimates."
const NEW_LINE := "A new line has no count yet, and in one of two tests on new lines the simulation was far too high. The number of persons is therefore a range from half to twice its figure. That is the limit within which a test counts as passed, not a computed interval."
const CLICK := "Click a line for its figures."
const MEAN_DAY := "The traffic is that of a mean day, not of the rush hour. The capacity is an estimate from the kind of line."
const NO_RECORD := "There is no record for single lines. Each starts with the estimate for its kind and keeps it as long as its upkeep is paid in full, as this game assumes. New lines start at 100."

## Persons a day from which a line is drawn wider.
const PERSONS := [5000.0, 20000.0, 50000.0]
const WIDTHS := [2.0, 4.0, 6.5, 9.5]
const WIDTH_NAMES := ["Below 5,000 persons a day", "From 5,000", "From 20,000", "From 50,000"]
## Share of the capacity in use from which a line is dense, and full.
const SHARES := [0.6, 0.85]
const SHARE_NAMES := ["Free", "Dense, from 60 % of the capacity", "Full, from 85 %"]
const SHARE_COLORS := Style.RAMP_USE
## Condition below which a line is fair, and worn.
const GRADES := [0.65, 0.45]
const GRADE_NAMES := ["Good", "Fair, below 65 of 100", "Worn, below 45"]
const GRADE_WORDS := ["good", "fair", "worn"]
const GRADE_COLORS := [Style.RAMP_SOIL[2], Style.RAMP_SOIL[1], Style.RAMP_LOAD[1]]
const GRADE_WIDTH := 4.5
const DASH := [9.0, 5.0]


## The open lines of the season, in the form of the links of the layer; `border`: it ends where a line from abroad begins.
static func lines(economy) -> Array:
	var all: Array = economy._read("travel_lines").get("lines", []).filter(func(l): return l["open"])
	var ends := {}
	for l in all:
		if l["abroad"]:
			ends[l["from"]] = true
			ends[l["to"]] = true
	return all.map(func(l):
		return l.merged({"closures": [], "closed": false, "snow": false, "kt_year": -1.0, "border": not l["abroad"] and (ends.has(l["from"]) or ends.has(l["to"]))}))


static func width_step(persons: float) -> int:
	return PERSONS.filter(func(p): return persons >= p).size()


static func share_step(share: float) -> int:
	return SHARES.filter(func(s): return share >= s).size()


static func grade(condition: float) -> int:
	return GRADES.filter(func(g): return condition < g).size()


## "12,300", rounded as the figure deserves; a new line gets a range.
static func persons_text(l: Dictionary) -> String:
	if l["new"]:
		return "%s to %s" % [_rough(0.5 * l["persons"]), _rough(2.0 * l["persons"])]
	return "about %s" % _rough(l["persons"])


static func _rough(v: float) -> String:
	return Style.grouped(snappedf(v, 1000.0 if v >= 5000.0 else 100.0))


static func minutes(hours: float) -> String:
	return "%.0f min" % (60.0 * hours)


## What the map says about a line under the mouse, a line each.
static func describe(l: Dictionary, reading: String) -> PackedStringArray:
	var name := "Railway %s – %s" if l["mode"] == "rail" else "Road %s – %s"
	var out := PackedStringArray([Language.text(name % [l["from"], l["to"]])])
	if l["abroad"]:
		out.append(Language.text("Abroad: its traffic is not known"))
		return out
	if reading == "condition":
		out.append(Language.text("Condition: %.0f of 100 (%s)" % [100.0 * l["condition"], GRADE_WORDS[grade(l["condition"])]]))
	else:
		out.append(Language.text("Persons a day: %s" % persons_text(l)))
		out.append(Language.text("Capacity in use: %.0f %%" % (100.0 * l["share"])))
		if l["new"]:
			out.append(Language.text("A new line: only a range is known"))
		elif not l["counted"]:
			out.append(Language.text("Without a count: filled by a rule, probably too high"))
		if l["border"]:
			out.append(Language.text("Travellers from abroad are missing here"))
	out.append(Language.text("Click: all figures of the line"))
	return out


# ---------------------------------------------------------------------------------------------
# The panel
# ---------------------------------------------------------------------------------------------

## The choice of the reading, at the top of the panel of the layer.
static func choice(layer, body: Control) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_1)
	body.add_child(row)
	for id in READINGS:
		var b := Button.new()
		b.name = "Reading_" + id
		b.text = READINGS[id]
		b.tooltip_text = READING_TIPS[id]
		b.toggle_mode = true
		b.set_pressed_no_signal(id == layer.reading)
		b.focus_mode = Control.FOCUS_NONE
		b.add_theme_font_size_override("font_size", 13)
		b.pressed.connect(func(): layer.read.call_deferred(id))
		row.add_child(b)


## The panel of a reading, or that of the line `picked`. `all`: the lines on the map.
static func fill(layer, body: Control, all: Array) -> void:
	if not layer.economy.api.economy_travel_on():
		Style.text(body, OFF, "body", true)
		return
	for l in all:
		if l["id"] == layer.picked:
			_line(body, l)
			return
	var home := all.filter(func(l): return not l["abroad"])
	var key: Control
	if layer.reading == "load":
		Style.text(body, "Full roads and railways: %d of %d" % [home.filter(func(l): return share_step(l["share"]) == 2).size(), home.size()], "title", true)
		key = Parts.key(body)
		for i in WIDTHS.size():
			Parts.entry(key, Swatch.new(WIDTHS[i], Style.PAPER_DEEP), WIDTH_NAMES[i])
		key = Parts.key(body)
		for i in SHARE_COLORS.size():
			Parts.entry(key, Swatch.new(WIDTHS[2], SHARE_COLORS[i]), SHARE_NAMES[i])
		Parts.entry(key, Swatch.new(WIDTHS[1], SHARE_COLORS[0], true), "Without a count")
	else:
		var mean := func(mode: String) -> float:
			var of := home.filter(func(l): return l["mode"] == mode)
			var km: float = of.reduce(func(sum, l): return sum + l["km"], 0.0)
			return 100.0 * of.reduce(func(sum, l): return sum + l["km"] * l["condition"], 0.0) / maxf(km, 1.0)
		Style.text(body, "Condition on average: railways %.0f of 100, roads %.0f" % [mean.call("rail"), mean.call("road")], "title", true)
		key = Parts.key(body)
		for i in GRADE_COLORS.size():
			Parts.entry(key, Swatch.new(GRADE_WIDTH, GRADE_COLORS[i]), GRADE_NAMES[i])
	Parts.entry(key, Swatch.new(0.0, Style.INK_3), "Abroad, not known")
	if layer.reading == "load":
		Style.text(body, " ".join([RULE, ABROAD, CLICK]), "small", true)
	else:
		Style.text(body, " ".join([NO_RECORD, CLICK]), "small", true)


## Rows of the panel of one line: name, value, basis.
static func rows(l: Dictionary) -> Array:
	var rail: bool = l["mode"] == "rail"
	var traffic := "estimate" if l["new"] else "timetable" if rail else "count" if l["counted"] else "rule"
	var out := [
		["Travel time", "%s, usually %s" % [minutes(l["hours"]), minutes(l["usual_hours"])], "estimate"],
		["Persons a day", persons_text(l), "estimate"],
		["Passenger trains a day, each way" if rail else "Cars a day", Style.grouped(l["light"]), traffic],
	]
	if not l["new"]:
		out.append(["Goods trains a day, each way" if rail else "Lorries a day", Style.grouped(l["heavy"]), "count" if l["counted"] else "rule"])
	out.append(["Capacity in use", "%.0f %%" % (100.0 * l["share"]), "estimate"])
	out.append(["Condition", "%.0f of 100" % (100.0 * l["condition"]), "estimate"])
	if l["days_closed"] > 0.0:
		out.append(["Days closed this season", _days(l["days_closed"]), "simulated"])
	if l["days_slow"] > 0.0:
		out.append(["Days slower this season", _days(l["days_slow"]), "simulated"])
	if l["lost_kh"] >= 0.05:
		out.append(["Hours that travellers lost", "%s thousand" % (Style.grouped(l["lost_kh"]) if l["lost_kh"] >= 10.0 else "%.1f" % l["lost_kh"]), "simulated"])
	return out


static func _days(days: float) -> String:
	return "%.0f" % ceilf(days) if days >= 1.0 else "below 1"


static func _line(body: Control, l: Dictionary) -> void:
	Style.text(body, ("Railway %s – %s, %.0f km" if l["mode"] == "rail" else "Road %s – %s, %.0f km") % [l["from"], l["to"], l["km"]], "title", true)
	var grid := GridContainer.new()
	grid.name = "LineFigures"
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	grid.add_theme_constant_override("v_separation", 1)
	body.add_child(grid)
	for r in rows(l):
		Style.text(grid, r[0], "small").size_flags_horizontal = Control.SIZE_EXPAND_FILL
		Style.text(grid, r[1], "data").horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		Style.text(grid, r[2], "caption")
	var notes := [NEW_LINE] if l["new"] else [BASE] if l["counted"] else [BASE, RULE_LINE]
	if l["border"]:
		notes.append(ABROAD)
	Style.text(body, " ".join(notes + [MEAN_DAY]), "small", true)


# ---------------------------------------------------------------------------------------------
# On the map
# ---------------------------------------------------------------------------------------------

## A line in the hand of the reading.
static func draw(on: CanvasItem, line: PackedVector2Array, l: Dictionary, reading: String) -> void:
	if l["abroad"]:
		on.draw_polyline(line, Color(Style.INK_3, 0.6), 1.2, true)
	elif reading == "condition":
		stroke(on, line, GRADE_WIDTH, GRADE_COLORS[grade(l["condition"])], false)
	else:
		stroke(on, line, WIDTHS[width_step(l["persons"])], SHARE_COLORS[share_step(l["share"])], not l["counted"])
	if l["mode"] == "rail" and not l["abroad"]:
		sleepers(on, line, 3.2 + 0.5 * (GRADE_WIDTH if reading == "condition" else WIDTHS[width_step(l["persons"])]))


## A coloured stroke in a pen outline, broken for a figure without a count.
static func stroke(on: CanvasItem, line: PackedVector2Array, width: float, color: Color, broken: bool) -> void:
	var parts: Array = dashes(line) if broken else [line]
	for p in parts:
		on.draw_polyline(p, Color(Style.INK, 0.85), width + 2.0, true)
	for p in parts:
		on.draw_polyline(p, color, width, true)


## The strokes of a broken line along its course.
static func dashes(line: PackedVector2Array) -> Array:
	var out := []
	var now := PackedVector2Array([line[0]])
	var inked := true
	var left: float = DASH[0]
	for i in line.size() - 1:
		var a := line[i]
		var length := a.distance_to(line[i + 1])
		var at := 0.0
		while length - at > left:
			at += left
			var p := a.lerp(line[i + 1], at / length)
			if inked:
				now.append(p)
				out.append(now)
			now = PackedVector2Array([p])
			inked = not inked
			left = DASH[0] if inked else DASH[1]
		left -= length - at
		if inked:
			now.append(line[i + 1])
	if inked and now.size() > 1:
		out.append(now)
	return out


## Sleepers across a railway, so that it is not taken for a road.
static func sleepers(on: CanvasItem, line: PackedVector2Array, half: float) -> void:
	var rest := 6.0
	for i in line.size() - 1:
		var d := line[i + 1] - line[i]
		var length := d.length()
		var across := d.normalized().orthogonal() * half
		while rest < length:
			var p := line[i] + d * rest / length
			on.draw_line(p - across, p + across, Color(Style.INK, 0.85), 1.1, true)
			rest += 12.0
		rest -= length


## Swatch of the key; width 0 is the thin line of what is not known.
class Swatch:
	extends Control

	const Map := preload("res://scripts/travel_map.gd")

	var width := 0.0
	var color: Color
	var broken := false

	func _init(p_width: float, p_color: Color, p_broken := false) -> void:
		width = p_width
		color = p_color
		broken = p_broken
		custom_minimum_size = Vector2(28, 16)

	func _draw() -> void:
		var line := PackedVector2Array([Vector2(1, size.y / 2.0), Vector2(size.x - 1.0, size.y / 2.0)])
		if width == 0.0:
			draw_polyline(line, Color(color, 0.8), 1.2, true)
		else:
			Map.stroke(self, line, width, color, broken)
