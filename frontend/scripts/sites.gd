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
## History. The towns follow the census population and their drawn extent of the year (compact
## old towns before 1975, suburbs later); houses added since the last year rise out of the ground
## (`grow_from`, `grow_t` of `sites.gdshader`), and so does a works that opens. A closed works stands
## derelict (grey, roof gaps, no smoke) for some years, then as a brownfield, then it is gone
## (`state` of `industry_info`, sites.rs). The history control of the water use view (in the legend)
## previews the map at another year without changing the game: `preview_year`.
##
## Environment variables for automated runs: see views.gd (UPSTREAM_INSPECT_SITE);
## UPSTREAM_HOVER_SITE=town:N or works:N shows the hover label of a site; UPSTREAM_DEBUG_SITES=P
## saves the plate mask as a PNG to P; UPSTREAM_SITES_YEAR=Y previews the settlements and industry
## of year Y (the history control).

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Native := preload("res://scripts/native.gd")
const DataPaths := preload("res://scripts/data_paths.gd")

const QUALITY_VIEWS := ["quality", "nitrate", "bacteria", "watertemp"]
const WATER_VIEWS := ["water_use"]
const UNKNOWN_COLOR := Style.UNKNOWN
const LABEL_COLOR := Style.INK
const HAMLET_COLOR := Style.INK_2
const FOREIGN_LABEL_COLOR := Style.INK_3
## Greying of the models of foreign towns and works (0 to 1).
const FOREIGN_DIM := 0.7
## A foreign town is named from this many times the population of a domestic one.
const FOREIGN_NAME_FACTOR := 100.0
const PLATE_COLOR := Style.INK_2
const PLATE_STRENGTH := 0.58
## Screen pixels per font pixel of the map labels (they keep their size on the screen).
const LABEL_SCALE := 0.55
## A town is named when its population is at least this times the square of the zoom ratio
## (camera size over the default size): zooming in names smaller towns.
const NAME_FROM := 300.0
const NAME_FROM_WATER := 40.0
## Beyond this zoom ratio the names and markers of the basin give way to those of the continent.
const FAR_ZOOM := 2.6
## Hamlets are labelled only below this zoom ratio, industry outside its views below this one.
const HAMLET_ZOOM := 0.6
const WORKS_ZOOM := 0.45
## Works named at every zoom in the quality views (the largest by area and load).
const QUALITY_NAMED_WORKS := 12
## Industrial sites of one name closer than this (cells) share one label.
const CLUSTER_CELLS := 24.0
## Duration of the grow-in of new houses and works, seconds.
const GROW_SECONDS := 1.6
## The preview of the history control follows the slider after this pause, seconds.
const PREVIEW_DELAY := 0.15
const HISTORY_TEXT := Style.INK
const HISTORY_DIM := Style.INK_2

var sim
var terrain
var camera: Camera3D
var continent  # the sheet around the map (continent.gd) or null
var views
var data  # UpstreamSites

var _shader: Shader
var _towns := []  # {node, label, info, material, tag}
var _works := []  # {node, label, info, material, marker, tag}
var _extra := []  # labels of other scripts: {label, tag}
var _abroad := {}  # town index -> neighbour, for towns abroad in a domestic unit (_country)
var _abroad_found := false
var _year := -1
var _scale := 1.0
var _reference_size := 0.0
var _selected := {}  # {kind, index}
var _hovered := {}  # {kind, index}
var _hover_position := Vector2(-1, -1)
var _hover_dirty := false
var _mask_image: Image
var _mask_texture: ImageTexture
## Year shown by the history control (-1: the year of the game).
var preview_year := -1
var _grow_t := 1.0
var _animate := true
var _history_box: VBoxContainer
var _history_slider: HSlider
var _history_label: Label
var _history_note: Label
var _history_now: Button
var anchors := PackedVector3Array()  # unit -> its place on the map (nearest_place)
var _places := {}  # unit -> name of its largest main settlement (place_of)
var _places_year := -1
var _preview_wanted := -1
var _preview_wait := 0.0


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
	Language.add_place_names(range(data.settlement_count()).map(func(i): return str(data.settlement_info(i, 2000)["name"]))
		+ range(data.industry_count()).map(func(i): return str(data.industry_info(i, 2000)["name"])))
	_shader = load("res://shaders/sites.gdshader")
	name = "Sites"
	_animate = OS.get_environment("UPSTREAM_SCREENSHOT") == ""
	var wanted_year := OS.get_environment("UPSTREAM_SITES_YEAR")
	if wanted_year.is_valid_int():
		preview_year = int(wanted_year)
	_build()
	_build_history_control()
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
	_fixed_for = 0.0
	_labels_dirty = true


