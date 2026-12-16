extends Control
## A flow diagram of water (Sankey) drawn with pen and wash: boxes in columns, streams between them
## as wide as their water. Fed with a picture of `UpstreamActions.explain_balance` (explain/balance.rs):
## `nodes` {id, label, column} and `streams` {from, to, m3, usual_m3, source, known}. A stream nobody
## measured is hatched. The tooltip of a stream gives its numbers.

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")

const TEXTS := {
	"usual": "usual %s",
	"share": "%.0f %% of all water that came in",
	"none": "Nothing flowed.",
}
## Order of the boxes in their column, from the top.
const ORDER := ["rain", "snowfall", "from_snow", "from_soil", "unmeasured_in", "ground_in", "from_ground", "upstream", "abroad",
	"tunnels_in", "from_lakes", "added", "returned", "land", "ground",
	"evaporation", "unmeasured", "to_snow", "to_soil", "to_ground", "ground_out", "use", "to_lakes", "tunnels_out", "taken_out", "outflow",
	"rivers", "springs", "wells", "brought",
	"sector0", "sector1", "sector2", "sector3", "sector4", "from_elsewhere", "after_use", "back_rivers", "back_ground", "used_up", "lost", "sent", "elsewhere"]
## Colour of a stream by the box that names its water.
const COLORS := {
	"evaporation": "warm", "used_up": "warm", "lost": "warm",
	"rain": "low", "snowfall": "cold", "from_snow": "cold", "to_snow": "cold",
	"from_soil": "soil", "to_soil": "soil", "from_ground": "soil", "to_ground": "soil", "ground_in": "soil", "ground_out": "soil",
	"ground": "soil", "wells": "soil", "springs": "soil", "back_ground": "soil",
	"use": "use", "returned": "use", "after_use": "use",
	"unmeasured": "unknown", "unmeasured_in": "unknown",
}
const BOX_WIDTH := 12.0
const SLOT := 30.0  # least height of a box with its label, px
const GAP := 7.0
const LABEL_WIDTH := 178.0
const STEPS := 26

var picture := {}
var area_km2 := 0.0
var days := 90
var as_depth := true  # mm over the area, else m3

var _boxes := {}  # id -> {rect, into, out, label, column}
var _shapes := []  # [polygon, stream]


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS
	resized.connect(_layout)


func show_picture(p: Dictionary, p_area_km2: float, p_days: int) -> void:
	picture = p
	area_km2 = p_area_km2
	days = p_days
	_layout()


## An amount of water as the diagram writes it.
func amount(m3: float) -> String:
	if as_depth and area_km2 > 0.0:
		var mm := m3 / (area_km2 * 1000.0)
		return "%.0f mm" % mm if mm >= 9.95 else ("%.1f mm" % mm if mm >= 0.095 else "%.2f mm" % mm)
	if m3 >= 1e9:
		return "%.1f billion m³" % (m3 / 1e9)
	if m3 >= 1e7:
		return "%.0f million m³" % (m3 / 1e6)
	if m3 >= 1e5:
		return "%.1f million m³" % (m3 / 1e6)
	# Three digits are enough for a diagram.
	var step := pow(10.0, maxf(floorf(log(maxf(m3, 1.0)) / log(10.0)) - 2.0, 0.0))
	return Style.units("%.0f m3" % (roundf(m3 / step) * step))


func _tone(stream: Dictionary) -> Color:
	var key: String = COLORS.get(stream["to"], COLORS.get(stream["from"], "water"))
	if stream["to"] == "rivers" and stream["from"] == "land":
		key = "water"
	match key:
		"warm":
			return Style.SERIES_WARM
		"cold":
			return Style.INK_3
		"soil":
			return Style.SERIES_EXTRA
		"use":
			return Style.CAUTION
		"low":
			return Style.RIVER_LOW
		"unknown":
			return Style.UNKNOWN
	return Style.SERIES_MODEL


