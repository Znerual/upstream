extends Node3D
## Settlements and industry on the map: procedural low-poly models from the Rust extension
## (`UpstreamSites`, `sim/upstream-godot/src/sites.rs`), always on the map as landmarks and
## emphasised in the matching views.
##
##   water use view      the towns grow and take the colour of their water use (public supply
##                       plus household wells), labelled with it; the industry is dimmed
##   quality views       the factories and wastewater plants are emphasised and coloured by the
##                       value of the view at their discharge point, with a marker on the river;
##                       the towns are dimmed
##   other views         the models as they are, the larger towns named
##
## Towns and works in a foreign unit (a neighbour's, `views.owner_of`) are drawn but marked as
## foreign: greyed out, with a grey label that names the neighbour.
##
## Emphasised sites stand on a dark plate: the view colour of the terrain is darkened under
## them (`site_mask` of `terrain_view.gdshader`), so pale models and roofs in the view colour
## do not melt into the fill around them.
##
## Labels. Only the main settlement of a municipality carries its name; the other settlements
## of the municipality (hamlets) get a small label when zoomed in. Industrial sites of one name
## that lie close together share one label. Every frame the labels are placed by priority
## (population, site size, the hovered site first): a label that would overlap a placed one,
## leave the free map area or lie under a panel is hidden.
##
## What the colours say follows the fog of knowledge: the value of a quality view comes from the
## frame of the view (`view_frame`), so a river that is not sampled shows the grey of an unknown
## value on the factory too. Population, connection and public supply are census and supply
## statistics, which a player knows; the household wells are an estimate. This script holds no
## model logic.
##
## Environment variables for automated runs: see views.gd (UPSTREAM_INSPECT_SITE);
## UPSTREAM_HOVER_SITE=town:N or works:N shows the hover label of a site; UPSTREAM_DEBUG_SITES=P
## saves the plate mask as a PNG to P.

const Native := preload("res://scripts/native.gd")
const DataPaths := preload("res://scripts/data_paths.gd")

const QUALITY_VIEWS := ["quality", "nitrate", "bacteria", "watertemp"]
const WATER_VIEWS := ["water_use"]
const UNKNOWN_COLOR := Color(0.62, 0.64, 0.68)
const LABEL_COLOR := Color(0.12, 0.15, 0.22)
const HAMLET_COLOR := Color(0.26, 0.30, 0.38)
const FOREIGN_LABEL_COLOR := Color(0.42, 0.43, 0.46)
## Greying of the models of foreign towns and works (0 to 1).
const FOREIGN_DIM := 0.7
const PLATE_COLOR := Color(0.13, 0.16, 0.21)
const PLATE_STRENGTH := 0.58
## Screen pixels per font pixel of the map labels (they keep their size on the screen).
const LABEL_SCALE := 0.55
## A town is named when its population is at least this times the square of the zoom ratio
## (camera size over the default size): zooming in names smaller towns.
const NAME_FROM := 300.0
const NAME_FROM_WATER := 40.0
## Hamlets are labelled only below this zoom ratio, industry outside its views below this one.
const HAMLET_ZOOM := 0.6
const WORKS_ZOOM := 0.45
## Industrial sites of one name closer than this (cells) share one label.
const CLUSTER_CELLS := 24.0

var sim
var terrain
var camera: Camera3D
var views
var data  # UpstreamSites

var _shader: Shader
var _towns := []  # {node, label, info, material, tag}
var _works := []  # {node, label, info, material, marker, tag}
var _extra := []  # labels of other scripts: {label, tag}
var _year := -1
var _scale := 1.0
var _reference_size := 0.0
var _selected := {}  # {kind, index}
var _hovered := {}  # {kind, index}
var _hover_position := Vector2(-1, -1)
var _hover_dirty := false
var _mask_image: Image
var _mask_texture: ImageTexture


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
	var hover := OS.get_environment("UPSTREAM_HOVER_SITE")
	if ":" in hover:
		var parts := hover.split(":")
		_hovered = {"kind": parts[0], "index": int(parts[1])}
	refresh()
	return true


