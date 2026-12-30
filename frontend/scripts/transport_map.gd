extends Node
## Map layer "Transport" (docs/modules/views.md, "Transport links"): the corridors of road, railway and Danube on which the economic
## model moves its freight, the links that the simulated weather closed this season with cause and days, and where the freight went
## instead. Listed under "Over the map" in Map views, only in a game whose package has the links. It reads
## `UpstreamActions.economy_transport` and `economy_transport_detours` (sim/upstream-godot/src/transport_api.rs) through the cache of
## economy.gd, once a season and only while it is shown, and changes nothing.
##
## The lines are drawn from place to place: they are a graph of corridors, not the course of a road. Which line closes is drawn by
## chance, and tonnes of small passes are not known well enough to be shown (docs/research/transport.md); the panel says both.
##
## The layer has three readings: this one is "Closures"; "Load" and "Condition" show the travel of persons (travel_map.gd).

signal fly_requested(point: Vector3)
## The layer was switched, or has new figures.
signal shown_changed

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Parts := preload("res://scripts/panel_parts.gd")
const TravelMap := preload("res://scripts/travel_map.gd")
const ClassMark := preload("res://scripts/class_mark.gd")

const TITLE := "Transport"
const TOOLTIP := "Roads, railways and the Danube as lines between places, the lines closed or slowed this season with cause and days, and the detours of the freight. Other readings show the load and the condition of the lines."
const NOTE := "A graph of corridors, not the real network. Which line closes is drawn by chance from weather and exposure: no claim that a given storm closes a given line."
const RECORD := "This is a year of the record: its output already holds what really happened, and these closures change nothing."
## The cause whose days closed are drawn from an untested range (docs/design/avalanche-closures.md).
const DANGER := "avalanche danger"
const MODE_NAMES := {"road": "Road", "rail": "Railway", "water": "Danube"}
## Sentences by mode, with the names of the two places.
const LINK_NAMES := {"road": "Road %s – %s", "rail": "Railway %s – %s", "water": "Danube %s – %s"}
const CAUSES := ["flood", "debris flow", "heavy snowfall", "avalanche", "extreme heat", "severe cold", "worn line", "avalanche danger"]
const CAUSE_NAMES := {"flood": "Flood", "debris flow": "Debris flow", "heavy snowfall": "Heavy snowfall", "avalanche": "Avalanche", "extreme heat": "Extreme heat", "severe cold": "Severe cold", "worn line": "Worn line", "avalanche danger": "Avalanche danger"}
## A line that is open but slower: a calm wash, wider with its days.
const SLOW := Style.RAMP_USE[1]
const SLOW_PX := [4.0, 6.5, 9.0]
const SLOW_DAYS := [4.0, 10.0]
## Slow lines named on the map.
const SLOW_LABELS := 3
## Closures named on the map and in the panel; the others keep their sign.
const ROWS := 5
const LABELS := 8
## Drawing, px.
const STEPS := 10
const BESIDE := {"road": 2.6, "rail": -2.6, "water": 0.0}  # railway and road between the same places lie side by side
const WIDE := 2.3  # the strokes of the other readings are wider and need more room beside each other
const DETOUR_PX := [5.0, 9.0, 14.0]
## Thousand t of a season from which a detour is drawn wider.
const DETOUR_KT := [50.0, 200.0]
const SIGN := 9.0
const REACH := 8.0  # distance of the mouse from a line that it names

var enabled := false
var economy  # economy.gd: its cache holds the data of the season
var explain  # explain.gd, for the page of the closed lines
var reading := "closures"  # key of TravelMap.READINGS
var picked := ""  # id of the line whose figures the panel shows, in the other two readings
var highlighted := ""  # id of the link that a page or a table pointed to

var _terrain
var _camera: Camera3D
var _layout
var _views
var _continent  # continent.gd or null: height of the sheet around the map
var _drawing: Drawing
var _panel: PanelContainer
var _body: VBoxContainer
var _quiet := false  # a build tool is open: the panel makes room
var _below := {}  # id of a link -> true: it lies below avalanche paths; read once a game
var _listed := false  # the closures are listed in the panel
var _mouse := Vector2(-1, -1)


