extends Node
## Map layer "Avalanche danger" (docs/modules/views.md, "Avalanche danger"): the danger level that the snow model of the game gives to every
## warning region on a day of the last season (docs/modules/avalanche.md), in the colours and with the numbers of the European scale, inside the official outlines of the regions, and the
## roads and railways that lie below avalanche paths. Listed under "Over the map" in Map views, only in a game with the model. The panel
## (danger_panel.gd) chooses the day and shows a simulated bulletin of one region.
##
## It reads the `avalanche_*` accessors of `UpstreamActions` (sim/upstream-godot/src/avalanche_view_api.rs) once a season and only while it is
## on, and changes nothing. The levels close no line and damage nothing in the game; the panel says so, and with the switches
## `release` and `damage` that avalanches of the same model close lines and damage works.

signal fly_requested(point: Vector3)

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Panel_ := preload("res://scripts/danger_panel.gd")

const TITLE := "Avalanche danger"
const TOOLTIP := "Simulated danger level of every warning region on a day of the last winter season, with the reasons, and the roads and railways below avalanche paths. Not an official bulletin."
const LEVELS := 4
const TEXELS := 4  # of the areas of the regions, per display cell and side: the outlines are exact to a quarter of a cell
const BADGE := 8.0  # half the side of a number on the map, px
const WIDE := 1.7  # width of the badge "2–3" over its height

var api  # UpstreamActions, or made-up levels in a check
var enabled := false
var day := 0
var region := -1  # region of the bulletin, -1 for the whole country
var season := {}  # `avalanche_season`; empty without levels
var levels: Array[PackedByteArray] = []  # by day, then by region
var marks: Array[PackedByteArray] = []  # 1 for a level shown as "2 to 3", as `levels`; empty days in a loaded game, whose save does not hold them
var events: Array[PackedInt32Array] = []  # units with a simulated avalanche by day, a unit once a day; empty without them
var regions: Array = []
var links: Array = []  # lines below avalanche paths with their course on the map

var _camera: Camera3D
var _layout
var _views
var _weather
var _transport
var _drawing: Numbers
var _panel: PanelContainer
var _content
var _unit_regions := PackedInt32Array()  # the map of a package without outlines
var _areas: Image  # region plus one by texel; null without outlines
var _area_texture: Texture2D
var _middles := PackedVector2Array()
var _outlines: MeshInstance3D
var _clicked := Vector2.INF
var _quiet := false
var _seen_replay := -1


func setup(p_api, p_camera: Camera3D, p_layout, p_views, p_weather, p_transport) -> void:
	api = p_api
	_camera = p_camera
	_layout = p_layout
	_views = p_views
	_weather = p_weather
	_transport = p_transport
	name = "AvalancheDanger"
	attach()


## Builds the layer when the game has the model; nothing otherwise.
func attach() -> void:
	if not available() or _drawing != null:
		return
	var marks := CanvasLayer.new()
	marks.layer = Style.LAYER_MAP_MARKS
	add_child(marks)
	_drawing = Numbers.new()
	_drawing.name = "Levels"
	_drawing.visible = false
	marks.add_child(_drawing)
	var made: Array = _layout.add_region_panel(false, 660, 0.66)
	_panel = made[0]
	_panel.name = "DangerPanel"
	_panel.visible = false
	_content = Panel_.new(self, made[1])
	_views.add_overlay(TITLE, TOOLTIP, func() -> bool: return enabled, set_enabled)
	_views.find_changed.connect(func(by: String):
		# Another reading of the regions took the colours of the map.
		if enabled and by != TITLE and _views.finding:
			_leave())
	_views.ground_clicked.connect(func(at: Vector2): _clicked = at)
	# The two layers take turns: both have a panel of their own, and closed lines must not look like a result of a level.
	if _transport != null:
		_transport.shown_changed.connect(func():
			if enabled and _transport.enabled:
				set_enabled(false))


func available() -> bool:
	return api != null and api.avalanche_on()