## The names of the continent around the map (continent.gd) join the placement, below every name of the basin.
func attach_continent(p_continent) -> void:
	continent = p_continent
	for entry in continent.names:
		add_map_label(entry["label"], continent.NAME_WEIGHT[entry["kind"]][entry["rank"]])
		entry["label"].font_size = continent.NAME_SIZE[entry["kind"]][entry["rank"]]
		_extra[-1]["continent"] = entry


## Largest zoom ratio of a name of the continent, 0 while it waits (continent.gd `names`).
func _continent_zoom(entry: Dictionary, ratio: float) -> float:
	if entry["waits"] and ratio < continent.WAIT_ZOOM[entry["kind"]]:
		return 0.0
	return continent.NAME_VIEW_KM[entry["kind"]][entry["rank"]] / maxf(_reference_size * terrain.cell_m() / 1000.0, 1e-6)


## Takes a label of another script off the placement, before that script frees it.
func remove_map_label(label: Label3D) -> void:
	_extra = _extra.filter(func(e): return e["label"] != label)
	_labels_dirty = true


## The labels keep their size on the screen without a new mesh at every zoom: the engine scales a label of fixed size by
## half the height of the view. Only the height of the window changes the factor.
func _fix_sizes() -> void:
	var height := get_viewport().get_visible_rect().size.y
	if height == _fixed_for and _towns.size() + _works.size() + _extra.size() == _fixed_count:
		return
	_fixed_for = height
	_fixed_count = _towns.size() + _works.size() + _extra.size()
	for entry in _towns + _works + _extra:
		entry["label"].fixed_size = true
		entry["label"].pixel_size = 2.0 * LABEL_SCALE / maxf(height, 1.0)


func _make_material() -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = _shader
	return material


func _make_label(text: String, size_px := 26) -> Label3D:
	var label := Label3D.new()
	label.text = Style.units(text)
	label.font_size = size_px
	label.pixel_size = 0.01
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.modulate = LABEL_COLOR
	# Hand lettering: place names in the handwriting of the headings, on a paper halo.
	label.font = Style.font("hand_bold")
	label.outline_size = 8
	label.outline_modulate = Color(Style.PAPER, 0.92)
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


## Name of the largest main settlement of `unit` in the year of the map; for a unit with only
## outlying settlements "near <name of their municipality's main settlement>"; "" when it has none.
## The inspector and the focus callout of the map name a unit by it.
func place_of(unit: int) -> String:
	var year := current_year()
	if _places_year != year:
		_places.clear()
		var most := {}
		for i in data.settlement_count():
			var info: Dictionary = data.settlement_info(i, year)
			if info.is_empty():
				continue
			var u: int = info["unit"]
			# Main settlements outrank outlying ones whatever their size.
			var weight := float(info["population"]) + (1e9 if info.get("main", false) else 0.0)
			if weight > float(most.get(u, -1.0)):
				most[u] = weight
				_places[u] = info["name"] if info.get("main", false) else "near " + str(info["name"])
		_places_year = year
	return _places.get(unit, "")


## Name of the main settlement that lies closest to `unit`, for a unit without a place of its own (newspaper); "" without
## `anchors` (the places of the units on the map, main.gd).
func nearest_place(unit: int) -> String:
	if unit < 0 or unit >= anchors.size():
		return ""
	var year := current_year()
	var at := Vector2(anchors[unit].x, anchors[unit].z)
	var best := ""
	var least := INF
	for i in data.settlement_count():
		var info: Dictionary = data.settlement_info(i, year)
		if info.is_empty() or not info.get("main", false):
			continue
		var d := at.distance_squared_to(Vector2(info["x"], info["z"]))
		if d < least:
			least = d
			best = info["name"]
	return best


## Marker of the discharge point: a flat disc on the river and a pin above it, each with a dark
## rim so that it shows on any view colour. `set_meta("fill")` is the material to colour.
func _make_marker() -> Node3D:
	var root := Node3D.new()
	var rim := StandardMaterial3D.new()
	rim.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	rim.albedo_color = Style.INK
	rim.no_depth_test = true
	rim.render_priority = 5
	rim.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	var fill := StandardMaterial3D.new()
	fill.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	fill.albedo_color = Style.PAPER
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


## Year of the map: the preview year of the history control, else the year of the game.
func current_year() -> int:
	return preview_year if preview_year > 0 else game_year()


func game_year() -> int:
	return int(sim.current_year())


