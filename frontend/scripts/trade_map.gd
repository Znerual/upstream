extends Control
## Map of the deliveries between the states and with the groups of partners abroad, drawn with pen and wash (docs/modules/economy.md,
## "Window"): every flow is a band as wide as its value with its head at the buyer. trade.gd fills it from
## `UpstreamActions.economy_trade`. States stand where they lie on the map when the package has all of them, otherwise on a circle;
## the groups of partners stand at the edge. A click on a state shows its flows alone.

signal picked(state: int)  # -1: all states

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")

## Kinds of a flow with their names and colours.
const HOME := 0
const INTO := 1
const OUT := 2
const KINDS := ["Between the states", "From abroad", "To other countries"]
## Flows drawn for all states together, by kind; the flows of one state are drawn down to `LEAST` of its largest.
const MOST := [14, 7, 7]
const LEAST := 0.02
const WIDEST := 20.0  # width of the largest flow, px
const RADIUS := 10.0
const APART := 62.0  # least distance of two states, px
const MARGIN := Vector2(150, 34)  # room for the partners beside the country, px
const STEPS := 22
## Places of the groups of partners in the frame, shares of its size; a group without a place joins the right edge.
const PLACES := {
	"euro_area": Vector2(0.0, 0.16),
	"north_america": Vector2(0.0, 0.84),
	"europe": Vector2(1.0, 0.12),
	"east_asia": Vector2(1.0, 0.50),
	"others": Vector2(1.0, 0.88),
}

var states := []  # names
var groups := []  # [key, name]
var flows := {}  # one entry of `flows` of economy_trade
var losses := PackedFloat64Array()  # of the season by state, million EUR
var selected := -1
var centres := PackedVector2Array()  # km
var borders := []  # lines of the country, km

var _state_at := PackedVector2Array()
var _group_at := PackedVector2Array()
var _outline := []
var _bands := []  # {kind, from, to, meur, share, line, width}
var _scale := 1.0  # px per million EUR


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP
	resized.connect(_layout)


## Flows that are drawn, `{kind, from, to, meur, share}`, the largest first; `share` of what the buyer buys at home (kind HOME) or of all
## imports and exports of the state.
static func chosen(p_flows: Dictionary, count: int, partners: int, state: int) -> Array:
	var lists := [[], [], []]
	var bought := PackedFloat64Array()
	for s in count:
		var sum := 0.0
		for r in count:
			sum += p_flows["states"][r * count + s]
		bought.append(sum)
	for r in count:
		for s in count:
			if r != s and (state < 0 or state == r or state == s):
				var x: float = p_flows["states"][r * count + s]
				lists[HOME].append({"kind": HOME, "from": r, "to": s, "meur": x, "share": x / maxf(bought[s], 1e-9)})
	for s in count:
		var into := 0.0
		var out := 0.0
		for g in partners:
			into += p_flows["imports"][g * count + s]
			out += p_flows["exports"][s * partners + g]
		if state >= 0 and state != s:
			continue
		for g in partners:
			var a: float = p_flows["imports"][g * count + s]
			var b: float = p_flows["exports"][s * partners + g]
			lists[INTO].append({"kind": INTO, "from": g, "to": s, "meur": a, "share": a / maxf(into, 1e-9)})
			lists[OUT].append({"kind": OUT, "from": s, "to": g, "meur": b, "share": b / maxf(out, 1e-9)})
	var out_list := []
	for kind in 3:
		lists[kind].sort_custom(func(a, b): return a["meur"] > b["meur"])
		out_list.append_array(lists[kind].slice(0, MOST[kind]) if state < 0 else lists[kind])
	out_list.sort_custom(func(a, b): return a["meur"] > b["meur"])
	if out_list.is_empty() or out_list[0]["meur"] <= 0.0:
		return []
	return out_list.filter(func(f): return f["meur"] >= LEAST * out_list[0]["meur"])


static func tone(kind: int) -> Color:
	return [Style.SERIES_MODEL, Style.SERIES_EXTRA, Style.CAUTION][kind]