## Zoom (camera size) at which the buildings have their listed size.
func set_reference_zoom(size: float) -> void:
	_reference_size = size
	_scale = _zoom_scale()
	refresh()


func _zoom_ratio() -> float:
	if _reference_size <= 0.0 or camera == null:
		return 1.0
	return camera.size / _reference_size


func _zoom_scale() -> float:
	return clampf(_zoom_ratio(), 0.55, 1.3)


## Puts a label of another script (the outlet gauge) under the placement of the map labels:
## it keeps its size on the screen and gives way to labels of higher priority.
func add_map_label(label: Label3D, priority: float) -> void:
	label.font_size = 22
	label.outline_size = 8
	label.render_priority = 20
	label.outline_render_priority = 19
	_extra.append({"label": label, "tag": _tag(label.text, priority, INF)})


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
	label.modulate = LABEL_COLOR
	label.outline_size = 8
	label.outline_modulate = Color(1, 1, 1, 0.9)
	label.no_depth_test = true
	# Labels lie above the markers and models that skip the depth test.
	label.render_priority = 20
	label.outline_render_priority = 19
	label.visible = false
	return label


## Placement data of a label: wanted text, priority, largest zoom ratio at which it shows.
func _tag(text: String, priority: float, zoom_max: float) -> Dictionary:
	return {"text": text, "priority": priority, "zoom_max": zoom_max, "size": Vector2.ZERO, "measured": ""}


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
		_towns.append({"node": node, "label": label, "material": material, "tag": _tag("", 0.0, 0.0)})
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
		_works.append({"node": node, "label": label, "material": material, "marker": marker, "tag": _tag("", 0.0, 0.0)})


## Marker of the discharge point: a flat disc on the river and a pin above it, each with a dark
## rim so that it shows on any view colour. `set_meta("fill")` is the material to colour.
func _make_marker() -> Node3D:
	var root := Node3D.new()
	var rim := StandardMaterial3D.new()
	rim.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	rim.albedo_color = Color(0.12, 0.14, 0.2)
	rim.no_depth_test = true
	rim.render_priority = 5
	rim.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	var fill := StandardMaterial3D.new()
	fill.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	fill.albedo_color = Color(1, 1, 1)
	fill.no_depth_test = true
	fill.render_priority = 6
	fill.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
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
	if _hover_dirty:
		_hover_dirty = false
		_update_hover()
	_place_labels()


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		var motion := event as InputEventMouseMotion
		if motion.button_mask == 0:
			_hover_position = motion.position
			_hover_dirty = true


## The site under the mouse; its label shows whatever the zoom and the other labels.
func _update_hover() -> void:
	var hit := {}
	if views != null and _hover_position.x >= 0.0:
		var ground: Vector3 = views._ground_point(_hover_position)
		if ground.is_finite():
			hit = pick(ground)
	if hit != _hovered:
		_hovered = hit
		refresh()


## The ramp colour of a view at a normalised value, desaturated by the uncertainty amount.
func _ramp_color(ramp: PackedColorArray, value: float, amount: float) -> Color:
	var x := clampf(value, 0.0, 1.0)
	var c: Color = ramp[0].lerp(ramp[1], x * 2.0) if x < 0.5 else ramp[1].lerp(ramp[2], x * 2.0 - 1.0)
	var grey := c.get_luminance()
	return c.lerp(Color(grey, grey, grey), 0.85 * clampf(amount, 0.0, 1.0))


func _hovered_is(kind: String, index: int) -> bool:
	return _hovered.get("kind", "") == kind and _hovered.get("index", -1) == index