var _last_size := 0.0
var _zoom_rest := 0.0
var _resize := []  # towns and works whose models wait for the size of the zoom
var _labels_dirty := true  # texts, weights or sites changed
var _view_moved := false
var _place_key := []
var _place_wait := 0.0
var _spots := {}  # square of the map (SPOT_CELLS wide): sites whose reach touches it, [x, z, reach, hit]
const SPOT_CELLS := 12.0
var _wanted := []  # labels that may show at the zoom `_wanted_ratio`; -1 after a change of the labels
var _wanted_ratio := -1.0
var _fixed_for := 0.0  # height of the window and number of labels that the size of the labels is set for
var _fixed_count := 0
## Rest of the zoom before the models change their size, s; time a frame gives to them, ms; least time between two
## placements of the labels while the map moves, s.
const ZOOM_REST := 0.12
const RESIZE_MS := 2.0
const PLACE_SECONDS := 0.12


func _process(delta: float) -> void:
	if _preview_wait > 0.0:
		_preview_wait -= delta
		if _preview_wait <= 0.0:
			_apply_preview(_preview_wanted)
	if _grow_t < 1.0:
		_grow_t = minf(_grow_t + delta / GROW_SECONDS, 1.0)
		for entry in _towns + _works:
			if entry.get("growing", false):
				entry["material"].set_shader_parameter("grow_t", _grow_t)
				if _grow_t >= 1.0:
					entry["growing"] = false
					entry["material"].set_shader_parameter("grow_from", 1e9)
	if camera == null or _reference_size <= 0.0:
		return
	var wanted := _zoom_scale()
	# The models follow the zoom once it rests, a few in every frame: all at once would stop the picture.
	_zoom_rest = _zoom_rest + delta if is_equal_approx(camera.size, _last_size) else 0.0
	if camera.size != _last_size:
		# Markers keep a size of about 9 px radius on the screen.
		var per_px := camera.size / maxf(get_viewport().get_visible_rect().size.y, 1.0)
		for entry in _works:
			entry["marker"].scale = Vector3.ONE * (9.0 * per_px / 1.25) * (1.0 if _zoom_ratio() <= FAR_ZOOM else 0.001)
	_last_size = camera.size
	if absf(wanted / _scale - 1.0) > 0.12 and _zoom_rest > ZOOM_REST:
		_scale = wanted
		_resize = _towns + _works
	_resize_some()
	if _hover_dirty:
		_hover_dirty = false
		_update_hover()
	_place_when_moved(delta)


## Size of the houses and of the works in a view at the zoom of the models.
func _town_size(view: String) -> float:
	return _scale * (1.3 if view in WATER_VIEWS else (0.8 if view in QUALITY_VIEWS else 1.0))


func _works_size(view: String) -> float:
	return maxf(_scale, 0.8) * 1.8 if view in QUALITY_VIEWS else _scale


## Rebuilds the models that wait for the size of the new zoom, for at most RESIZE_MS in a frame.
func _resize_some() -> void:
	var started := Time.get_ticks_usec()
	while not _resize.is_empty() and Time.get_ticks_usec() - started < int(RESIZE_MS * 1000.0):
		var entry: Dictionary = _resize.pop_back()
		var info: Dictionary = entry.get("info", {})
		if info.is_empty():
			continue
		var index: int = info["index"]
		var year := current_year()
		var view: String = views.current if views != null else "terrain"
		if entry.has("marker"):
			var size := _works_size(view)
			entry["key"] = _works_key(info, size)
			if entry["node"].visible:
				entry["node"].mesh = data.industry_mesh_at(index, year, size)
			entry["label"].position.y = info["y"] + 3.0 * size + 1.0
		else:
			var size := _town_size(view)
			entry["key"] = Vector2(year, snappedf(size, 0.01))
			entry["node"].mesh = data.settlement_mesh(index, year, size)
			entry["label"].position.y = info["y"] + 3.2 * size + 1.0
		_labels_dirty = true


## What the model of a works depends on: its state, its size class of the year and the zoom.
func _works_key(info: Dictionary, size: float) -> String:
	return "%s|%d|%.2f" % [info["state"], int(info["size_now"]), size]


## Places the labels again when the view or their texts have changed: at once when the map was at rest, while it moves
## only every PLACE_SECONDS (in between they move along with the map).
func _place_when_moved(delta: float) -> void:
	_place_wait -= delta
	var layout = views.layout if views != null else null
	var key := [camera.global_transform, camera.size, camera.h_offset, camera.v_offset, get_viewport().get_visible_rect().size]
	if layout != null:
		key.append(layout.free_rect())
		key.append(layout.covered_rects())
	if key != _place_key:
		if _place_key.size() < 5 or key[4] != _place_key[4]:
			_labels_dirty = true
		_place_key = key
		_view_moved = true
	if (_labels_dirty or _view_moved) and _place_wait <= 0.0:
		if _labels_dirty:
			_wanted_ratio = -1.0
		_labels_dirty = false
		_view_moved = false
		_place_wait = PLACE_SECONDS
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
		# Only the two sites change: a refresh of all the sites of a country would stop the picture.
		var before := _hovered
		_hovered = hit
		_hover_label(before, false)
		_hover_label(hit, true)
		_place_wait = minf(_place_wait, 0.04)


