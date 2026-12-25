extends Node3D
## The land around the map: a rough ink drawing of the continent (coast, seas, large rivers, borders, names) on which
## the basin lies, so that the map does not end at the edge of its package. It is a drawing only: nothing here is
## simulated. Data: `regions/common/continents/<name>.json` and `<name>-water.png`, written by
## `pipeline/continent_map.py` from Natural Earth (public domain). The first continent whose reference system is that of
## the package is drawn; without one the map lies on blank paper as before. Docs: docs/modules/views.md.
##
## The relief outside the catchment sinks to the level of the sheet and fades towards the edge of the display grid
## (`margin_fade` of the terrain, terrain_view.gdshader), and the rivers of the drawing appear at the same rate.

const DataPaths := preload("res://scripts/data_paths.gd")
const Language := preload("res://scripts/language.gd")
const Style := preload("res://scripts/style.gd")

const FOLDER := "regions/common/continents"
## Blank paper around the box of the drawing, km: more than the widest view shows beyond it.
const PAPER_KM := 9000.0
## Depth of the sheet below the lowest point of the map, world units.
const DEPTH := 0.06
## Half widths, px.
const COAST_PX := 0.7
const BORDER_PX := 0.6
const PLAYER_BORDER_PX := 1.5
const RIVER_PX := [1.5, 1.5, 1.35, 1.2, 1.0, 0.9, 0.75, 0.65, 0.55, 0.5]
## Coarsest scale at which a river of this rank is drawn, km per pixel.
const RIVER_KM_PX := [20.0, 20.0, 20.0, 12.0, 7.0, 5.0, 3.2, 2.4, 1.7, 1.2]
## Within this distance of the map the lines are rounded, km: from close by the bends of a rough line are corners.
const ROUND_KM := 450.0
## Names by kind and rank: largest height of the view in which the name shows, km; size of the letters; weight
## against the other names (the names of the basin weigh more, sites.gd).
const NAME_VIEW_KM := {
	"country": [20000.0, 3600.0, 2400.0], "sea": [20000.0, 3600.0, 2400.0],
	"city": [3200.0, 1900.0, 1000.0], "river": [3000.0, 2600.0, 1100.0], "basin": [1e9],
}
const NAME_SIZE := {"country": [28, 24, 20], "sea": [26, 22, 20], "city": [21, 20, 19], "river": [19, 18, 17], "basin": [24]}
const NAME_WEIGHT := {"country": [90.0, 80.0, 70.0], "sea": [75.0, 65.0, 60.0], "city": [85.0, 55.0, 40.0], "river": [50.0, 45.0, 35.0], "basin": [99.0]}
## Zoom ratio (1 at the start) from which the names that wait are shown.
const WAIT_ZOOM := {"country": 1.9, "city": 2.6, "river": 2.6, "sea": 1.0, "basin": 2.6}

var box := Rect2()  ## box of the drawing on the ground plane, world units
## Names (Label3D) for sites.gd and the checks: `{label, rank, kind, waits}`; a name that waits shows only once the basin
## is small on the map (the player's country, what lies on the display grid, the basin itself).
var names: Array = []
var counts := {}  ## lines drawn by kind

var _terrain
var _origin := Vector2.ZERO  # km, upper-left corner of the display grid
var _km := 1.0  # km per world unit
var _level := 0.0
var _grid := Vector2i.ZERO
var _fade := PackedFloat32Array()


## Draws the continent under the map; false when there is none for this package.
func setup(p_terrain, terrain_material: ShaderMaterial, basin: String) -> bool:
	_terrain = p_terrain
	var geo: Dictionary = _terrain.georeference()
	var data := find(str(geo.get("crs", "")))
	if data.is_empty():
		return false
	_origin = Vector2(geo["x"], geo["y"])
	_km = _terrain.cell_m() / 1000.0
	_level = float(geo["level"]) - DEPTH
	_grid = _terrain.grid_size()
	_fade = _terrain.margin_fade()
	var image := Image.load_from_file(data["folder"].path_join(data["name"] + "-water.png"))
	if image == null:
		return false
	var b: Array = data["box_km"]
	box = Rect2((b[0] - _origin.x) / _km, (_origin.y - b[3]) / _km, (b[2] - b[0]) / _km, (b[3] - b[1]) / _km)
	_sheet(data, image)
	_lines(data["lines"])
	_names(data["labels"])
	# A country map is named by its country; a catchment gets its own name once it is a spot on the continent.
	if _grid.x * _km < 200.0:
		_name({"en": basin, "kind": "basin", "rank": 0}, Vector2(_grid) / 2.0, true)
	var fade := Image.create_from_data(_grid.x + 1, _grid.y + 1, false, Image.FORMAT_RF, _fade.to_byte_array())
	terrain_material.set_shader_parameter("margin_fade", ImageTexture.create_from_image(fade))
	terrain_material.set_shader_parameter("sheet_level", _level)
	terrain_material.set_shader_parameter("has_sheet", true)
	return true