## Updates models, colours, the plate under emphasised sites and the label texts for the
## year, the zoom and the active view.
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
	var town_size := _scale * (1.3 if water else (0.8 if quality else 1.0))
	var works_size := maxf(_scale, 0.8) * 1.8 if quality else _scale
	var plates := []  # [x, z, semi-axis a, semi-axis b, angle in radians]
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
		var country := _country(info)
		material.set_shader_parameter("dim", maxf(0.8 if quality else 0.0, FOREIGN_DIM if country != "" else 0.0))
		material.set_shader_parameter("emphasis", 1.0 if water else 0.0)
		var label: Label3D = entry["label"]
		var population: float = info["population"]
		var main: bool = info["main"]
		var accent := false
		var text: String = info["name"]
		var priority := population
		var zoom_max := sqrt(population / NAME_FROM)
		if water and ramp.size() == 3:
			var use := float(info["total_m3d"])
			var t := (use - range_low) / (range_high - range_low)
			if log_scale:
				t = log(maxf(use, range_low) / range_low) / log(range_high / range_low)
			material.set_shader_parameter("accent_color", _ramp_color(ramp, t, 0.0))
			accent = true
			text = "%s\n%s" % [info["name"], _use_text(info)] if main else "%s m3/d" % _fmt_use(info["total_m3d"])
			zoom_max = sqrt(population / NAME_FROM_WATER)
			if population >= 1.0:
				var margin := 1.5 * town_size + 0.6
				plates.append([info["x"], info["z"], float(info["major"]) * 1.15 + margin, float(info["minor"]) * 1.15 + margin, deg_to_rad(float(info["angle_deg"]))])
		elif quality:
			zoom_max = sqrt(population / (4.0 * NAME_FROM))
		if not main:
			zoom_max = minf(zoom_max, HAMLET_ZOOM)
			priority *= 0.5
		if _hovered_is("town", i):
			zoom_max = INF
			priority = 1e9
		if country != "":
			text = _foreign_text(text, country)
		_set_label(entry, text, priority, zoom_max, main, country != "")
		material.set_shader_parameter("accent_amount", 1.0 if accent else 0.0)
		label.position = Vector3(info["x"], info["y"] + 3.2 * town_size + 1.0, info["z"])
		entry["node"].visible = population >= 1.0
	var clusters := _clusters(year)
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
		var country := _country(info)
		material.set_shader_parameter("dim", maxf(0.6 if water else 0.0, FOREIGN_DIM if country != "" else 0.0))
		material.set_shader_parameter("emphasis", 1.0 if quality else 0.0)
		var marker: Node3D = entry["marker"]
		var accent := false
		marker.visible = false
		var cluster: Array = clusters.get(i, [])
		var text: String = info["name"]
		if cluster.size() > 1:
			text = "%s (%d sites)" % [info["name"], cluster.size()]
		var priority := 100.0 + float(info["area_ha"]) + float(info["load"]) / 100.0
		var zoom_max := WORKS_ZOOM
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
			priority += 1e7
			zoom_max = INF
			var r := float(info["radius"]) * works_size + 1.8
			plates.append([info["x"], info["z"], r, r, 0.0])
			if info["has_outflow"]:
				marker.position = Vector3(info["out_x"], info["out_y"] + 0.5, info["out_z"])
				var m: StandardMaterial3D = marker.get_meta("material")
				m.albedo_color = colour
				marker.visible = true
		# One label per cluster: the others show theirs only when hovered.
		if cluster.is_empty() or not active:
			zoom_max = 0.0
		if _hovered_is("works", i) and active:
			text = info["name"]
			zoom_max = INF
			priority = 1e9
		if country != "":
			text = _foreign_text(text, country)
		_set_label(entry, text, priority, zoom_max, true, country != "")
		material.set_shader_parameter("accent_amount", 1.0 if accent else 0.0)
		entry["label"].position = Vector3(info["x"], info["y"] + 3.0 * works_size + 1.0, info["z"])
	_apply_plates(plates, PLATE_STRENGTH if water or quality else 0.0, frame)
	_apply_selection()


## Text of the water use of a town for its label: total, and the share of the wells.
func _use_text(info: Dictionary) -> String:
	var total := float(info["total_m3d"])
	var share := float(info["self_share"])
	if share >= 0.05:
		return "%s m3/d, %d %% wells" % [_fmt_use(total), roundi(100.0 * share)]
	return "%s m3/d" % _fmt_use(total)