func _layout() -> void:
	_bands.clear()
	_outline.clear()
	_state_at.clear()
	_group_at.clear()
	queue_redraw()
	if states.is_empty() or flows.is_empty() or size.x < 300.0 or size.y < 120.0:
		return
	_place_states()
	var beside := 0
	for g in groups:
		var at: Vector2 = PLACES.get(g[0], Vector2(1.0, 0.31 + 0.38 * (beside % 2)))
		beside += int(not PLACES.has(g[0]))
		_group_at.append(Vector2(lerpf(14.0, size.x - 14.0, at.x), lerpf(16.0, size.y - 16.0, at.y)))
	var list := chosen(flows, states.size(), groups.size(), selected)
	if list.is_empty():
		return
	_scale = WIDEST / list[0]["meur"]
	for f in list:
		var a: Vector2 = _group_at[f["from"]] if f["kind"] == INTO else _state_at[f["from"]]
		var b: Vector2 = _group_at[f["to"]] if f["kind"] == OUT else _state_at[f["to"]]
		f["width"] = maxf(f["meur"] * _scale, 1.0)
		f["line"] = _curve(a, b, f["width"])
		_bands.append(f)


func _place_states() -> void:
	var frame := Rect2(MARGIN, size - 2.0 * MARGIN)
	if centres.size() != states.size():
		for i in states.size():
			var angle := TAU * i / states.size() - PI / 2.0
			_state_at.append(frame.get_center() + Vector2(cos(angle), sin(angle)) * frame.size * Vector2(0.44, 0.46))
		return
	var bounds := Rect2(centres[0], Vector2.ZERO)
	for p in centres:
		bounds = bounds.expand(p)
	for line in borders:
		for p in line:
			bounds = bounds.expand(p)
	var scale_px := minf(frame.size.x / maxf(bounds.size.x, 1.0), frame.size.y / maxf(bounds.size.y, 1.0))
	var place := func(p: Vector2) -> Vector2: return frame.get_center() + (p - bounds.get_center()) * scale_px
	for line in borders:
		var out := PackedVector2Array()
		for p in line:
			out.append(place.call(p))
		_outline.append(out)
	for p in centres:
		_state_at.append(place.call(p))
	# A state inside another one or beside it keeps clear of it.
	for k in 30:
		for i in states.size():
			for j in i:
				var d := _state_at[i] - _state_at[j]
				var short := APART - d.length()
				if short > 0.0:
					var push := (d.normalized() if d.length() > 0.1 else Vector2.RIGHT) * short * 0.5
					_state_at[i] += push
					_state_at[j] -= push


## The middle line of a flow: an arc that leaves to the left of its direction, so that the way there and the way back lie apart.
func _curve(a: Vector2, b: Vector2, width: float) -> PackedVector2Array:
	var along := (b - a).normalized()
	var bend := (a + b) * 0.5 + Vector2(along.y, -along.x) * (a.distance_to(b) * 0.16 + width * 0.5)
	var out := PackedVector2Array()
	var start := a + (bend - a).normalized() * (RADIUS + 2.0)
	var end := b + (bend - b).normalized() * (RADIUS + 3.0)
	for i in STEPS + 1:
		var t := float(i) / STEPS
		out.append(start.lerp(bend, t).lerp(bend.lerp(end, t), t))
	return out


func _draw() -> void:
	for line in _outline:
		draw_polyline(line, Color(Style.INK_3, 0.8), 1.2, true)
	for k in range(_bands.size() - 1, -1, -1):
		_draw_band(_bands[k])
	var bold := Style.font("sans_semibold")
	for i in _state_at.size():
		var lost := losses[i] if i < losses.size() else 0.0
		var hit := lost >= 0.05
		draw_circle(_state_at[i], RADIUS, Style.PAPER)
		draw_circle(_state_at[i], RADIUS, Style.ALERT if hit else (Style.FOCUS if i == selected else Style.PAPER_DEEP))
		draw_arc(_state_at[i], RADIUS, 0.0, TAU, 32, Style.INK, 2.4 if i == selected else 1.2, true)
		_label(_state_at[i] + Vector2(0, -RADIUS - 5), Language.text(states[i]), bold, 13, Style.INK, 0)
		if hit:
			_label(_state_at[i] + Vector2(0, RADIUS + 13), "−" + Language.text("%.1f" % lost if lost < 10.0 else Style.grouped(lost)), bold, 13, Style.ALERT, 0)
	for g in _group_at.size():
		var left := _group_at[g].x < size.x * 0.5
		var box := Rect2(_group_at[g] - Vector2(5, 13), Vector2(10, 26))
		draw_rect(box, Style.INK)
		_label(_group_at[g] + Vector2(11 if left else -11, -18), Language.text(groups[g][1]), bold, 13, Style.INK, 1 if left else -1)
	_draw_scale()