func setup(p_economy, p_terrain, p_camera: Camera3D, p_layout, p_views, p_continent) -> void:
	economy = p_economy
	_terrain = p_terrain
	_camera = p_camera
	_layout = p_layout
	_views = p_views
	_continent = p_continent
	name = "Transport"
	if not available():
		return
	var marks := CanvasLayer.new()
	marks.layer = Style.LAYER_MAP_MARKS
	add_child(marks)
	_drawing = Drawing.new()
	_drawing.name = "Links"
	_drawing.visible = false
	marks.add_child(_drawing)
	var made: Array = _layout.add_region_panel(true, 480, 0.5)
	_panel = made[0]
	_panel.name = "TransportPanel"
	_panel.visible = false
	_body = made[1]
	_views.ground_clicked.connect(func(_at: Vector2): _click())
	_views.add_overlay(TITLE, TOOLTIP, func() -> bool: return enabled, set_enabled)


## The game moves freight over links, and the map has the reference system of their places.
func available() -> bool:
	return economy != null and economy.on() and economy.api.economy_transport_on() and _terrain.georeference().get("crs", "") == "EPSG:3035"


func set_enabled(on: bool) -> void:
	if not available() or on == enabled:
		return
	enabled = on
	highlighted = ""
	picked = ""
	refresh()
	_views._refresh_selector()


## Shows the layer with one link in the middle (links of the page Why and of the tab Trade).
func show_link(id := "") -> void:
	if not available():
		return
	reading = "closures"
	_show(id)


## Shows the reading "Load" with the figures of one line (links of the tab "Travel this season" and of the newspaper).
func show_travel(id := "") -> void:
	if not available():
		return
	reading = "load"
	picked = id
	_show(id)


func _show(id: String) -> void:
	enabled = true
	highlighted = id
	_listed = false  # the panel is low again, so that the link lies beside it
	refresh()
	_views._refresh_selector()
	for l in _drawing.links:
		if l["id"] == id:
			fly_requested.emit(l["points"][STEPS / 2])


## Changes the reading.
func read(id: String) -> void:
	reading = id
	picked = ""
	highlighted = ""
	refresh()


## Shows the figures of a line in the panel, "" for all lines.
func pick(id: String) -> void:
	picked = id
	highlighted = id
	refresh()


func _click() -> void:
	if not enabled or reading == "closures":
		return
	var l: Dictionary = _drawing.links[_drawing.hovered] if _drawing.hovered >= 0 else {}
	pick("" if l.is_empty() or l["abroad"] else l["id"])


## A build tool is open: its panel takes the place of the explanations (main.gd).
func set_quiet(on: bool) -> void:
	_quiet = on
	if _panel != null:
		_panel.visible = enabled and not _quiet


## New figures after a season or a load; reads nothing while the layer is off.
func refresh() -> void:
	if _drawing == null:
		return
	_drawing.visible = enabled
	_panel.visible = enabled and not _quiet
	shown_changed.emit()
	if not enabled:
		_drawing.links = []
		return
	# The freight of the links is that of today: no line is drawn before the years of the table of the industries.
	var data: Dictionary = economy._read("transport") if economy.structure() else {}
	var closures := reading == "closures"
	var detours: Dictionary = economy._read("transport_detours") if closures and not data.is_empty() else {}
	_drawing.camera = _camera
	_drawing.reading = reading
	_drawing.links = _placed(data if closures or data.is_empty() else {"links": TravelMap.lines(economy)}, detours)
	_drawing.highlighted = highlighted
	_drawing.queue_redraw()
	_fill(data, detours)


## The links below avalanche paths (docs/modules/avalanche.md); none without the avalanche model.
func _below_paths() -> Dictionary:
	if _below.is_empty():
		for l in economy.api.avalanche_links():
			_below[l["link"]] = true
	return _below


## The course of some links over the ground (`ids`: id -> true), for the layer "Avalanche danger".
func lines_of(ids: Dictionary) -> Array:
	if not available() or ids.is_empty():
		return []
	return _placed({"links": economy._read("transport").get("links", []).filter(func(l): return ids.has(l["id"]))}, {})


static func link_name(l: Dictionary) -> String:
	return LINK_NAMES[l["mode"]] % [l["from"], l["to"]]


## "flood, 12 days this season, closed for 5 more".
static func closure_text(c: Dictionary) -> String:
	var days := int(ceil(c["days_now"]))
	if c["days_left"] > 0.0:
		return "%s, closed %d day%s this season and %d more" % [c["cause"], days, "" if days == 1 else "s", int(ceil(c["days_left"]))]
	return "%s, closed %d day%s, open again" % [c["cause"], days, "" if days == 1 else "s"]