func set_enabled(on: bool) -> void:
	if _drawing == null or on == enabled:
		return
	if on and _transport != null:
		_transport.set_enabled(false)
	enabled = on
	region = -1
	refresh()
	if not on:
		_views.set_find(PackedFloat32Array(), PackedByteArray(), false, TITLE)
	_views._refresh_selector()


func _leave() -> void:
	enabled = false
	refresh()
	_views._refresh_selector()


## Shows the layer: `target` is empty, `<region>` or `<region>:<day>` (links of the season report and of the page Why).
func show_target(target := "") -> void:
	if _drawing == null:
		return
	set_enabled(true)
	var parts := target.split(":", false)
	if parts.size() > 1:
		day = clampi(int(parts[1]), 0, maxi(levels.size() - 1, 0))
	select(int(parts[0]) if parts.size() > 0 else -1)
	_views._refresh_selector()
	if region >= 0:
		var point: Vector3 = _middle(region)
		if point.is_finite():
			fly_requested.emit(point)


## A build tool is open: its panel takes the place of this one (main.gd).
func set_quiet(on: bool) -> void:
	_quiet = on
	if _panel != null:
		_panel.visible = enabled and not _quiet


## New levels after a season or a load; reads nothing while the layer is off.
func refresh() -> void:
	if _drawing == null:
		return
	_drawing.visible = enabled
	_clicked = Vector2.INF
	_panel.visible = enabled and not _quiet
	if _outlines != null:
		_outlines.visible = false
	if not enabled:
		return
	var now: Dictionary = api.avalanche_season()
	if now.get("start", "") != season.get("start", "") or levels.is_empty() or now.is_empty():
		_read(now)
	_content.build()
	_show()


func _read(now: Dictionary) -> void:
	season = now
	regions = api.avalanche_regions()
	_unit_regions = api.avalanche_unit_regions()
	if _outlines == null:
		_read_outlines()
	levels.clear()
	marks.clear()
	for d in season.get("days", 0):
		levels.append(api.avalanche_levels(d))
		marks.append(api.avalanche_between(d))
	events.clear()
	var drawn: Dictionary = api.avalanche_events()
	if drawn.get("on", false):
		for d in levels.size():
			events.append(PackedInt32Array())
		for k in drawn["days"].size():
			events[drawn["days"][k]].append(drawn["units"][k])
	day = highest_day(levels)
	region = mini(region, regions.size() - 1)
	var points := PackedVector3Array()
	Language.add_names(PackedStringArray(regions.map(func(r): return r["name"])))
	for r in regions.size():
		points.append(_middle(r))
	_drawing.points = points
	var below := {}
	for l in api.avalanche_links():
		below[l["link"]] = true
	links = _transport.lines_of(below) if _transport != null else []


func _middle(r: int) -> Vector3:
	if r < _middles.size() and _middles[r].is_finite():
		return _on_ground(_middles[r])
	return _views.focus_point(PackedInt32Array(Array(regions[r]["units"])))


func _on_ground(at: Vector2) -> Vector3:
	return Vector3(at.x, _views.terrain_height(at.x, at.y), at.y)


## The areas and the outlines of the regions, once a game: they do not change. A package from before the outlines keeps the colours by unit.
func _read_outlines() -> void:
	_outlines = MeshInstance3D.new()
	_outlines.name = "RegionLines"
	add_child(_outlines)
	var grid := Vector2i(_views.terrain.grid_size())
	var areas: Dictionary = api.avalanche_region_areas(grid.x, grid.y, TEXELS)
	if areas.is_empty():
		return
	_middles = areas["middles"]
	_areas = Image.create_from_data(grid.x * TEXELS, grid.y * TEXELS, false, Image.FORMAT_R8, areas["texels"])
	_area_texture = ImageTexture.create_from_image(_areas)
	var ends := PackedVector3Array()
	for l in api.avalanche_region_lines():
		var line: PackedVector2Array = l["points"]
		var last := _on_ground(line[0])
		for i in range(1, line.size()):
			# Short pieces, so that the line stays on the relief.
			var pieces := maxi(1, ceili(line[i - 1].distance_to(line[i])))
			for k in range(1, pieces + 1):
				var next := _on_ground(line[i - 1].lerp(line[i], float(k) / pieces))
				ends.append(last)
				ends.append(next)
				last = next
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = ends
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, arrays)
	var ink := StandardMaterial3D.new()
	ink.albedo_color = Color(Style.INK, 0.75)
	ink.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	ink.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	ink.no_depth_test = true
	_outlines.mesh = mesh
	_outlines.material_override = ink


