extends Node3D
## Settlements and industry on the map: procedural low-poly models from the Rust extension
## (`UpstreamSites`, `sim/upstream-godot/src/sites.rs`), always on the map as landmarks and
## emphasised in the matching views.
##
##   water use view      the towns grow and take the colour of their public water use, labelled
##                       with it; the industry is dimmed
##   quality views       the factories and wastewater plants are emphasised and coloured by the
##                       value of the view at their discharge point, with a marker on the river;
##                       the towns are dimmed
##   other views         the models as they are, only the largest towns named
##
## What the colours say follows the fog of knowledge: the value of a quality view comes from the
## frame of the view (`view_frame`), so a river that is not sampled shows the grey of an unknown
## value on the factory too. Population and water use are census and supply statistics, which a
## player knows. This script holds no model logic.
##
## Environment variables for automated runs: see views.gd (UPSTREAM_INSPECT_SITE).

const Native := preload("res://scripts/native.gd")

const QUALITY_VIEWS := ["quality", "nitrate", "bacteria", "watertemp"]
const WATER_VIEWS := ["water_use"]
const UNKNOWN_COLOR := Color(0.62, 0.64, 0.68)
const LABEL_TOWNS := 3  # towns named in the other views
const LABEL_TOWNS_WATER := 9  # and in the water use view

var sim
var terrain
var camera: Camera3D
var views
var data  # UpstreamSites

var _shader: Shader
var _towns := []  # {node, label, info, material}
var _works := []  # {node, label, info, material, marker}
var _year := -1
var _scale := 1.0
var _reference_size := 0.0
var _selected := {}  # {kind, index}


## Loads the tables of the package; false when it has no settlement or industry layer.
func setup(p_sim, p_terrain, p_camera: Camera3D, p_views, dir: String) -> bool:
	sim = p_sim
	terrain = p_terrain
	camera = p_camera
	views = p_views
	data = Native.make("UpstreamSites")
	if data == null:
		return false
	var err: String = data.load(dir)
	if err != "":
		push_error("sites: " + err)
		return false
	if data.settlement_count() + data.industry_count() == 0:
		return false
	_shader = load("res://shaders/sites.gdshader")
	name = "Sites"
	_build()
	refresh()
	return true


## Zoom (camera size) at which the buildings have their listed size.
func set_reference_zoom(size: float) -> void:
	_reference_size = size
	_scale = _zoom_scale()
	refresh()


func _zoom_scale() -> float:
	if _reference_size <= 0.0 or camera == null:
		return 1.0
	return clampf(camera.size / _reference_size, 0.55, 1.3)


## Labels keep their size on the screen: world size per pixel follows the zoom.
func _fit_labels() -> void:
	var per_px := camera.size / maxf(get_viewport().get_visible_rect().size.y, 1.0)
	for entry in _towns + _works:
		entry["label"].pixel_size = per_px * 0.55
	# Markers keep a size of about 9 px radius on the screen.
	for entry in _works:
		entry["marker"].scale = Vector3.ONE * (9.0 * per_px / 1.25)

func _make_material() -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = _shader
	return material


func _make_label(text: String, size_px := 26) -> Label3D:
	var label := Label3D.new()
	label.text = text
	label.font_size = size_px
	label.pixel_size = 0.01
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.modulate = Color(0.12, 0.15, 0.22)
	label.outline_size = 8
	label.outline_modulate = Color(1, 1, 1, 0.9)
	label.no_depth_test = true
	label.visible = false
	return label


func _build() -> void:
	for i in data.settlement_count():
		var info: Dictionary = data.settlement_info(i, 2000)
		var node := MeshInstance3D.new()
		node.name = "Town%d" % i
		var material := _make_material()
		node.material_override = material
		node.position = Vector3(info["x"], 0.0, info["z"])
		add_child(node)
		var label := _make_label(info["name"])
		add_child(label)
		_towns.append({"node": node, "label": label, "material": material})
	for i in data.industry_count():
		var info: Dictionary = data.industry_info(i, 2000)
		var node := MeshInstance3D.new()
		node.name = "Works%d" % i
		var material := _make_material()
		node.material_override = material
		node.position = Vector3(info["x"], 0.0, info["z"])
		add_child(node)
		var label := _make_label(info["name"], 24)
		add_child(label)
		var marker := _make_marker()
		add_child(marker)
		_works.append({"node": node, "label": label, "material": material, "marker": marker})