## The closures of a season with their link, those that are still closed first, then by days: `[link, closure]`.
static func closed_list(data: Dictionary) -> Array:
	var out := []
	for l in data.get("links", []):
		for c in l["closures"]:
			out.append([l, c])
	out.sort_custom(func(a, b):
		if (a[1]["days_left"] > 0.0) != (b[1]["days_left"] > 0.0):
			return a[1]["days_left"] > 0.0
		return a[1]["days_now"] > b[1]["days_now"])
	return out


## "heavy snowfall, blocked for 7 hours".
static func blocked_text(b: Dictionary) -> String:
	var hours := int(ceil(b["hours"]))
	return "%s, blocked for %d hour%s" % [b["cause"], hours, "" if hours == 1 else "s"]


## "snow, slower on 12 days: 94 % of the speed, 90 % of the capacity".
static func slowed_text(s: Dictionary) -> String:
	var days := int(ceil(s["days"]))
	return "%s, slower on %d day%s: %.0f %% of the speed, %.0f %% of the capacity" % [s["cause"], days, "" if days == 1 else "s", 100.0 * s["speed"], 100.0 * s["capacity"]]


## The slow lines of a season, the costliest first: `[link, entry of its slowed]`.
static func slowed_list(data: Dictionary) -> Array:
	var out := []
	for l in data.get("links", []):
		for s in l.get("slowed", []):
			out.append([l, s])
	out.sort_custom(func(a, b): return a[1]["meur"] > b[1]["meur"])
	return out


## Lines that snow blocked for hours.
static func blocked_count(data: Dictionary) -> int:
	return data.get("links", []).filter(func(l): return not l.get("blocked", []).is_empty()).size()


## Sentences on the lines that were not closed for a day but not free either.
static func hindered_texts(data: Dictionary) -> PackedStringArray:
	var out := PackedStringArray()
	var slow: Array = data.get("links", []).filter(func(l): return not l.get("slowed", []).is_empty())
	if not slow.is_empty():
		var speeds: Array = slow.map(func(l): return 100.0 * l["slowed"].map(func(s): return s["speed"]).min())
		out.append("Open but slower for a time: %d lines, at %.0f to %.0f %% of the usual speed." % [slow.size(), speeds.min(), speeds.max()])
	var blocked := blocked_count(data)
	if blocked > 0:
		out.append("Lines blocked by snow for some hours: %d" % blocked)
	return out


## Says that the avalanche danger after one snowfall closed several lines; "" when it did not.
static func snowfall_text(data: Dictionary) -> String:
	var lines: int = data.get("snow_lines", 0)
	var falls: int = data.get("snowfalls", 0)
	if lines <= falls:
		return ""
	if falls == 1:
		return "Avalanche danger after one snowfall closed %d lines: one event, several lines." % lines
	return "Avalanche danger after %d snowfalls closed %d lines: one event can close several lines." % [falls, lines]


## Tonnes with their unit; `kt` in thousand t.
static func tonnes(kt: float) -> String:
	if kt >= 1000.0:
		return "%.1f million t" % (kt / 1000.0)
	return "%s thousand t" % (Style.grouped(kt) if kt >= 10.0 else "%.1f" % kt)


## The links with their course over the ground.
func _placed(data: Dictionary, detours: Dictionary) -> Array:
	var geo: Dictionary = _terrain.georeference()
	var km: float = _terrain.cell_m() / 1000.0
	var ground := func(p: Vector2) -> Vector2: return Vector2(p.x - geo["x"], geo["y"] - p.y) / km
	var out := []
	var all: Array = data.get("links", [])
	for i in all.size():
		var l: Dictionary = all[i].duplicate()
		var a: Vector2 = ground.call(l["a"])
		var b: Vector2 = ground.call(l["b"])
		# A pen line between two places is never quite straight.
		var bow := (b - a).orthogonal() * 0.035 * (1.0 if hash(l["id"]) % 2 == 0 else -1.0)
		var points := PackedVector3Array()
		for k in STEPS + 1:
			var t := float(k) / STEPS
			var p := a.lerp(b, t) + bow * sin(PI * t)
			points.append(Vector3(p.x, _height(p), p.y))
		l["points"] = points
		l["detour"] = detours.get(i, 0.0)
		l["below"] = _below_paths().has(l["id"])
		out.append(l)
	return out