## Region at a point of the display grid, -1 outside of all.
func region_at(at: Vector2) -> int:
	if not at.is_finite():
		return -1
	if _areas == null:
		var u: int = _views.sim.unit_at_cell(int(floor(at.x)), int(floor(at.y)))
		return _unit_regions[u] if u >= 0 and u < _unit_regions.size() else -1
	var p := Vector2i((at * TEXELS).floor())
	return _areas.get_pixelv(p).r8 - 1 if Rect2i(Vector2i.ZERO, _areas.get_size()).has_point(p) else -1


## First day on which most regions have the highest level of the season.
static func highest_day(p_levels: Array[PackedByteArray]) -> int:
	var best := [0, 0]
	var found := 0
	for d in p_levels.size():
		var top := 0
		var count := 0
		for l in p_levels[d]:
			if l > top:
				top = l
				count = 0
			count += int(l == top)
		if top > best[0] or (top == best[0] and count > best[1]):
			best = [top, count]
			found = d
	return found


## The season has days with a danger level (November to April).
func has_levels() -> bool:
	return not levels.is_empty() and levels.any(func(l): return l.count(0) < l.size())


## A season was played and the game has no levels of it: a save from before the model.
func without_history() -> bool:
	return season.is_empty() and not api.outcome().is_empty()


func level_of(r: int, d: int) -> int:
	return levels[d][r] if d >= 0 and d < levels.size() and r >= 0 and r < levels[d].size() else 0


## The level is shown as "2 to 3".
func between(r: int, d: int) -> bool:
	return d >= 0 and d < marks.size() and r >= 0 and r < marks[d].size() and marks[d][r] > 0


## The marks "2 to 3" of the season are known: not in a game loaded after it.
func has_marks() -> bool:
	return marks.any(func(m): return not m.is_empty())


## Days of the season at a level that are shown as "2 to 3".
func marked_days(r: int, level: int) -> int:
	return range(levels.size()).filter(func(d): return level_of(r, d) == level and between(r, d)).size()


## Simulated avalanches on a day in a region, or in the country for -1. A unit counts for the region that holds most of its release terrain.
func avalanches(r: int, d: int) -> int:
	if d < 0 or d >= events.size():
		return 0
	return events[d].size() if r < 0 else Array(events[d]).filter(func(u): return _unit_regions[u] == r).size()


## Regions at 1, 2, "2 to 3", 3 and 4 on a day.
func shares(d: int) -> PackedInt32Array:
	var out := PackedInt32Array([0, 0, 0, 0, 0])
	for r in levels[d].size():
		var l := levels[d][r]
		if l > 0:
			out[2 if between(r, d) else [0, 1, 3, 4][l - 1]] += 1
	return out


func set_day(d: int) -> void:
	d = clampi(d, 0, maxi(levels.size() - 1, 0))
	if d != day:
		day = d
		_show()


func select(r: int) -> void:
	region = r if r >= 0 and r < regions.size() else -1
	_content.build()
	_show()


## The day on the map and in the panel.
func _show() -> void:
	var shown := has_levels()
	var severity := PackedFloat32Array()
	for r in regions.size() if _areas != null else _unit_regions:
		var l := 2.5 if between(r, day) else float(level_of(r, day))
		# The colours of the shader begin at 0.1; 0 stays without colour.
		severity.append(0.1 + 0.9 * (l - 1.0) / (LEVELS - 1) if l > 0.0 else 0.0)
	var unknown := PackedByteArray()
	unknown.resize(severity.size())
	_views.set_find(severity, unknown, shown, TITLE, Style.DANGER, _area_texture)
	_outlines.visible = shown
	_drawing.camera = _camera
	_drawing.levels = levels[day] if shown else PackedByteArray()
	_drawing.marks = marks[day] if shown else PackedByteArray()
	_drawing.selected = region
	_drawing.links = links
	_drawing.refresh()
	_content.show_day()