## The drawing for a reference system: its JSON with `folder` and `name`, {} when there is none.
static func find(crs: String) -> Dictionary:
	var folder := DataPaths.root_dir().path_join(FOLDER)
	if crs == "" or not DirAccess.dir_exists_absolute(folder):
		return {}
	for file in DirAccess.get_files_at(folder):
		if file.get_extension() != "json":
			continue
		var data = JSON.parse_string(FileAccess.get_file_as_string(folder.path_join(file)))
		if data is Dictionary and data.get("crs", "") == crs:
			data["folder"] = folder
			data["name"] = file.get_basename()
			return data
	return {}


## A point in km on the ground plane (x, z in world units).
func ground(p: Array) -> Vector2:
	return Vector2((p[0] - _origin.x) / _km, (_origin.y - p[1]) / _km)


func _sheet(data: Dictionary, image: Image) -> void:
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/continent_sheet.gdshader")
	m.set_shader_parameter("water", ImageTexture.create_from_image(image))
	var b: Array = data["box_km"]
	m.set_shader_parameter("box_km", Vector4(b[0], b[1], b[2], b[3]))
	m.set_shader_parameter("step_km", data["step_km"])
	m.set_shader_parameter("origin_km", _origin)
	m.set_shader_parameter("km_per_cell", _km)
	m.set_shader_parameter("paper_color", Style.MAP_PAPER)
	m.set_shader_parameter("water_color", Style.RIVER_LOW)
	var plane := PlaneMesh.new()
	plane.size = box.size + Vector2.ONE * 2.0 * PAPER_KM / _km
	var node := MeshInstance3D.new()
	node.mesh = plane
	node.material_override = m
	node.position = Vector3(box.get_center().x, _level, box.get_center().y)
	# The shader reads the ground position from the vertex, so the plane carries it.
	m.set_shader_parameter("origin_km", _origin + Vector2(node.position.x, -node.position.z) * _km)
	add_child(node)


## Share of the drawing that shows at a ground point: 1 outside the display grid, 0 at the catchment.
func _share(p: Vector2) -> float:
	if p.x <= 0.0 or p.y <= 0.0 or p.x >= _grid.x or p.y >= _grid.y:
		return 1.0
	return _fade[int(p.y) * (_grid.x + 1) + int(p.x)]


## Height of the drawing at a ground point: the sheet, or the sinking relief inside the display grid.
func _height(p: Vector2, share: float) -> float:
	return _level + 0.04 if share >= 1.0 else lerpf(_terrain.height_at(p.x, p.y), _level, share) + 0.12