func _height(p: Vector2) -> float:
	if _continent != null:
		return _continent._height(p, _continent._share(p))
	var grid: Vector2i = _terrain.grid_size()
	return _terrain.height_at(clampf(p.x, 0.0, grid.x), clampf(p.y, 0.0, grid.y))


# ---------------------------------------------------------------------------------------------
# The panel
# ---------------------------------------------------------------------------------------------

func _fill(data: Dictionary, detours: Dictionary) -> void:
	for child in _body.get_children():
		_body.remove_child(child)
		child.queue_free()
	TravelMap.choice(self, _body)
	if reading != "closures" and not data.is_empty():
		TravelMap.fill(self, _body, _drawing.links)
		var last := Parts.actions(_body)
		if picked != "":
			Parts.button(last, "Back to all lines", pick.bind("")).name = "AllLines"
		Parts.hide(last, set_enabled.bind(false))
		return
	Style.text(_body, headline(data) if not data.is_empty() else "The roads and railways join in %d" % economy._read("season").get("structure_from", 0), "title", true)
	var closed := closed_list(data)
	var slowed := slowed_list(data)
	if data.is_empty():
		Style.text(_body, "Their freight is known for recent years only.", "small", true)
	else:
		_keys(data, closed, detours)
		if _listed:
			_list(closed, slowed)
		_class_marks(closed.map(func(x): return x[1]["cause"]))
		for text in hindered_texts(data):
			Style.text(_body, text, "small", true)
		if blocked_count(data) > 0:
			ClassMark.add(_body, "snow_blocked")
		var snow := snowfall_text(data)
		if snow != "":
			Style.text(_body, snow, "small")
		if not closed.is_empty() and not data["active"]:
			Style.text(_body, RECORD, "small", true)
		Style.text(_body, NOTE, "small", true)
	var row := Parts.actions(_body)
	if not (closed.is_empty() and slowed.is_empty()):
		Parts.button(row, "Hide the list" if _listed else "List the lines", func():
			_listed = not _listed
			refresh()).name = "List"
	if explain != null and explain.has_cause("transport"):
		Parts.button(row, "Why, and what it cost", func(): explain.open("transport"))
	Parts.hide(row, set_enabled.bind(false))


func _keys(data: Dictionary, closed: Array, detours: Dictionary) -> void:
	var key := Parts.key(_body)
	for mode in MODE_NAMES:
		Parts.entry(key, KeySwatch.new(mode), MODE_NAMES[mode])
	if not _below_paths().is_empty():
		Parts.entry(key, KeySwatch.new("below"), "Below avalanche paths")
	if closed.any(func(x): return x[0]["closed"]):
		Parts.entry(key, KeySwatch.new("closed"), "Still closed")
	if closed.any(func(x): return not x[0]["closed"]):
		Parts.entry(key, KeySwatch.new("open"), "Open again")
	if not slowed_list(data).is_empty():
		Parts.entry(key, KeySwatch.new("slow"), "Slower for some days")
	if not detours.is_empty():
		Parts.entry(key, KeySwatch.new("detour"), "More freight through detours")
	for cause in CAUSES:
		if closed.any(func(x): return x[1]["cause"] == cause) or data["links"].any(func(l): return l.get("blocked", []).any(func(b): return b["cause"] == cause)):
			Parts.entry(key, KeySwatch.new(cause), CAUSE_NAMES[cause])


func _list(closed: Array, slowed: Array) -> void:
	for x in closed.slice(0, ROWS):
		_row(x[0], closure_text(x[1]), "link")
	if closed.size() > ROWS:
		Style.text(_body, "More closures on the map: %d" % (closed.size() - ROWS), "small")
	for x in slowed.slice(0, ROWS):
		_row(x[0], slowed_text(x[1]), "slow")
	if slowed.size() > ROWS:
		Style.text(_body, "More slow lines on the map: %d" % (slowed.size() - ROWS), "small")


## What the closures of the season rest on, a mark for each cause among them, below the key and the list.
func _class_marks(causes: Array) -> void:
	if DANGER in causes:
		ClassMark.add(_named("Days closed for avalanche danger"), "snow_closures")
	if "debris flow" in causes:
		ClassMark.add(_named("Closed by debris flows"), "debris_closures")
	if "flood" in causes:
		ClassMark.add(_named("Closed by floods"), "flood_closures")


## A row that starts with `text`; the mark follows it.
func _named(text: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_2)
	_body.add_child(row)
	Style.text(row, text, "small").size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return row