func _process(_delta: float) -> void:
	if not enabled or _drawing == null:
		return
	_drawing.free = _layout.free_rect()
	_drawing.follow()
	# A click on the map chooses the region under it.
	if _clicked.is_finite():
		var r := region_at(_clicked)
		_clicked = Vector2.INF
		if r >= 0 and r != region:
			select(r)
	# The day follows the replay of the weather.
	var replay: int = _weather._day if _weather != null and _weather.playing else -1
	if replay != _seen_replay:
		_seen_replay = replay
		if replay >= 0:
			set_day(replay)


## The number of every region on its colour, and the lines below avalanche paths; at the same size at every scale.
class Numbers:
	extends Control

	const Map := preload("res://scripts/danger_map.gd")
	const TransportMap := preload("res://scripts/transport_map.gd")

	var camera: Camera3D
	var points := PackedVector3Array()
	var levels := PackedByteArray()
	var marks := PackedByteArray()
	var links := []
	var selected := -1
	var free := Rect2()
	var _seen := Transform3D()
	var _seen_size := 0.0

	func _init() -> void:
		set_anchors_preset(Control.PRESET_FULL_RECT)
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func refresh() -> void:
		_seen = Transform3D()
		queue_redraw()

	func follow() -> void:
		if camera != null and (camera.global_transform != _seen or camera.size != _seen_size):
			_seen = camera.global_transform
			_seen_size = camera.size
			queue_redraw()

	func _draw() -> void:
		if camera == null:
			return
		for l in links:
			var line := PackedVector2Array()
			for p in l["points"]:
				if camera.is_position_behind(p):
					line.clear()
					break
				line.append(camera.unproject_position(p))
			if line.size() > 1:
				TransportMap.draw_line_of(self, line, l["mode"], 1.0)
				TransportMap.draw_below_paths(self, line)
		var order: Array = range(mini(levels.size(), points.size()))
		# The selected region first, then the highest levels: a number that would cover another one stays away.
		order.sort_custom(func(a, b): return [int(a == selected), levels[a], b] > [int(b == selected), levels[b], a])
		var taken: Array[Rect2] = []
		var font := Style.font("sans_semibold")
		for r in order:
			if levels[r] == 0 or not points[r].is_finite() or camera.is_position_behind(points[r]):
				continue
			var at := camera.unproject_position(points[r])
			var near: bool = r < marks.size() and marks[r] > 0
			var half := Vector2(WIDE if near else 1.0, 1.0) * BADGE * (1.4 if r == selected else 1.0)
			var box := Rect2(at - half, 2.0 * half)
			if not free.intersects(box) or taken.any(func(t: Rect2): return t.intersects(box)):
				continue
			taken.append(box)
			Map.draw_badge(self, box, levels[r], font, 2.2 if r == selected else 1.0, near)


## A danger level: its number on its colour, in a pen outline; "2–3" on the colours of both.
static func draw_badge(on: CanvasItem, box: Rect2, level: int, font: Font, width := 1.0, between := false) -> void:
	on.draw_rect(box, Style.DANGER[1 if between else level - 1])
	if between:
		on.draw_rect(Rect2(box.position + Vector2(box.size.x / 2.0, 0.0), box.size * Vector2(0.5, 1.0)), Style.DANGER[2])
	on.draw_rect(box, Style.INK, false, width)
	var words := "2–3" if between else str(level)
	var px := int(box.size.y * 0.8)
	var extent := font.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, px)
	on.draw_string(font, box.get_center() + Vector2(-extent.x / 2.0, font.get_ascent(px) - extent.y / 2.0), words, HORIZONTAL_ALIGNMENT_LEFT, -1, px, Style.INK)