func _lines(lines: Array) -> void:
	var inner := Rect2(Vector2.ZERO, Vector2(_grid))
	var player: String = _terrain.border_player()
	var vertices := PackedVector3Array()
	var sides := PackedVector3Array()
	var uv := PackedVector2Array()
	var uv2 := PackedVector2Array()
	var colors := PackedColorArray()
	var index := PackedInt32Array()
	for line in lines:
		var kind: String = line["kind"]
		counts[kind] = int(counts.get(kind, 0)) + 1
		var ink := Style.INK_2
		var half := COAST_PX
		var until := 1e6
		var strength := 0.85
		match kind:
			"border":
				ink = Style.INK_3
				half = BORDER_PX
				if player != "" and line["countries"].has(player):
					ink = Style.BORDER_INK
					half = PLAYER_BORDER_PX
			"river":
				var rank := clampi(int(line["rank"]), 0, RIVER_PX.size() - 1)
				ink = Style.RIVER_HIGH.lerp(Style.RIVER_LOW, 0.55)
				half = RIVER_PX[rank]
				until = RIVER_KM_PX[rank]
		# Inside the display grid the line follows the relief: steps of at most three cells there. The borders of
		# the package are drawn by the terrain there, so those of the drawing stop at its edge.
		var points := PackedVector2Array()
		var last := Vector2.INF
		for p in _rounded(line["points"]):
			if last.is_finite() and inner.grow(3.0).intersects(Rect2(last, Vector2.ZERO).expand(p)):
				var steps := int(ceil(last.distance_to(p) / 3.0))
				for k in range(1, mini(steps, 4000)):
					points.append(last.lerp(p, float(k) / steps))
			points.append(p)
			last = p
		var n := points.size()
		if n < 2:
			continue
		var first := vertices.size()
		for i in n:
			var p := points[i]
			var direction := (points[mini(i + 1, n - 1)] - points[maxi(i - 1, 0)]).normalized()
			var share := _share(p)
			var alpha := strength * share * _edge(p)
			if kind != "river" and share < 1.0:
				alpha = 0.0
			var at := Vector3(p.x, _height(p, share), p.y)
			var side := Vector3(-direction.y, 0.0, direction.x)
			for s in [-1.0, 1.0]:
				vertices.append(at)
				sides.append(side)
				uv.append(Vector2(s, half))
				uv2.append(Vector2(alpha, until))
				colors.append(ink)
			if i > 0:
				var v := first + 2 * i
				index.append_array(PackedInt32Array([v - 2, v - 1, v, v, v - 1, v + 1]))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_NORMAL] = sides
	arrays[Mesh.ARRAY_TEX_UV] = uv
	arrays[Mesh.ARRAY_TEX_UV2] = uv2
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_INDEX] = index
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/continent_lines.gdshader")
	m.set_shader_parameter("km_per_cell", _km)
	m.render_priority = -10
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = m
	add_child(node)


## The points of a line on the ground plane, near the map with three more between two of them on a Catmull-Rom curve.
func _rounded(raw: Array) -> PackedVector2Array:
	var near := Rect2(Vector2.ZERO, Vector2(_grid)).grow(ROUND_KM / _km)
	var p := PackedVector2Array()
	for point in raw:
		p.append(ground(point))
	var out := PackedVector2Array()
	for i in p.size():
		if i > 0 and near.has_point(p[i]):
			for k in [0.25, 0.5, 0.75]:
				out.append(p[i - 1].cubic_interpolate(p[i], p[maxi(i - 2, 0)], p[mini(i + 1, p.size() - 1)], k))
		out.append(p[i])
	return out


## The drawing dissolves towards the edge of its box (as the sea in continent_sheet.gdshader).
func _edge(p: Vector2) -> float:
	var inside := (p - box.position).min(box.end - p)
	return smoothstep(0.0, 200.0, minf(inside.x, inside.y) * _km)


func _names(labels: Array) -> void:
	var player: String = _terrain.border_player()
	for entry in labels:
		var at := ground(entry["at"])
		var waits: bool = entry["kind"] != "sea" and _share(at) < 1.0 and entry["kind"] != "country"
		_name(entry, at, waits or (player != "" and entry.get("iso3", "") == player))


func _name(entry: Dictionary, at: Vector2, waits: bool) -> void:
	var kind: String = entry["kind"]
	var label := Label3D.new()
	# Proper names, not texts of the interface.
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.font = Style.font("hand")
	label.modulate = Style.INK_2
	label.outline_modulate = Color(Style.MAP_PAPER, 0.75)
	match kind:
		"sea", "river":
			label.modulate = Style.RIVER_HIGH.lerp(Style.RIVER_LOW, 0.35)
		"city", "basin":
			label.line_spacing = -7.0
			if kind == "basin":
				label.font = Style.font("hand_bold")
				label.modulate = Style.ALERT
	label.text = _text(entry)
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.no_depth_test = true
	label.visible = false
	var share := _share(at)
	label.position = Vector3(at.x, _height(at, share), at.y)
	add_child(label)
	names.append({"label": label, "rank": int(entry["rank"]), "kind": kind, "waits": waits, "entry": entry})


## A name as it stands on the map, in the language of the interface.
func _text(entry: Dictionary) -> String:
	var text: String = entry["en"]
	if entry["kind"] == "basin":
		text = Language.text(text)
	elif Language.current() == "de":
		text = entry["de"]
	match entry["kind"]:
		"country":
			# Set wide, as the names of countries on a printed map.
			return "   ".join(Array(text.to_upper().split(" ")).map(func(word): return " ".join(word.split(""))))
		"city", "basin":
			# The dot of the town lies on its place, the name above it.
			return text + "\n•"
	return text


## The language changed in the running game.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		for n in names:
			n["label"].text = _text(n["entry"])