func _row(l: Dictionary, text: String, kind: String) -> void:
	var row := HBoxContainer.new()
	row.set_meta(kind, l["id"])
	_body.add_child(row)
	Parts.button(row, link_name(l), show_link.bind(l["id"]))
	var what := Style.text(row, text, "small", true)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	what.size_flags_vertical = Control.SIZE_SHRINK_CENTER


static func headline(data: Dictionary) -> String:
	var lines := 0
	var still := 0
	for l in data["links"]:
		lines += int(not l["closures"].is_empty())
		still += int(l["closed"])
	if lines == 0:
		return "All lines open this season" if slowed_list(data).is_empty() and blocked_count(data) == 0 else "No closed lines this season"
	if still == 0:
		return "Lines closed this season: %d, all open again" % lines
	return "Lines closed this season: %d, still closed: %d" % [lines, still]


# ---------------------------------------------------------------------------------------------
# The mouse
# ---------------------------------------------------------------------------------------------

func _unhandled_input(event: InputEvent) -> void:
	if enabled and event is InputEventMouseMotion:
		_mouse = event.position if event.button_mask == 0 else Vector2(-1, -1)


func _process(_delta: float) -> void:
	if not enabled or _drawing == null:
		return
	_drawing.free = _layout.free_rect()
	_drawing.covered = _layout.covered_rects()
	_drawing.follow(_mouse)


## What the map says about a link under the mouse, a line each.
static func describe(l: Dictionary) -> PackedStringArray:
	var out := PackedStringArray([Language.text(link_name(l)), Language.text("%.0f km" % l["km"])])
	if l["kt_year"] >= 0.0:
		out.append(Language.text("Freight in a year without closures: about %s" % tonnes(l["kt_year"])))
	else:
		out.append(Language.text("Freight: too uncertain to be shown"))
	if l["snow"]:
		out.append(Language.text("Avalanche danger can close it"))
	if l["below"]:
		out.append(Language.text("Lies below avalanche paths"))
	for c in l["closures"]:
		out.append(Language.text(closure_text(c)))
	for b in l.get("blocked", []):
		out.append(Language.text(blocked_text(b)))
	for s in l.get("slowed", []):
		out.append(Language.text(slowed_text(s)))
	if l["detour"] > 0.0:
		out.append(Language.text("Detours this season: about %s more" % tonnes(l["detour"])))
	elif l["detour"] < 0.0:
		out.append(Language.text("Carries detours this season"))
	return out


## Sign of a cause in a circle of the radius `r`.
static func draw_sign(on: CanvasItem, at: Vector2, cause: String, r: float, ink: Color) -> void:
	on.draw_circle(at, r, Style.PAPER)
	on.draw_arc(at, r, 0.0, TAU, 28, ink, 1.6, true)
	match cause:
		"flood":
			for y in [-0.28, 0.28]:
				var wave := PackedVector2Array()
				for i in 13:
					var x := -0.62 + 1.24 * i / 12.0
					wave.append(at + Vector2(x, y + 0.15 * sin(x * 10.0)) * r)
				on.draw_polyline(wave, ink, 1.5, true)
		"debris flow":
			for p in [Vector2(-0.35, 0.3), Vector2(0.3, 0.36), Vector2(0.0, -0.28)]:
				on.draw_circle(at + p * r, 0.24 * r, ink)
		"heavy snowfall":
			for i in 3:
				var arm := Vector2.from_angle(PI * i / 3.0 + PI / 2.0) * 0.68 * r
				on.draw_line(at - arm, at + arm, ink, 1.4, true)
		"avalanche", "avalanche danger":
			# A slope with the snow that slides off it.
			on.draw_polyline(PackedVector2Array([at + Vector2(-0.6, -0.5) * r, at + Vector2(0.65, 0.5) * r]), ink, 1.6, true)
			for p in [Vector2(0.0, -0.35), Vector2(0.4, -0.02)]:
				on.draw_circle(at + p * r, 0.17 * r, ink)
		_:
			on.draw_line(at + Vector2(0.0, -0.6) * r, at + Vector2(0.0, 0.15) * r, ink, 2.0, true)
			on.draw_circle(at + Vector2(0.0, 0.5) * r, 0.14 * r, ink)