## Gives the label of a site its text and weight under the mouse (`on`), or those it has at rest.
func _hover_label(hit: Dictionary, on: bool) -> void:
	if hit.is_empty():
		return
	var works: bool = hit["kind"] == "works"
	var entry: Dictionary = (_works if works else _towns)[hit["index"]]
	if not entry.has("rest"):
		return
	_apply_glow(entry, hit)
	_labels_dirty = true
	var rest: Array = entry["rest"]
	var text: String = rest[0]
	var info: Dictionary = entry["info"]
	if not on or (works and not info["state"] in ["active", "derelict", "brownfield"]):
		_set_label(entry, text, rest[1], rest[2], rest[3], rest[4])
		return
	if works:
		text = info["name"]
		if not info["active"]:
			text = "%s (closed %d)" % [info["name"], info["year_to"]]
			if info["state"] == "brownfield":
				text = "Site of " + text
		if rest[4]:
			text = _foreign_text(text, _country(info))
	_set_label(entry, text, 1e9, INF, rest[3], rest[4])


## The ramp colour of a view at a normalised value, desaturated by the uncertainty amount.
func _ramp_color(ramp: PackedColorArray, value: float, amount: float) -> Color:
	var x := clampf(value, 0.0, 1.0)
	var c: Color = ramp[0].lerp(ramp[1], x * 2.0) if x < 0.5 else ramp[1].lerp(ramp[2], x * 2.0 - 1.0)
	var grey := c.get_luminance()
	return c.lerp(Color(grey, grey, grey), 0.85 * clampf(amount, 0.0, 1.0))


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
	var town_size := _town_size(view)
	var works_size := _works_size(view)
	var plates := []  # [x, z, semi-axis a, semi-axis b, angle in radians]
	var growing := false
	if not _abroad_found and views != null:
		_find_abroad(year)
		_abroad_found = true
	for i in _towns.size():
		var entry: Dictionary = _towns[i]
		var info: Dictionary = data.settlement_info(i, year)
		entry["info"] = info
		# The mesh depends only on the year (population and extent) and the size: rebuilt only
		# then. Houses added since the last year rise out of the ground.
		var key := Vector2(year, snappedf(town_size, 0.01))
		if entry.get("key") != key:
			var count: int = info["buildings"]
			var grew: bool = entry.has("key") and entry["key"].y == key.y and count > int(entry.get("count", count))
			entry["key"] = key
			entry["node"].mesh = data.settlement_mesh(i, year, town_size)
			if grew and _animate:
				entry["material"].set_shader_parameter("grow_from", float(entry["count"]))
				entry["material"].set_shader_parameter("grow_t", 0.0)
				entry["growing"] = true
				growing = true
			entry["count"] = count
		var material: ShaderMaterial = entry["material"]
		var country := _label_country(info)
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
				var extent := float(info.get("extent", 1.0))
				plates.append([info["x"], info["z"], float(info["major"]) * extent * 1.15 + margin, float(info["minor"]) * extent * 1.15 + margin, deg_to_rad(float(info["angle_deg"]))])
		elif quality:
			zoom_max = sqrt(population / (4.0 * NAME_FROM))
		if not main:
			zoom_max = minf(zoom_max, HAMLET_ZOOM)
			priority *= 0.5
		if country != "":
			# The neighbours' towns give way to the player's and are named only from a city size
			# on (about 30,000 people at the full map; smaller ones when zoomed in), so the
			# border regions of a country map do not fill with grey names.
			zoom_max = minf(zoom_max, sqrt(population / (FOREIGN_NAME_FACTOR * NAME_FROM)))
			priority *= 0.25
		if country != "":
			text = _foreign_text(text, country)
		entry["rest"] = [text, priority, zoom_max, main, country != ""]
		_set_label(entry, text, priority, zoom_max, main, country != "")
		material.set_shader_parameter("accent_amount", 1.0 if accent else 0.0)
		label.position = Vector3(info["x"], info["y"] + 3.2 * town_size + 1.0, info["z"])
		entry["node"].visible = population >= 1.0
	var clusters := _clusters(year)
	# In the quality views the largest domestic works are named at every zoom; the others only
	# when zoomed in, so a country map with hundreds of works is not covered by their names.
	var infos := []
	var ranked := []
	for i in _works.size():
		var w: Dictionary = data.industry_info(i, year)
		infos.append(w)
		if w["active"] and _country(w) == "":
			ranked.append([100.0 + float(w["area_ha"]) + float(w["load"]) / 100.0, i])
	ranked.sort_custom(func(a, b): return a[0] > b[0])
	var named_works := {}
	for r in ranked.slice(0, QUALITY_NAMED_WORKS):
		named_works[r[1]] = true
	for i in _works.size():
		var entry: Dictionary = _works[i]
		var info: Dictionary = infos[i]
		entry["info"] = info
		var active: bool = info["active"]
		var state: String = info["state"]
		var shown: bool = state in ["active", "derelict", "brownfield"]
		entry["node"].visible = shown
		# The mesh depends on the state, the size class of the year and the zoom; a works that
		# opens rises out of the ground.
		var key := _works_key(info, works_size)
		if entry.get("key") != key:
			var opened: bool = entry.has("key") and state == "active" and entry.get("state", "") in ["planned", "gone"]
			entry["key"] = key
			entry["state"] = state
			entry["node"].mesh = data.industry_mesh_at(i, year, works_size) if shown else null
			if opened and _animate:
				entry["material"].set_shader_parameter("grow_from", 0.0)
				entry["material"].set_shader_parameter("grow_t", 0.0)
				entry["growing"] = true
				growing = true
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
			zoom_max = INF if named_works.has(i) else WORKS_ZOOM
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
		if country != "":
			text = _foreign_text(text, country)
			priority *= 0.25
		entry["rest"] = [text, priority, zoom_max, true, country != ""]
		_set_label(entry, text, priority, zoom_max, true, country != "")
		material.set_shader_parameter("accent_amount", 1.0 if accent else 0.0)
		entry["label"].position = Vector3(info["x"], info["y"] + 3.0 * works_size + 1.0, info["z"])
	_apply_plates(plates, PLATE_STRENGTH if water or quality else 0.0, frame)
	_hover_label(_hovered, true)
	_apply_selection()
	if growing:
		_grow_t = 0.0
	_sync_history_control()
	_resize.clear()
	_find_spots()
	_labels_dirty = true