func _layout() -> void:
	_boxes.clear()
	_shapes.clear()
	queue_redraw()
	if picture.is_empty() or size.x < 400.0 or size.y < 60.0:
		return
	var columns := {}
	var last := 0
	for n in picture["nodes"]:
		var into := 0.0
		var out := 0.0
		for s in picture["streams"]:
			if s["to"] == n["id"]:
				into += s["m3"]
			if s["from"] == n["id"]:
				out += s["m3"]
		var c: int = n["column"]
		last = maxi(last, c)
		_boxes[n["id"]] = {"into": into, "out": out, "water": maxf(into, out), "label": n["label"], "column": c}
		if not columns.has(c):
			columns[c] = []
		columns[c].append(n["id"])
	for c in columns:
		columns[c].sort_custom(func(a, b): return ORDER.find(a) < ORDER.find(b))
	var scale := _scale(columns)
	# Columns: the outer ones keep room for their labels.
	var left := LABEL_WIDTH
	var right := size.x - LABEL_WIDTH - BOX_WIDTH
	var used: Array = columns.keys()
	used.sort()
	for c in used:
		var x := left + (right - left) * (float(used.find(c)) / maxf(used.size() - 1, 1))
		var total := 0.0
		for id in columns[c]:
			total += maxf(_boxes[id]["water"] * scale, _least(c, last)) + GAP
		# The inner boxes lie on a slope from the land (top) to the rivers (bottom).
		var y := 0.0
		if c > 0 and c < last:
			y = (size.y - total) * sqrt(float(used.find(c) - 1) / maxf(used.size() - 3, 1)) if used.size() > 3 else (size.y - total) * 0.5
			y = maxf(y, 18.0)
		for id in columns[c]:
			var h := maxf(_boxes[id]["water"] * scale, 1.5)
			_boxes[id]["rect"] = Rect2(x, y, BOX_WIDTH, h)
			y += maxf(h, _least(c, last)) + GAP
	# The streams leave and enter in the order of the boxes they join.
	var list: Array = picture["streams"].duplicate()
	var leave := {}
	var enter := {}
	list.sort_custom(func(a, b): return _boxes[a["to"]]["rect"].position.y < _boxes[b["to"]]["rect"].position.y)
	for s in list:
		leave[s] = _boxes[s["from"]]["rect"].position.y + float(_boxes[s["from"]].get("left_at", 0.0))
		_boxes[s["from"]]["left_at"] = float(_boxes[s["from"]].get("left_at", 0.0)) + s["m3"] * scale
	list.sort_custom(func(a, b): return leave[a] < leave[b])
	for s in list:
		enter[s] = _boxes[s["to"]]["rect"].position.y + float(_boxes[s["to"]].get("came_at", 0.0))
		_boxes[s["to"]]["came_at"] = float(_boxes[s["to"]].get("came_at", 0.0)) + s["m3"] * scale
	for s in list:
		var a := Vector2(_boxes[s["from"]]["rect"].end.x, leave[s])
		var b := Vector2(_boxes[s["to"]]["rect"].position.x, enter[s])
		_shapes.append([_ribbon(a, b, maxf(s["m3"] * scale, 1.0)), s])


## Least height a box takes in its column: the outer boxes carry a label of two lines beside them.
func _least(column: int, last: int) -> float:
	return SLOT if column == 0 or column == last else 22.0


## Pixels per m3 so that the fullest column fits.
func _scale(columns: Dictionary) -> float:
	var last: int = columns.keys().max()
	var lo := 0.0
	var hi := 1.0
	var largest := 1e-9
	for id in _boxes:
		largest = maxf(largest, _boxes[id]["water"])
	hi = size.y / largest
	for i in 40:
		var mid := 0.5 * (lo + hi)
		var fits := true
		for c in columns:
			var h := 0.0
			for id in columns[c]:
				h += maxf(_boxes[id]["water"] * mid, _least(c, last)) + GAP
			var room := size.y - (20.0 if c > 0 and c < last else 0.0)
			fits = fits and h <= room + GAP
		if fits:
			lo = mid
		else:
			hi = mid
	return lo


## A stream from `a` to `b` (its upper edge), `width` px wide.
func _ribbon(a: Vector2, b: Vector2, width: float) -> PackedVector2Array:
	var top := PackedVector2Array()
	var bottom := PackedVector2Array()
	for i in STEPS + 1:
		var t := float(i) / STEPS
		var y := lerpf(a.y, b.y, t * t * (3.0 - 2.0 * t))
		var x := lerpf(a.x, b.x, t)
		top.append(Vector2(x, y))
		bottom.append(Vector2(x, y + width))
	bottom.reverse()
	top.append_array(bottom)
	return top