## The links over the map, at the same width at every scale. It is drawn again when the view or the link under the mouse changes.
class Drawing:
	extends Control

	const Map := preload("res://scripts/transport_map.gd")

	var camera: Camera3D
	var links := []:
		set(value):
			links = value
			hovered = -1
			_seen = Transform3D()
			slow_order = range(links.size()).filter(func(i): return not links[i].get("slowed", []).is_empty())
			slow_order.sort_custom(func(a, b): return links[a]["slowed"][0]["meur"] > links[b]["slowed"][0]["meur"])
	var slow_order := []  # the slow links, the costliest first
	var highlighted := ""
	var hovered := -1
	var reading := "closures"
	var free := Rect2()  # the map between the docks
	var covered := []  # the panels on it
	var _seen := Transform3D()
	var _seen_size := 0.0
	var _seen_mouse := Vector2(-1, -1)
	var _lines := []  # by link: its course on the screen, empty behind the camera

	func _init() -> void:
		set_anchors_preset(Control.PRESET_FULL_RECT)
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func follow(mouse: Vector2) -> void:
		if camera == null:
			return
		var moved := camera.global_transform != _seen or camera.size != _seen_size
		if moved:
			_seen = camera.global_transform
			_seen_size = camera.size
			_project()
			queue_redraw()
		if moved or mouse != _seen_mouse:
			_seen_mouse = mouse
			var now := nearest(mouse)
			if now != hovered or now >= 0:
				hovered = now
				queue_redraw()

	func _notification(what: int) -> void:
		if what == NOTIFICATION_RESIZED:
			_seen = Transform3D()

	func _project() -> void:
		_lines.clear()
		var screen := Rect2(Vector2.ZERO, size).grow(80.0)
		for l in links:
			var line := PackedVector2Array()
			var box := Rect2()
			for p in l["points"]:
				if camera.is_position_behind(p):
					line.clear()
					break
				var at := camera.unproject_position(p)
				box = Rect2(at, Vector2.ZERO) if line.is_empty() else box.expand(at)
				line.append(at)
			if line.size() > 1 and screen.intersects(box.grow(1.0)):
				var side := (line[-1] - line[0]).normalized().orthogonal() * float(Map.BESIDE[l["mode"]]) * (1.0 if reading == "closures" else Map.WIDE)
				for i in line.size():
					line[i] += side
			else:
				line.clear()
			_lines.append(line)

	## Link within reach of a point of the screen, -1 without one.
	func nearest(at: Vector2) -> int:
		var best := -1
		var least := Map.REACH
		if at.x < 0.0:
			return -1
		for i in _lines.size():
			var line: PackedVector2Array = _lines[i]
			for k in line.size() - 1:
				var d := Geometry2D.get_closest_point_to_segment(at, line[k], line[k + 1]).distance_to(at)
				if d < least:
					least = d
					best = i
		return best

	func _draw() -> void:
		if camera == null or _lines.size() != links.size():
			return
		if reading != "closures":
			_draw_travel()
			return
		for i in links.size():
			var kt: float = links[i]["detour"]
			if kt != 0.0 and not _lines[i].is_empty():
				var w: float = Map.DETOUR_PX[int(kt >= Map.DETOUR_KT[0]) + int(kt >= Map.DETOUR_KT[1])]
				draw_polyline(_lines[i], Color(Style.CAUTION, 0.42), w, true)
		for i in links.size():
			if not _lines[i].is_empty():
				Map.draw_slow(self, _lines[i], Map.days_slow(links[i]))
				Map.draw_line_of(self, _lines[i], links[i]["mode"], 0.45 if links[i]["abroad"] else 1.0)
				if links[i]["below"]:
					Map.draw_below_paths(self, _lines[i])
		_draw_places()
		var signs := []
		for i in links.size():
			if _lines[i].is_empty():
				continue
			if not links[i]["closures"].is_empty():
				Map.draw_closed(self, _lines[i], links[i]["closed"])
			elif links[i].get("blocked", []).is_empty():
				continue
			signs.append(i)
		for i in links.size():
			if (i == hovered or links[i]["id"] == highlighted) and not _lines[i].is_empty():
				draw_polyline(_lines[i], Color(Style.FOCUS, 0.75), 9.0, true)
				Map.draw_line_of(self, _lines[i], links[i]["mode"], 1.0)
		_draw_signs(signs)
		if hovered >= 0:
			_draw_note(_seen_mouse, Map.describe(links[hovered]))

	## The readings "Load" and "Condition": the lines abroad first, then those with the least load, so that the busy ones lie on top.
	func _draw_travel() -> void:
		var order := range(links.size()).filter(func(i): return not _lines[i].is_empty())
		order.sort_custom(func(a, b):
			if links[a]["abroad"] != links[b]["abroad"]:
				return links[a]["abroad"]
			return links[a]["persons"] < links[b]["persons"])
		for i in order:
			if i == hovered or links[i]["id"] == highlighted:
				draw_polyline(_lines[i], Color(Style.FOCUS, 0.75), Map.TravelMap.WIDTHS[-1] + 7.0, true)
			Map.TravelMap.draw(self, _lines[i], links[i], reading)
		_draw_places()
		if hovered >= 0:
			_draw_note(_seen_mouse, Map.TravelMap.describe(links[hovered], reading))

	func _draw_places() -> void:
		var done := {}
		for i in links.size():
			if _lines[i].is_empty():
				continue
			for end in [["from", 0], ["to", Map.STEPS]]:
				var name: String = links[i][end[0]]
				if done.has(name):
					continue
				done[name] = true
				var at := camera.unproject_position(links[i]["points"][end[1]])
				draw_circle(at, 3.2, Style.PAPER)
				draw_arc(at, 3.2, 0.0, TAU, 16, Style.INK, 1.2, true)

	## A sign in the middle of every closed link, and beside it the days, where they do not cover each other.
	func _draw_signs(list: Array) -> void:
		var taken: Array[Rect2] = []
		for i in list:
			var c: Vector2 = _lines[i][Map.STEPS / 2]
			taken.append(Rect2(c, Vector2.ZERO).grow(Map.SIGN))
		var font := Style.font("sans_semibold")
		var named := 0
		list.sort_custom(func(a, b): return int(links[a]["closed"]) > int(links[b]["closed"]))
		for i in list:
			var l: Dictionary = links[i]
			var brief: bool = l["closures"].is_empty()
			var c: Dictionary = l["blocked"][-1] if brief else l["closures"][-1]
			var ink := Style.ALERT if l["closed"] else Style.INK_2
			var at: Vector2 = _lines[i][Map.STEPS / 2]
			Map.draw_sign(self, at, c["cause"], Map.SIGN, ink)
			var words := ""
			if brief:
				var hours := int(ceil(c["hours"]))
				words = Language.text("%d hour%s" % [hours, "" if hours == 1 else "s"])
			else:
				var days := int(ceil(c["days_left"] if l["closed"] else c["days_now"]))
				words = Language.text(("%d day%s left" if l["closed"] else "%d day%s") % [days, "" if days == 1 else "s"])
			if named < Map.LABELS:
				named += int(_label(at + Vector2(Map.SIGN + 3.0, 0.0), words, ink, font, taken))
		# The costliest slow lines, beside their middle.
		named = 0
		for i in slow_order:
			if named >= Map.SLOW_LABELS:
				break
			if list.has(i) or _lines[i].is_empty():
				continue
			var s: Dictionary = links[i]["slowed"][0]
			var days := int(ceil(s["days"]))
			var words := Language.text("%d day%s at %.0f %%" % [days, "" if days == 1 else "s", 100.0 * s["speed"]])
			named += int(_label(_lines[i][Map.STEPS / 2] + Vector2(6.0, 0.0), words, Map.SLOW, font, taken))

	## Words in a small box right of `at`; false when it would cover another one.
	func _label(at: Vector2, words: String, ink: Color, font: Font, taken: Array[Rect2]) -> bool:
		var extent := font.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12)
		var box := Rect2(at + Vector2(0.0, -extent.y * 0.5 - 1.0), extent + Vector2(8, 2))
		if taken.any(func(r: Rect2): return r.intersects(box)):
			return false
		taken.append(box)
		draw_rect(box, Color(Style.PAPER, 0.92))
		draw_rect(box, Color(ink, 0.8), false, 1.0)
		draw_string(font, box.position + Vector2(4, font.get_ascent(12) + 1.0), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Style.INK)
		return true

	func _draw_note(at: Vector2, lines: PackedStringArray) -> void:
		var font := Style.font("sans")
		var bold := Style.font("sans_semibold")
		var width := 0.0
		for i in lines.size():
			width = maxf(width, (bold if i == 0 else font).get_string_size(lines[i], HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x)
		var step := 17.0
		var extent := Vector2(width + 16.0, step * lines.size() + 10.0)
		var box := Rect2(at + Vector2(16, 14), extent)
		# The first corner around the mouse that no panel covers.
		for corner in [Vector2(16, 14), Vector2(16, -14 - extent.y), Vector2(-16 - extent.x, 14), -Vector2(16, 14) - extent]:
			var here := Rect2(at + corner, extent)
			if free.encloses(here) and not covered.any(func(r: Rect2): return r.intersects(here)):
				box = here
				break
		draw_rect(box, Style.PAPER)
		draw_rect(box, Style.INK, false, 1.2)
		for i in lines.size():
			draw_string(bold if i == 0 else font, box.position + Vector2(8, 18.0 + step * i), lines[i], HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Style.INK if i == 0 else Style.INK_2)


## A link in the hand of its mode: road a full stroke, railway a thin stroke with sleepers, Danube a wash of water.
static func draw_line_of(on: CanvasItem, line: PackedVector2Array, mode: String, strength: float) -> void:
	match mode:
		"road":
			on.draw_polyline(line, Color(Style.INK, 0.85 * strength), 1.8, true)
		"rail":
			on.draw_polyline(line, Color(Style.INK_2, 0.9 * strength), 1.1, true)
			var rest := 4.0
			for i in line.size() - 1:
				var d := line[i + 1] - line[i]
				var length := d.length()
				var across := d.normalized().orthogonal() * 2.6
				while rest < length:
					var p := line[i] + d * rest / length
					on.draw_line(p - across, p + across, Color(Style.INK_2, 0.9 * strength), 1.1, true)
					rest += 8.0
				rest -= length
		_:
			on.draw_polyline(line, Color(Style.RIVER_HIGH, 0.6 * strength), 5.0, true)


## A link below avalanche paths: short strokes on one side, as a map draws the foot of a slope. It says nothing on closures.
static func draw_below_paths(on: CanvasItem, line: PackedVector2Array) -> void:
	var rest := 6.0
	for i in line.size() - 1:
		var d := line[i + 1] - line[i]
		var length := d.length()
		var up := d.normalized().orthogonal() * 7.0
		while rest < length:
			var p := line[i] + d * rest / length
			on.draw_line(p + up * 0.35, p + up, Style.INK, 1.4, true)
			rest += 6.0
		rest -= length


## Days of the season on which a link was open but slower.
static func days_slow(l: Dictionary) -> float:
	return l.get("slowed", []).reduce(func(sum, s): return sum + s["days"], 0.0)


## A slow link: a calm wash under its line.
static func draw_slow(on: CanvasItem, line: PackedVector2Array, days: float) -> void:
	if days > 0.0:
		on.draw_polyline(line, Color(SLOW, 0.6), SLOW_PX[int(days >= SLOW_DAYS[0]) + int(days >= SLOW_DAYS[1])], true)


## A closed link: a red stroke, broken where the link is open again.
static func draw_closed(on: CanvasItem, line: PackedVector2Array, still: bool) -> void:
	if still:
		on.draw_polyline(line, Style.ALERT, 4.0, true)
		return
	for i in line.size() - 1:
		on.draw_dashed_line(line[i], line[i + 1], Color(Style.ALERT, 0.85), 2.6, 5.0, true, true)


## Swatch of the key: a mode, a state of a link or the sign of a cause.
class KeySwatch:
	extends Control

	const Map := preload("res://scripts/transport_map.gd")

	var kind := ""

	func _init(p_kind: String) -> void:
		kind = p_kind
		custom_minimum_size = Vector2(16 if kind in Map.CAUSES else 28, 16)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		var line := PackedVector2Array([Vector2(1, size.y / 2.0), Vector2(size.x - 1.0, size.y / 2.0)])
		if kind in Map.CAUSES:
			Map.draw_sign(self, size / 2.0, kind, 7.0, Style.INK_2)
		elif kind == "detour":
			draw_polyline(line, Color(Style.CAUTION, 0.42), 9.0, true)
			Map.draw_line_of(self, line, "road", 1.0)
		elif kind == "slow":
			Map.draw_slow(self, line, Map.SLOW_DAYS[1])
			Map.draw_line_of(self, line, "road", 1.0)
		elif kind == "below":
			Map.draw_line_of(self, line, "road", 1.0)
			Map.draw_below_paths(self, line)
		elif kind in ["closed", "open"]:
			Map.draw_closed(self, line, kind == "closed")
		else:
			Map.draw_line_of(self, line, kind, 1.0)