## History control: a year slider for the settlements and industry, shown in the legend of the
## water use view (views.gd). It previews the map at another year; the game is not changed.
func _build_history_control() -> void:
	_history_box = VBoxContainer.new()
	_history_box.name = "SitesHistory"
	_history_box.add_theme_constant_override("separation", 2)
	var head := HBoxContainer.new()
	_history_box.add_child(head)
	var title := Label.new()
	title.text = "Settlements and industry in"
	title.add_theme_font_size_override("font_size", 12)
	title.add_theme_color_override("font_color", HISTORY_DIM)
	head.add_child(title)
	_history_label = Label.new()
	_history_label.add_theme_font_size_override("font_size", 13)
	_history_label.add_theme_color_override("font_color", HISTORY_TEXT)
	head.add_child(_history_label)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(spacer)
	_history_now = Button.new()
	_history_now.text = "Back to now"
	_history_now.add_theme_font_size_override("font_size", 11)
	_history_now.focus_mode = Control.FOCUS_NONE
	_history_now.pressed.connect(func(): _apply_preview(game_year()))
	head.add_child(_history_now)
	_history_slider = HSlider.new()
	_history_slider.step = 1.0
	_history_slider.focus_mode = Control.FOCUS_NONE
	_history_slider.custom_minimum_size = Vector2(0, 16)
	_history_slider.value_changed.connect(_on_history_slider)
	_history_box.add_child(_history_slider)
	_history_note = Label.new()
	_history_note.add_theme_font_size_override("font_size", 11)
	_history_note.add_theme_color_override("font_color", HISTORY_DIM)
	_history_note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_history_box.add_child(_history_note)
	_sync_history_control()


## The control lives outside the tree while another view is shown: free it with the layer.
func _exit_tree() -> void:
	if _history_box != null and is_instance_valid(_history_box) and _history_box.get_parent() == null:
		_history_box.free()


## The control for the legend (views.gd keeps it when the legend is rebuilt).
func history_control() -> Control:
	return _history_box


func _on_history_slider(value: float) -> void:
	_preview_wanted = int(value)
	_preview_wait = PREVIEW_DELAY
	_history_label.text = Style.units(str(_preview_wanted))


## Shows the map at `year` (the year of the game ends the preview).
func _apply_preview(year: int) -> void:
	_preview_wait = 0.0
	preview_year = -1 if year == game_year() else year
	refresh()
	if views != null and not views.selected_site.is_empty():
		views._refresh_inspector()