func _draw() -> void:
	if _shapes.is_empty():
		if not picture.is_empty() and picture["streams"].is_empty():
			draw_string(Style.font("sans"), Vector2(0, 20), Language.text(TEXTS["none"]), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Style.INK_2)
		return
	for shape in _shapes:
		var tone := _tone(shape[1])
		var polygon: PackedVector2Array = shape[0]
		var n := polygon.size() / 2
		# Strips: a thin curved stream is no simple polygon for the triangulation.
		for i in n - 1:
			var quad := PackedVector2Array([polygon[i], polygon[i + 1], polygon[polygon.size() - 2 - i], polygon[polygon.size() - 1 - i]])
			draw_primitive(quad, PackedColorArray([Color(tone, 0.55), Color(tone, 0.55), Color(tone, 0.55), Color(tone, 0.55)]), PackedVector2Array())
		if not shape[1]["known"]:
			for i in range(0, n - 2, 2):
				draw_line(polygon[i + 1], polygon[polygon.size() - 1 - i], Style.INK_3, 1.0, true)
		# Pen lines along both edges.
		draw_polyline(polygon.slice(0, n), Color(Style.INK_2, 0.75), 1.0, true)
		draw_polyline(polygon.slice(n), Color(Style.INK_2, 0.75), 1.0, true)
	var last := 0
	for id in _boxes:
		last = maxi(last, _boxes[id]["column"])
	for id in _boxes:
		_draw_box(_boxes[id], id, last)


func _draw_box(box: Dictionary, id: String, last: int) -> void:
	var r: Rect2 = box["rect"]
	draw_rect(r, Style.INK)
	var bold := Style.font("sans_semibold")
	var plain := Style.font("sans")
	var name := Language.text(box["label"])
	var value := amount(box["water"])
	var usual := _usual(id)
	if _worth_naming(usual, box["water"]):
		value += " · " + TEXTS["usual"] % amount(usual)
	value = Language.text(value)
	# In the middle of the slot: the label of a small box never reaches the next one.
	var middle := clampf(r.position.y + 0.5 * maxf(r.size.y, SLOT), 14.0, size.y - 14.0)
	if box["column"] == 0:
		# A large box has its label at its middle, a small one beside it.
		draw_string(bold, Vector2(0, middle - 2), name, HORIZONTAL_ALIGNMENT_RIGHT, r.position.x - 8, 13, Style.INK)
		draw_string(plain, Vector2(0, middle + 12), value, HORIZONTAL_ALIGNMENT_RIGHT, r.position.x - 8, 12, Style.INK_2)
	elif box["column"] == last:
		draw_string(bold, Vector2(r.end.x + 8, middle - 2), name, HORIZONTAL_ALIGNMENT_LEFT, size.x - r.end.x - 8, 13, Style.INK)
		draw_string(plain, Vector2(r.end.x + 8, middle + 12), value, HORIZONTAL_ALIGNMENT_LEFT, size.x - r.end.x - 8, 12, Style.INK_2)
	else:
		var at := Vector2(r.position.x - 90, r.position.y - 5)
		var line := "%s, %s" % [name, Language.text(amount(box["water"]))]
		# A paper halo, as on the map: streams pass behind the label.
		draw_string_outline(bold, at, line, HORIZONTAL_ALIGNMENT_CENTER, 192, 12, 5, Style.PAPER)
		draw_string(bold, at, line, HORIZONTAL_ALIGNMENT_CENTER, 192, 12, Style.INK)


## The usual water through a box, NaN when a stream of it has no mean.
func _usual(id: String) -> float:
	var sum := 0.0
	for s in picture["streams"]:
		if s["from"] == id or s["to"] == id:
			sum += s["usual_m3"]
	return sum


## Whether a usual amount says anything: over a year the stores usually give back what they took, and the
## usual seasons are simulated without water use (explain/normals.rs), so both would read "usual 0".
func _worth_naming(usual: float, now: float) -> bool:
	return not is_nan(usual) and usual > 0.02 * now


func _get_tooltip(at: Vector2) -> String:
	var inputs := 0.0
	for id in _boxes:
		if _boxes[id]["column"] == 0:
			inputs += _boxes[id]["water"]
	for k in range(_shapes.size() - 1, -1, -1):
		if Geometry2D.is_point_in_polygon(at, _shapes[k][0]):
			var s: Dictionary = _shapes[k][1]
			var lines := PackedStringArray(["%s › %s" % [_boxes[s["from"]]["label"], _boxes[s["to"]]["label"]]])
			lines.append("%s (%s)" % [amount(s["m3"]), s["source"]])
			lines.append(Style.units("%.0f m3, %.2f m3/s" % [s["m3"], s["m3"] / (days * 86400.0)]))
			if _worth_naming(s["usual_m3"], s["m3"]):
				lines.append(TEXTS["usual"] % amount(s["usual_m3"]))
			if inputs > 0.0:
				lines.append(TEXTS["share"] % (100.0 * s["m3"] / inputs))
			return "\n".join(lines)
	return ""