func _fmt_use(v: float) -> String:
	return "%.1f" % v if v < 9.95 else "%.0f" % v


## Neighbour that owns the unit of a site ("" for the player's own units).
func _country(info: Dictionary) -> String:
	return views.owner_of(int(info.get("unit", -1))) if views != null else ""


## Label of a foreign site: the neighbour after the first line.
func _foreign_text(text: String, country: String) -> String:
	var lines := text.split("\n")
	lines[0] += " (%s)" % country
	return "\n".join(lines)


func _set_label(entry: Dictionary, text: String, priority: float, zoom_max: float, main: bool, foreign := false) -> void:
	var tag: Dictionary = entry["tag"]
	tag["text"] = text
	tag["priority"] = priority
	tag["zoom_max"] = zoom_max
	var label: Label3D = entry["label"]
	label.text = text
	label.font_size = 26 if main else 20
	label.modulate = FOREIGN_LABEL_COLOR if foreign else (LABEL_COLOR if main else HAMLET_COLOR)


## Active industrial sites grouped by name and distance (single link, `CLUSTER_CELLS`): every
## group has one representative (the largest site), which carries the label. Returns
## {representative index: [member indices]}.
func _clusters(year: int) -> Dictionary:
	var sites := []
	for i in _works.size():
		var info: Dictionary = data.industry_info(i, year)
		if info["active"]:
			sites.append(info)
	var group := {}
	for a in sites:
		group[a["index"]] = a["index"]
	var find := func(i: int) -> int:
		while group[i] != i:
			i = group[i]
		return i
	for a in sites:
		for b in sites:
			if a["index"] < b["index"] and a["name"] == b["name"]:
				if Vector2(a["x"] - b["x"], a["z"] - b["z"]).length() <= CLUSTER_CELLS:
					group[find.call(b["index"])] = find.call(a["index"])
	var members := {}
	for a in sites:
		var root: int = find.call(a["index"])
		if not members.has(root):
			members[root] = []
		members[root].append(a)
	var out := {}
	for root in members:
		var list: Array = members[root]
		list.sort_custom(func(p, q): return p["size"] > q["size"] or (p["size"] == q["size"] and p["area_ha"] > q["area_ha"]))
		out[list[0]["index"]] = list.map(func(p): return p["index"])
	return out


## Darkens the view colour of the terrain under the emphasised sites: a mask with one texel per
## display cell (ellipses with a soft edge), read by `terrain_view.gdshader`.
func _apply_plates(plates: Array, strength: float, frame: Dictionary) -> void:
	var material: ShaderMaterial = views.terrain_material if views != null else null
	if material == null:
		return
	material.set_shader_parameter("site_plate", strength if not plates.is_empty() else 0.0)
	if plates.is_empty() or frame.is_empty():
		return
	var w := int(frame["width"])
	var h := int(frame["height"])
	var bytes := PackedByteArray()
	bytes.resize(w * h)
	for p in plates:
		var cx: float = p[0]
		var cz: float = p[1]
		var a: float = maxf(p[2], 1.0)
		var b: float = maxf(p[3], 1.0)
		var ca := cos(p[4])
		var sa := sin(p[4])
		var reach := int(ceil(maxf(a, b) * 1.2)) + 1
		for z in range(maxi(int(cz) - reach, 0), mini(int(cz) + reach + 1, h)):
			for x in range(maxi(int(cx) - reach, 0), mini(int(cx) + reach + 1, w)):
				var dx := x + 0.5 - cx
				var dz := z + 0.5 - cz
				var u := (dx * ca + dz * sa) / a
				var v := (-dx * sa + dz * ca) / b
				var q := sqrt(u * u + v * v)
				var value := clampf((1.0 - q) / 0.2, 0.0, 1.0)
				var k := z * w + x
				bytes[k] = maxi(bytes[k], int(value * 255.0))
	_mask_image = Image.create_from_data(w, h, false, Image.FORMAT_R8, bytes)
	if _mask_texture == null or _mask_texture.get_size() != Vector2(w, h):
		_mask_texture = ImageTexture.create_from_image(_mask_image)
	else:
		_mask_texture.update(_mask_image)
	material.set_shader_parameter("site_mask", _mask_texture)
	if OS.get_environment("UPSTREAM_DEBUG_SITES") != "":
		print("plates ", plates.size(), " grid ", w, "x", h, " strength ", strength)
		_mask_image.save_png(OS.get_environment("UPSTREAM_DEBUG_SITES"))
	material.set_shader_parameter("plate_color", PLATE_COLOR)