## Marker of the discharge point: a flat disc on the river and a pin above it, each with a dark
## rim so that it shows on any view colour. `set_meta("fill")` is the material to colour.
func _make_marker() -> Node3D:
	var root := Node3D.new()
	var rim := StandardMaterial3D.new()
	rim.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	rim.albedo_color = Color(0.12, 0.14, 0.2)
	rim.no_depth_test = true
	rim.render_priority = 5
	var fill := StandardMaterial3D.new()
	fill.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	fill.albedo_color = Color(1, 1, 1)
	fill.no_depth_test = true
	fill.render_priority = 6
	for part in [[1.25, 0.04, rim, 0.0, 0.0], [0.95, 0.06, fill, 0.0, 0.0]]:
		var disc := MeshInstance3D.new()
		var mesh := CylinderMesh.new()
		mesh.top_radius = part[0]
		mesh.bottom_radius = part[0]
		mesh.height = part[1]
		disc.mesh = mesh
		disc.material_override = part[2]
		root.add_child(disc)
	for part in [[0.62, 1.65, rim, 1.15], [0.45, 1.3, fill, 1.1]]:
		var pin := MeshInstance3D.new()
		var mesh := CylinderMesh.new()
		mesh.top_radius = 0.0
		mesh.bottom_radius = part[0]
		mesh.height = part[1]
		pin.mesh = mesh
		pin.material_override = part[2]
		pin.rotation_degrees = Vector3(180, 0, 0)
		pin.position = Vector3(0, part[3], 0)
		root.add_child(pin)
	root.visible = false
	root.set_meta("material", fill)
	return root


func current_year() -> int:
	return int(sim.current_year())


func _process(_delta: float) -> void:
	if camera == null or _reference_size <= 0.0:
		return
	var wanted := _zoom_scale()
	if absf(wanted / _scale - 1.0) > 0.12:
		_scale = wanted
		refresh()
	_fit_labels()


## The ramp colour of a view at a normalised value, desaturated by the uncertainty amount.
func _ramp_color(ramp: PackedColorArray, value: float, amount: float) -> Color:
	var x := clampf(value, 0.0, 1.0)
	var c: Color = ramp[0].lerp(ramp[1], x * 2.0) if x < 0.5 else ramp[1].lerp(ramp[2], x * 2.0 - 1.0)
	var grey := c.get_luminance()
	return c.lerp(Color(grey, grey, grey), 0.85 * clampf(amount, 0.0, 1.0))


## Updates models, colours and labels for the year, the zoom and the active view.
func refresh() -> void:
	if data == null:
		return
	var year := current_year()
	var view: String = views.current if views != null else "terrain"
	var water := view in WATER_VIEWS
	var quality := view in QUALITY_VIEWS
	var frame := {}
	var ramp := PackedColorArray()
	var range_low := 1.0
	var range_high := 1000.0
	var log_scale := true
	if water or quality:
		frame = sim.view_frame(view)
		if not frame.is_empty():
			ramp = frame["legend"]["ramp"]
		var info: Dictionary = sim.view_info(view)
		range_low = float(info.get("range_low", 1.0))
		range_high = float(info.get("range_high", 1000.0))
		log_scale = bool(info.get("log_scale", false))
	var town_size := _scale * (1.3 if water else 1.0)
	var works_size := _scale * (1.3 if quality else 1.0)
	var named := 0
	for i in _towns.size():
		var entry: Dictionary = _towns[i]
		var info: Dictionary = data.settlement_info(i, year)
		entry["info"] = info
		# The mesh depends only on the year (the population) and the size: rebuilt only then.
		var key := Vector2(year, snappedf(town_size, 0.01))
		if entry.get("key") != key:
			entry["key"] = key
			entry["node"].mesh = data.settlement_mesh(i, year, town_size)
		var material: ShaderMaterial = entry["material"]
		material.set_shader_parameter("dim", 0.6 if quality else 0.0)
		material.set_shader_parameter("glow", 0.0)
		var label: Label3D = entry["label"]
		var accent := false
		if water and ramp.size() == 3:
			var demand := float(info["demand_m3d"])
			var t := (demand - range_low) / (range_high - range_low)
			if log_scale:
				t = log(maxf(demand, range_low) / range_low) / log(range_high / range_low)
			var c := _ramp_color(ramp, t, 0.0)
			material.set_shader_parameter("accent_color", c)
			accent = true
			label.text = "%s\n%.0f m3/d" % [info["name"], info["demand_m3d"]]
			label.visible = i < LABEL_TOWNS_WATER
		else:
			label.text = info["name"]
			# The largest towns keep their name in the other views (settlements are sorted).
			label.visible = not quality and named < LABEL_TOWNS and info["population"] >= 100.0
			named += 1
		material.set_shader_parameter("accent_amount", 1.0 if accent else 0.0)
		label.position = Vector3(info["x"], info["y"] + 3.2 * town_size + 1.0, info["z"])
		entry["node"].visible = info["population"] >= 1.0
	for i in _works.size():
		var entry: Dictionary = _works[i]
		var info: Dictionary = data.industry_info(i, year)
		entry["info"] = info
		var active: bool = info["active"]
		entry["node"].visible = active
		var key := snappedf(works_size, 0.01)
		if entry.get("key") != key:
			entry["key"] = key
			entry["node"].mesh = data.industry_mesh(i, works_size)
		var material: ShaderMaterial = entry["material"]
		material.set_shader_parameter("dim", 0.6 if water else 0.0)
		var marker: Node3D = entry["marker"]
		var label: Label3D = entry["label"]
		var accent := false
		marker.visible = false
		label.visible = false
		if quality and active and not frame.is_empty():
			var colour := UNKNOWN_COLOR
			var unit_x: float = info["x"]
			var unit_z: float = info["z"]
			if info["has_outflow"]:
				unit_x = info["out_x"]
				unit_z = info["out_z"]
			var cells: PackedFloat32Array = frame["cells"]
			var kind := 0
			var k := (int(unit_z) * int(frame["width"]) + int(unit_x)) * 4
			if k >= 0 and k + 3 < cells.size() and cells[k + 3] > 0.5:
				kind = int(cells[k + 2] + 0.5)
				if kind >= 2 and ramp.size() == 3:
					colour = _ramp_color(ramp, cells[k], cells[k + 1])
			material.set_shader_parameter("accent_color", colour)
			accent = true
			label.text = info["name"]
			label.visible = true
			if info["has_outflow"]:
				marker.position = Vector3(info["out_x"], info["out_y"] + 0.5, info["out_z"])
				var m: StandardMaterial3D = marker.get_meta("material")
				m.albedo_color = colour
				marker.visible = true
				if OS.get_environment("UPSTREAM_DEBUG_SITES") != "":
					print("marker ", info["name"], " ", marker.position, " ", colour, " kind ", kind, " cell ", k)
		material.set_shader_parameter("accent_amount", 1.0 if accent else 0.0)
		label.position = Vector3(info["x"], info["y"] + 3.0 * works_size + 1.0, info["z"])
	_apply_selection()