## Range, value and note of the history control: the table years and the game year.
func _sync_history_control() -> void:
	if _history_slider == null:
		return
	var years: PackedInt32Array = data.years()
	var now := game_year()
	var low := mini(int(years[0]) if years.size() > 0 else now, now)
	var high := maxi(int(years[years.size() - 1]) if years.size() > 0 else now, now)
	var year := current_year()
	_history_slider.set_block_signals(true)
	_history_slider.min_value = low
	_history_slider.max_value = high
	_history_slider.value = clampi(year, low, high)
	_history_slider.set_block_signals(false)
	_history_label.text = Style.units(str(year))
	var previewing := preview_year > 0 and preview_year != now
	_history_now.visible = previewing
	if previewing:
		_history_note.text = Style.units("Preview of %d: towns, suburbs and works as they stood then. The game stays in %d." % [year, now])
	else:
		_history_note.text = Style.units("Drag to see how the towns and works grew and closed (%d to %d)." % [low, high])


## Text of the water use of a town for its label: total, and the share of the wells.
func _use_text(info: Dictionary) -> String:
	var total := float(info["total_m3d"])
	var share := float(info["self_share"])
	if share >= 0.05:
		return "%s m3/d, %d %% wells" % [_fmt_use(total), roundi(100.0 * share)]
	return "%s m3/d" % _fmt_use(total)


func _fmt_use(v: float) -> String:
	return "%.1f" % v if v < 9.95 else Style.grouped(v)


## Neighbour that owns the unit of a site ("" for the player's own units).
func _country(info: Dictionary) -> String:
	return views.owner_of(int(info.get("unit", -1))) if views != null else ""


## The country a town's label names: the owner of its unit, or for a town across the border
## whose unit is mostly Austrian (Malacky, Sopron on the coarse country grid; its municipality
## is a GeoNames id, not a 5-digit Austrian municipality code) the neighbour of the nearest
## foreign-owned town. The inspector keeps the owner of the unit, which governs the town.
func _label_country(info: Dictionary) -> String:
	var owner := _country(info)
	var code := str(info.get("municipality", ""))
	var austrian := code.length() > 0 and code.length() <= 5
	if owner != "":
		# An Austrian town in a unit owned by a neighbour (Illmitz by the Neusiedler See) keeps
		# its own name; the inspector says that its unit is not governed.
		return "" if austrian else owner
	if views == null or austrian:
		return ""
	return _abroad.get(int(info.get("index", -1)), "")


## The neighbour of every town that lies abroad in a domestic unit (see _country).
func _find_abroad(year: int) -> void:
	_abroad = {}
	var foreign := []  # [x, z, country]
	var lost := []
	for j in _towns.size():
		var info: Dictionary = data.settlement_info(j, year)
		var owner: String = views.owner_of(int(info.get("unit", -1)))
		if owner != "":
			foreign.append([float(info["x"]), float(info["z"]), owner])
		elif str(info.get("municipality", "")).length() > 5:
			lost.append([j, float(info["x"]), float(info["z"])])
	for t in lost:
		var best := INF
		var country := "abroad"
		for f in foreign:
			var d := Vector2(f[0] - t[1], f[1] - t[2]).length_squared()
			if d < best:
				best = d
				country = f[2]
		_abroad[t[0]] = country


## Label of a foreign site: the neighbour after the first line.
func _foreign_text(text: String, country: String) -> String:
	var lines := text.split("\n")
	# "Kempten (Allgäu)" becomes "Kempten (Allgäu, Germany)", not two parentheses in a row.
	if lines[0].ends_with(")"):
		lines[0] = lines[0].left(-1) + ", %s)" % country
	else:
		lines[0] += " (%s)" % country
	return "\n".join(lines)


func _set_label(entry: Dictionary, text: String, priority: float, zoom_max: float, main: bool, foreign := false) -> void:
	var tag: Dictionary = entry["tag"]
	tag["text"] = text
	tag["priority"] = priority
	tag["zoom_max"] = zoom_max
	var label: Label3D = entry["label"]
	label.text = Style.units(text)
	# Names are lettered by hand; a label with figures (its second line) is set in the readable face.
	label.font = Style.font("sans_semibold") if "\n" in text else Style.font("hand_bold")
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
	var key := label.text + str(label.font_size) + Language.current()
	if tag["measured"] != key:
		var font: Font = label.font if label.font != null else Style.font("hand_bold")
		tag["size"] = font.get_multiline_string_size(Language.text(label.text), HORIZONTAL_ALIGNMENT_CENTER, -1, label.font_size)
		tag["measured"] = key
	var size: Vector2 = (tag["size"] + Vector2(label.outline_size, label.outline_size)) * LABEL_SCALE
	var at := camera.unproject_position(label.global_position)
	return Rect2(at - size / 2.0, size)