## Screen rectangle of a label: the text size at its font size times LABEL_SCALE, centred on
## the projected anchor.
func _label_rect(label: Label3D, tag: Dictionary) -> Rect2:
	if tag["measured"] != label.text + str(label.font_size):
		var font: Font = label.font if label.font != null else ThemeDB.fallback_font
		tag["size"] = font.get_multiline_string_size(label.text, HORIZONTAL_ALIGNMENT_CENTER, -1, label.font_size)
		tag["measured"] = label.text + str(label.font_size)
	var size: Vector2 = (tag["size"] + Vector2(label.outline_size, label.outline_size)) * LABEL_SCALE
	var at := camera.unproject_position(label.global_position)
	return Rect2(at - size / 2.0, size)


## Shows the wanted labels by priority; a label is hidden when it would overlap a label of
## higher priority, reach outside the free map area or lie under a panel of the interface.
func _place_labels() -> void:
	var per_px := camera.size / maxf(get_viewport().get_visible_rect().size.y, 1.0)
	var ratio := _zoom_ratio()
	var candidates := []
	for entry in _towns + _works + _extra:
		var label: Label3D = entry["label"]
		label.pixel_size = per_px * LABEL_SCALE
		var tag: Dictionary = entry["tag"]
		var node = entry.get("node")
		if tag["zoom_max"] < ratio or tag["text"] == "" or (node != null and not node.visible):
			label.visible = false
			continue
		candidates.append(entry)
	# Markers keep a size of about 9 px radius on the screen.
	for entry in _works:
		entry["marker"].scale = Vector3.ONE * (9.0 * per_px / 1.25)
	candidates.sort_custom(func(a, b): return a["tag"]["priority"] > b["tag"]["priority"])
	var layout = views.layout if views != null else null
	var free: Rect2 = layout.free_rect() if layout != null else get_viewport().get_visible_rect()
	var covered: Array = layout.covered_rects() if layout != null and layout.has_method("covered_rects") else []
	var placed: Array[Rect2] = []
	for entry in candidates:
		var label: Label3D = entry["label"]
		if camera.is_position_behind(label.global_position):
			label.visible = false
			continue
		var rect := _label_rect(label, entry["tag"])
		var ok := free.encloses(rect)
		if ok:
			for r in covered:
				if r.intersects(rect):
					ok = false
					break
		if ok:
			var padded := rect.grow(2.0)
			for r in placed:
				if r.intersects(padded):
					ok = false
					break
		label.visible = ok
		if ok:
			placed.append(rect)


func select(hit: Dictionary) -> void:
	_selected = hit
	_apply_selection()


func _apply_selection() -> void:
	for i in _towns.size():
		var glow := 0.22 if _selected.get("kind", "") == "town" and _selected.get("index", -1) == i else 0.0
		if glow == 0.0 and _hovered_is("town", i):
			glow = 0.12
		_towns[i]["material"].set_shader_parameter("glow", glow)
	for i in _works.size():
		var glow := 0.22 if _selected.get("kind", "") == "works" and _selected.get("index", -1) == i else 0.0
		if glow == 0.0 and _hovered_is("works", i):
			glow = 0.12
		_works[i]["material"].set_shader_parameter("glow", glow)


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
		if d < maxf(1.6, float(info.get("radius", 1.6))) and d < best_d:
			best = {"kind": "works", "index": i}
			best_d = d
	return best