func select(hit: Dictionary) -> void:
	_selected = hit
	_apply_selection()


func _apply_selection() -> void:
	for i in _towns.size():
		var on: bool = _selected.get("kind", "") == "town" and _selected.get("index", -1) == i
		_towns[i]["material"].set_shader_parameter("glow", 0.22 if on else 0.0)
	for i in _works.size():
		var on: bool = _selected.get("kind", "") == "works" and _selected.get("index", -1) == i
		_works[i]["material"].set_shader_parameter("glow", 0.22 if on else 0.0)


## The site under a ground point (world x, z), or an empty dictionary: `{kind, index}`.
func pick(ground: Vector3) -> Dictionary:
	var best := {}
	var best_d := 1e9
	for i in _towns.size():
		var info: Dictionary = _towns[i].get("info", {})
		if info.is_empty() or not _towns[i]["node"].visible:
			continue
		var d := Vector2(info["x"] - ground.x, info["z"] - ground.z).length()
		var reach := 1.3 + 0.5 * minf(float(info["radius"]), 6.0)
		if d < reach and d < best_d:
			best = {"kind": "town", "index": i}
			best_d = d
	for i in _works.size():
		var info: Dictionary = _works[i].get("info", {})
		if info.is_empty() or not _works[i]["node"].visible:
			continue
		var d := Vector2(info["x"] - ground.x, info["z"] - ground.z).length()
		if d < 1.6 and d < best_d:
			best = {"kind": "works", "index": i}
			best_d = d
	return best


## Inspector content of a site: `{title, rows [[label, text]], unit, source}`; every value is
## census or register data, which the player knows.
func describe(hit: Dictionary) -> Dictionary:
	var year := current_year()
	var out := {"title": "", "rows": [], "unit": -1, "source": ""}
	if hit.get("kind", "") == "town":
		var info: Dictionary = data.settlement_info(hit["index"], year)
		if info.is_empty():
			return out
		out["title"] = info["name"]
		out["unit"] = info["unit"]
		out["rows"] = [
			["Kind", "settlement"],
			["Population", "%.0f people in %d" % [info["population"], year]],
			["Public water use", "%.0f m3/day (%.0f L per person and day)" % [info["demand_m3d"], info["per_head_l"]]],
			["Growth", _growth(hit["index"])],
			["Unit", str(info["unit"])],
		]
		out["source"] = "population grid scaled to the municipal censuses; supply per head of the demand tables"
	elif hit.get("kind", "") == "works":
		var info: Dictionary = data.industry_info(hit["index"], year)
		if info.is_empty():
			return out
		out["title"] = info["name"]
		var rows := []
		if info["kind"] == "plant":
			rows.append(["Kind", "wastewater treatment plant"])
			rows.append(["People served", "%.0f" % info["load"]])
		else:
			rows.append(["Kind", "industrial site"])
			rows.append(["Site area", "%.0f ha" % info["area_ha"]])
		rows.append(["Size class", "%d of 3" % info["size"]])
		if not info["active"]:
			rows.append(["Status", "not standing in %d" % year])
		if info["has_outflow"]:
			rows.append(["Discharge", "into the river of unit %d" % info["out_unit"]])
			out["unit"] = info["out_unit"]
		else:
			rows.append(["Discharge", "no river within reach"])
			out["unit"] = info["unit"]
		out["rows"] = rows
		out["source"] = "site register (%s)" % info["source"]
	return out


func _growth(index: int) -> String:
	var years: PackedInt32Array = data.years()
	if years.size() < 2:
		return "-"
	var first: Dictionary = data.settlement_info(index, years[0])
	var last: Dictionary = data.settlement_info(index, years[years.size() - 1])
	return "%.0f in %d, %.0f in %d" % [first["population"], years[0], last["population"], years[years.size() - 1]]


func count_towns() -> int:
	return _towns.size()


func count_works() -> int:
	return _works.size()