## The labels that may show at a zoom, wherever they lie; the others are hidden. A pan needs only these.
func _find_wanted(ratio: float) -> void:
	_extra = _extra.filter(func(e): return is_instance_valid(e["label"]))
	_fix_sizes()
	_wanted.clear()
	var far := ratio > FAR_ZOOM
	for entry in _towns + _works + _extra:
		var tag: Dictionary = entry["tag"]
		var node = entry.get("node")
		var wanted: bool = tag["text"] != "" and (node == null or node.visible)
		if entry.has("continent"):
			wanted = wanted and _continent_zoom(entry["continent"], ratio) >= ratio
		else:
			# From afar the basin is a spot on the continent: its own names would cover it.
			wanted = wanted and not far and tag["zoom_max"] >= ratio
		if wanted:
			_wanted.append(entry)
		else:
			entry["label"].visible = false


## Shows the wanted labels by priority; a label is hidden when it would overlap a label of
## higher priority, reach outside the free map area or lie under a panel of the interface.
func _place_labels() -> void:
	var ratio := _zoom_ratio()
	var layout = views.layout if views != null else null
	var free: Rect2 = layout.free_rect() if layout != null else get_viewport().get_visible_rect()
	if ratio != _wanted_ratio:
		_wanted_ratio = ratio
		_find_wanted(ratio)
	var candidates := []
	for entry in _wanted:
		# Most names lie outside the view: no need to sort and measure them.
		if free.has_point(camera.unproject_position(entry["label"].global_position)):
			candidates.append(entry)
		else:
			entry["label"].visible = false
	candidates.sort_custom(func(a, b): return a["tag"]["priority"] > b["tag"]["priority"])
	var covered: Array = layout.covered_rects() if layout != null and layout.has_method("covered_rects") else []
	var placed: Array[Rect2] = []
	for entry in candidates:
		var label: Label3D = entry["label"]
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
		_apply_glow(_towns[i], {"kind": "town", "index": i})
	for i in _works.size():
		_apply_glow(_works[i], {"kind": "works", "index": i})


## Light of a site: the selected one most, the one under the mouse less.
func _apply_glow(entry: Dictionary, hit: Dictionary) -> void:
	entry["material"].set_shader_parameter("glow", 0.22 if _selected == hit else (0.12 if _hovered == hit else 0.0))


## The site under a ground point (world x, z), or an empty dictionary: `{kind, index}`.
func pick(ground: Vector3) -> Dictionary:
	var best := {}
	var best_d := 1e9
	for spot in _spots.get(Vector2i(int(floorf(ground.x / SPOT_CELLS)), int(floorf(ground.z / SPOT_CELLS))), []):
		var d := Vector2(spot[0] - ground.x, spot[1] - ground.z).length()
		if d < spot[2] and d < best_d:
			best = spot[3]
			best_d = d
	return best