## Inspector content of a site: `{title, rows [[label, text]], unit, source}`. Census and
## supply statistics are shown as known values, the household wells as an estimate.
func describe(hit: Dictionary) -> Dictionary:
	var year := current_year()
	var out := {"title": "", "rows": [], "unit": -1, "source": ""}
	if hit.get("kind", "") == "town":
		var info: Dictionary = data.settlement_info(hit["index"], year)
		if info.is_empty():
			return out
		out["title"] = info["name"] if info["main"] else "%s (hamlet)" % info["name"]
		out["unit"] = info["unit"]
		if _country(info) != "":
			out["title"] += ", %s" % _country(info)
		var population: float = info["population"]
		var rows := [
			["Kind", "settlement" if info["main"] else "outlying settlement of %s" % info["name"]],
			["Population", "%.0f people in %d (census)" % [population, year]],
		]
		var connected := float(info["connected_share"])
		if not is_nan(connected):
			rows.append(["Connected", "%.0f %% to the public supply (%.0f people)" % [100.0 * connected, connected * population]])
		rows.append(["Public supply", "%s m3/day, %.0f L per resident and day, with trade and network losses (supply statistics)" % [_fmt_use(info["demand_m3d"]), info["per_head_l"]]])
		if float(info["self_m3d"]) > 0.0:
			rows.append(["Household wells", "about %s +- %s m3/day (estimate: wells are not metered)" % [_fmt_use(info["self_m3d"]), _fmt_use(info["self_sigma_m3d"])]])
			rows.append(["Total water use", "about %s m3/day, %.0f %% from wells" % [_fmt_use(info["total_m3d"]), 100.0 * float(info["self_share"])]])
		else:
			rows.append(["Total water use", "%s m3/day" % _fmt_use(info["total_m3d"])])
		var household := float(info["household_l"])
		if not is_nan(household):
			rows.append(["Household use", "%.0f L per person and day (supply statistics)" % household])
		rows.append(["Growth", _growth(hit["index"])])
		rows.append(["Unit", str(info["unit"])])
		out["rows"] = rows
		out["source"] = "population grid scaled to the municipal censuses; public supply and use per head from the supply statistics; household wells estimated from the unconnected population"
	elif hit.get("kind", "") == "works":
		var info: Dictionary = data.industry_info(hit["index"], year)
		if info.is_empty():
			return out
		out["title"] = info["name"]
		if _country(info) != "":
			out["title"] += ", %s" % _country(info)
		var rows := []
		if info["kind"] == "plant":
			rows.append(["Kind", "wastewater treatment plant"])
			rows.append(["People served", "%.0f" % info["load"]])
		else:
			rows.append(["Kind", "industrial site"])
			if info["area_ha"] > 0.0:
				rows.append(["Site area", "%.0f ha" % info["area_ha"]])
			if info["has_report"]:
				var note := " (carried over from earlier reports)" if info["report_estimated"] else ""
				rows.append(["Reported releases to water", "%d%s" % [info["report_year"], note]])
				rows.append(["Nitrogen", "%s kg per year" % _thousands(info["report_n_kg"])])
				rows.append(["Phosphorus", "%s kg per year" % _thousands(info["report_p_kg"])])
				rows.append(["Oxygen demand (BOD)", "%s kg per year" % _thousands(info["report_bod_kg"])])
				rows.append(["Equal to the wastewater of", "%s people" % _thousands(info["load"])])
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
		var register: String = DataPaths.common_text("site_sources.toml", info["source"])
		out["source"] = register if register != "" else "site register (%s)" % info["source"]
	return out


## Rounded thousands-separated number for the inspector.
func _thousands(value: float) -> String:
	var n := int(round(value))
	var text := str(absi(n))
	var out := ""
	for i in text.length():
		if i > 0 and (text.length() - i) % 3 == 0:
			out += " "
		out += text[i]
	return ("-" if n < 0 else "") + out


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