## Text with a halo of paper; `side` 0: centred, 1: to the right of `at`, -1: to the left. It stays inside the drawing.
func _label(at: Vector2, content: String, f: Font, px: int, color: Color, side: int) -> void:
	var width := f.get_string_size(content, HORIZONTAL_ALIGNMENT_LEFT, -1, px).x
	var x := at.x - (width / 2.0 if side == 0 else (width if side < 0 else 0.0))
	var p := Vector2(clampf(x, 0.0, maxf(size.x - width, 0.0)), clampf(at.y, px, size.y - 3.0))
	draw_string_outline(f, p, content, HORIZONTAL_ALIGNMENT_LEFT, -1, px, 7, Style.PAPER)
	draw_string(f, p, content, HORIZONTAL_ALIGNMENT_LEFT, -1, px, color)


func _draw_band(f: Dictionary) -> void:
	var line: PackedVector2Array = f["line"]
	var color := tone(f["kind"])
	var half: float = f["width"] * 0.5
	var head := maxf(half * 1.9, 4.5)
	# The band ends where its head begins.
	var last := line.size() - 1
	while last > 2 and line[last].distance_to(line[-1]) < head * 1.3:
		last -= 1
	var left := PackedVector2Array()
	var right := PackedVector2Array()
	for i in last + 1:
		var along := (line[mini(i + 1, line.size() - 1)] - line[maxi(i - 1, 0)]).normalized()
		var side := Vector2(along.y, -along.x) * half
		left.append(line[i] + side)
		right.append(line[i] - side)
	var wash := Color(color, 0.5)
	for i in last:
		draw_primitive(PackedVector2Array([left[i], left[i + 1], right[i + 1], right[i]]), PackedColorArray([wash, wash, wash, wash]), PackedVector2Array())
	if half > 1.5:
		draw_polyline(left, Color(Style.INK_2, 0.6), 1.0, true)
		draw_polyline(right, Color(Style.INK_2, 0.6), 1.0, true)
	var tip := (line[-1] - line[last]).normalized()
	var across := Vector2(tip.y, -tip.x) * head
	var solid := Color(color, 0.95)
	draw_primitive(PackedVector2Array([line[last] + across, line[-1], line[last] - across]), PackedColorArray([solid, solid, solid]), PackedVector2Array())


## A band of a round value, so that the widths can be read.
func _draw_scale() -> void:
	if _bands.is_empty():
		return
	var top: float = _bands[0]["meur"]
	var step := pow(10.0, floorf(log(top) / log(10.0)))
	var value := step * (5.0 if top >= 5.0 * step else (2.0 if top >= 2.0 * step else 1.0))
	var h := value * _scale
	var at := Vector2(size.x * 0.5 - 90.0, size.y - 6.0 - h * 0.5)
	draw_rect(Rect2(at - Vector2(0, h * 0.5), Vector2(44, h)), Color(Style.INK_3, 0.5))
	draw_rect(Rect2(at - Vector2(0, h * 0.5), Vector2(44, h)), Color(Style.INK_2, 0.6), false, 1.0)
	var words := Language.text("= %s million EUR in 2022" % (Style.grouped(value) if value >= 10.0 else "%.1f" % value))
	draw_string(Style.font("sans"), at + Vector2(50, 4), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Style.INK_2)


func _state_near(at: Vector2) -> int:
	for i in _state_at.size():
		if _state_at[i].distance_to(at) <= RADIUS + 8.0:
			return i
	return -1


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if _state_near(event.position) >= 0 else Control.CURSOR_ARROW
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		var state := _state_near(event.position)
		if state >= 0 or selected >= 0:
			picked.emit(-1 if state == selected else state)
			accept_event()


func _get_tooltip(at: Vector2) -> String:
	var state := _state_near(at)
	if state >= 0:
		return "Click: all states" if state == selected else "Click: only the deliveries of this state"
	for f in _bands:
		var line: PackedVector2Array = f["line"]
		for i in line.size() - 1:
			if Geometry2D.get_closest_point_to_segment(at, line[i], line[i + 1]).distance_to(at) <= maxf(f["width"] * 0.5, 3.0):
				return "\n".join(describe(f))
	return ""


func describe(f: Dictionary) -> PackedStringArray:
	var from: String = groups[f["from"]][1] if f["kind"] == INTO else states[f["from"]]
	var to: String = groups[f["to"]][1] if f["kind"] == OUT else states[f["to"]]
	var share: String = ["%.0f %% of what the buyer buys in Austria", "%.0f %% of the imports of its industries", "%.0f %% of its exports"][f["kind"]] % (100.0 * f["share"])
	return PackedStringArray(["%s › %s" % [Language.text(from), Language.text(to)], "%s million EUR in 2022" % (Style.grouped(f["meur"]) if f["meur"] >= 10.0 else "%.1f" % f["meur"]), share])