## Sorts the visible sites into squares of the map, each into all squares that its reach touches: the mouse asks for the
## site under it in every frame.
func _find_spots() -> void:
	_spots.clear()
	for list in [_towns, _works]:
		for i in list.size():
			var info: Dictionary = list[i].get("info", {})
			if info.is_empty() or not list[i]["node"].visible:
				continue
			var town: bool = not list[i].has("marker")
			var reach: float = 1.3 + 0.5 * minf(float(info["radius"]), 6.0) if town else maxf(1.6, float(info.get("radius", 1.6)))
			var spot := [float(info["x"]), float(info["z"]), reach, {"kind": "town" if town else "works", "index": i}]
			for x in range(int(floorf((spot[0] - reach) / SPOT_CELLS)), int(floorf((spot[0] + reach) / SPOT_CELLS)) + 1):
				for z in range(int(floorf((spot[1] - reach) / SPOT_CELLS)), int(floorf((spot[1] + reach) / SPOT_CELLS)) + 1):
					_spots.get_or_add(Vector2i(x, z), []).append(spot)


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
		var country := _country(info)
		if country != "":
			out["title"] += ", %s" % country
		var population: float = info["population"]
		if country != "":
			# A town abroad: shown for orientation, no player data; its people come from the
			# population grid scaled to the neighbour's municipal censuses (national population
			# index for the small foreign parts), as the demand of its unit.
			out["rows"] = [
				["Kind", "town abroad" if info["main"] else "outlying settlement of %s" % info["name"]],
				["Country", country],
				["Population", "about %s people in %d (population grid scaled to the municipal censuses)" % [_thousands(population), year]],
				["Water use", "about %s m3/day (model estimate)" % _fmt_use(info["total_m3d"])],
				["Growth", _growth(hit["index"])],
				["Unit", str(info["unit"])],
			]
			out["sparkline"] = {"years": data.years(), "values": data.settlement_history(hit["index"]), "year": year}
			out["source"] = "GHS-POP population grid (European Commission JRC, CC BY 4.0) scaled to the municipal censuses of the neighbour (Bavaria: Landesamt fuer Statistik; Czechia: CZSO; both CC BY 4.0) or, in the small foreign parts, to a national population index (UN WPP 2024, CC BY 3.0 IGO); name from GeoNames (CC BY 4.0); water use per head of the unit's demand table"
			return out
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
		if float(info.get("extent", 1.0)) < 0.98:
			rows.append(["Built-up area", "%.0f %% of its largest extent in the table years (the town grows outwards)" % (100.0 * pow(float(info["extent"]), 2.0))])
		rows.append(["Unit", str(info["unit"])])
		out["rows"] = rows
		out["sparkline"] = {"years": data.years(), "values": data.settlement_history(hit["index"]), "year": year}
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
			var built := int(info["year_from"])
			if built > 0:
				match String(info["dates"]):
					"estimated":
						rows.append(["In operation", "since about %d (estimated from the national share of people connected to treatment and the plant size)" % built])
					_:
						rows.append(["In operation", "since %d (plant history)" % built])
		else:
			var sector: String = info["sector"]
			if String(info["source"]) == "ghsl-nres":
				rows.append(["Kind", "industrial or commercial estate abroad"])
			else:
				rows.append(["Kind", "industrial site" if sector == "" else "%s works" % sector])
			rows.append_array(_history_rows(info, year))
			if info["area_ha"] > 0.0:
				rows.append(["Site area", "%.0f ha" % info["area_ha"]])
			if info["has_report"]:
				var note := " (carried over from earlier reports)" if info["report_estimated"] else ""
				rows.append(["Reported releases to water", "%d%s" % [info["report_year"], note]])
				rows.append(["Nitrogen", "%s kg per year" % _thousands(info["report_n_kg"])])
				rows.append(["Phosphorus", "%s kg per year" % _thousands(info["report_p_kg"])])
				rows.append(["Oxygen demand (BOD)", "%s kg per year" % _thousands(info["report_bod_kg"])])
				rows.append(["Equal to the wastewater of", "%s people" % _thousands(info["load"])])
		rows.append(["Size class", _size_text(info)])
		match String(info["state"]):
			"planned":
				rows.append(["Status", "not yet built in %d" % year])
			"derelict":
				rows.append(["Status", "closed in %d, standing derelict in %d" % [info["year_to"], year]])
			"brownfield":
				rows.append(["Status", "closed in %d, cleared site (brownfield) in %d" % [info["year_to"], year]])
			"gone":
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
		var reference: String = info["reference"]
		if reference != "":
			out["source"] += "\nDates: " + reference.replace(" | ", "\n")
	return out


## Opening and closing years of an industrial site with the kind of their source.
func _history_rows(info: Dictionary, year: int) -> Array:
	var rows := []
	var from := int(info["year_from"])
	var to := int(info["year_to"])
	match String(info["dates"]):
		"record":
			rows.append(["Opened", "%d (company and regional histories)" % from if from > 0 else "before the records"])
			rows.append(["Closed", "%d" % to if to > 0 else "still working"])
		"survey":
			if from > 0:
				rows.append(["First mapped", "about %d (land-cover surveys 1990 to 2018; built between two surveys)" % from])
			else:
				rows.append(["First mapped", "in the first land-cover survey (1990); its earlier history is not recorded"])
			if to > 0:
				rows.append(["Last mapped", "about %d (no longer an industrial area in the next survey)" % to])
		"built":
			if from > 0:
				rows.append(["First mapped", "about %d (built-up surveys of the GHSL 1975 to 2020; built between two of them)" % from])
			if to > 0:
				rows.append(["Last mapped", "about %d (no longer a large estate in the next survey)" % to])
	if String(info["source"]) == "ghsl-nres" and from <= 0:
		rows.append(["First mapped", "in the first built-up survey (1975); its earlier history is not recorded"])
	return rows


## Size class of the year, with the steps of a works whose size changed.
func _size_text(info: Dictionary) -> String:
	var text := "%d of 3" % int(info["size_now"])
	var steps: String = info["sizes"]
	if steps.count(";") >= 1:
		var parts := []
		for step in steps.split(";"):
			var pair := step.split(":")
			if pair.size() == 2:
				parts.append("%s from %s" % [pair[1], pair[0]])
		text += " (" + ", ".join(parts) + ")"
	return text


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
