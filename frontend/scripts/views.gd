extends Node
## Map views: the selector with locked views and detail levels, the legend with the
## measured / estimated / unknown key, the inspector of a clicked unit, station markers and
## lake surfaces. Colours and uncertainty come from the Rust extension (`UpstreamSim`:
## `view_info`, `view_frame`, `view_inspect`, `stations`, `lake_surfaces`); this script is UI
## glue and holds no hydrology.
##
## Environment variables for automated runs:
##   UPSTREAM_VIEW=ID      view shown at start (terrain, rivers, snow, soil, geology,
##                         groundwater, lakes, springs, frost, quality)
##   UPSTREAM_INSPECT=N    unit shown in the inspector at start
##   UPSTREAM_INSPECT_SITE=town:N or works:N   settlement or industrial site shown in the inspector
##
## Foreign units (a country package with stretches abroad, `owners.csv`) are simulated, not
## governed: the map draws them greyed out and hatched (`foreign_units` of the terrain shader) and
## the inspector names the neighbour they belong to (`set_owners`).
## The knowledge of the player is set up by the extension (UPSTREAM_DEV_PRESET, see
## sim/upstream-godot/src/views_godot.rs).

## The unit under the mouse changed (-1: none); hud.gd shows it in the status line.
signal hover_changed(unit: int)

const PANEL_BG := Color(0.10, 0.13, 0.18, 0.84)
const TEXT := Color(0.92, 0.94, 0.97)
const DIM_TEXT := Color(0.66, 0.72, 0.80)
const LOCKED_TEXT := Color(0.55, 0.58, 0.64)
const FOREIGN_TEXT := Color(0.86, 0.80, 0.66)
const KIND_COLORS := {
	"measured": Color(0.55, 0.9, 0.6),
	"estimated": Color(0.95, 0.8, 0.45),
	"model estimate": Color(0.95, 0.8, 0.45),
	"not known": Color(0.75, 0.75, 0.78),
}

var sim
var terrain
var camera: Camera3D
var terrain_material: ShaderMaterial
var river_material: ShaderMaterial
var current := "terrain"
var selected_unit := -1
var sites  # settlements and industry (sites.gd) or null
var selected_site := {}  # {kind, index} of the clicked settlement or industrial site
## Owner of every unit: the neighbour's display name for a foreign unit, "" for the player's.
var owners := PackedStringArray()

var _ids: PackedStringArray
var _selector: VBoxContainer
var _buttons := {}
var _legend_panel: PanelContainer
var _legend_title: Label
var _legend_level: Label
var _legend_statement: Label
var _legend_body: VBoxContainer
var _inspector_title: Label
var _inspector_rows: VBoxContainer
var _inspector_source: Label
var _markers: Node3D
var _lakes: Node3D
var _press_position := Vector2.ZERO
var layout  # layout.gd
var _locked_box: VBoxContainer
var _locked_toggle: Button
var _locked_open := false
var _legend_hidden := false
var _legend_wanted := false
var _hover_position := Vector2(-1, -1)
var _hover_dirty := false
var hover_unit := -1


## Population of a town over the table years: a small line with the year of the map marked.
class Sparkline:
	extends Control

	var years: PackedInt32Array
	var values: PackedFloat64Array
	var year := 0

	func _init(p_years: PackedInt32Array, p_values: PackedFloat64Array, p_year: int) -> void:
		years = p_years
		values = p_values
		year = p_year
		custom_minimum_size = Vector2(0, 54)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func _draw() -> void:
		if years.size() < 2 or values.size() != years.size():
			return
		var font := ThemeDB.fallback_font
		var left := 110.0
		var box := Rect2(left, 4.0, maxf(size.x - left - 8.0, 20.0), size.y - 20.0)
		var low := values[0]
		var high := values[0]
		for v in values:
			low = minf(low, v)
			high = maxf(high, v)
		low = minf(low, 0.0)
		var span := maxf(high - low, 1.0)
		var t0 := float(years[0])
		var t1 := float(years[years.size() - 1])
		var at := func(t: float, v: float) -> Vector2:
			return Vector2(box.position.x + (t - t0) / (t1 - t0) * box.size.x, box.end.y - (v - low) / span * box.size.y)
		draw_string(font, Vector2(0, 14), "Population", HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Color(0.66, 0.72, 0.80))
		draw_line(Vector2(box.position.x, box.end.y), box.end, Color(0.4, 0.45, 0.52), 1.0)
		var points := PackedVector2Array()
		for i in years.size():
			points.append(at.call(float(years[i]), values[i]))
		draw_polyline(points, Color(0.55, 0.8, 0.95), 2.0, true)
		for p in points:
			draw_circle(p, 2.5, Color(0.55, 0.8, 0.95))
		var t := clampf(float(year), t0, t1)
		var x: float = box.position.x + (t - t0) / (t1 - t0) * box.size.x
		draw_line(Vector2(x, box.position.y), Vector2(x, box.end.y), Color(1.0, 0.85, 0.45), 1.5)
		var ends := [[0, HORIZONTAL_ALIGNMENT_LEFT], [years.size() - 1, HORIZONTAL_ALIGNMENT_RIGHT]]
		for e in ends:
			var i: int = e[0]
			var label := "%d: %s" % [years[i], _short(values[i])]
			var w := 120.0
			var px: float = box.position.x if i == 0 else box.end.x - w
			draw_string(font, Vector2(px, size.y - 2.0), label, e[1], w, 11, Color(0.92, 0.94, 0.97))

	func _short(v: float) -> String:
		return "%.1fk" % (v / 1000.0) if v >= 10000.0 else "%.0f" % v


## Hatched swatch of the legend key.
class Swatch:
	extends Control

	var color := Color.WHITE
	var hatch := 0.0

	func _init(p_color: Color, p_hatch: float) -> void:
		color = p_color
		hatch = p_hatch
		custom_minimum_size = Vector2(26, 14)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		clip_contents = true

	func _draw() -> void:
		draw_rect(Rect2(Vector2.ZERO, size), color)
		if hatch > 0.0:
			var dark := color * 0.55
			dark.a = 1.0
			var x := -size.y
			while x < size.x:
				draw_line(Vector2(x, size.y), Vector2(x + size.y, 0), dark, 2.0 * hatch + 0.5)
				x += 6.0


func setup(p_sim, p_terrain, p_camera: Camera3D, p_terrain_material: ShaderMaterial, p_river_material: ShaderMaterial, p_layout) -> void:
	layout = p_layout
	sim = p_sim
	terrain = p_terrain
	camera = p_camera
	terrain_material = p_terrain_material
	river_material = p_river_material
	_ids = sim.view_ids()
	var wanted := OS.get_environment("UPSTREAM_VIEW")
	if wanted != "" and wanted in _ids:
		current = wanted
	var unit_text := OS.get_environment("UPSTREAM_INSPECT")
	if unit_text != "":
		selected_unit = int(unit_text)
	_markers = Node3D.new()
	_markers.name = "StationMarkers"
	add_child(_markers)
	_lakes = Node3D.new()
	_lakes.name = "LakeSurfaces"
	add_child(_lakes)
	_build_ui()
	if selected_unit >= 0:
		layout.show_page("Inspector")
	refresh()


## Sets the owner of every unit (`UpstreamActions.unit_owners`, or the neighbour ids of
## `UpstreamSim.unit_owner_ids` without player actions): foreign units are greyed out and hatched
## on the map and named in the inspector.
func set_owners(names: PackedStringArray) -> void:
	owners = names
	var foreign := 0
	var image := Image.create(maxi(names.size(), 1), 1, false, Image.FORMAT_RF)
	for u in names.size():
		if names[u] != "":
			image.set_pixel(u, 0, Color(1, 0, 0))
			foreign += 1
	terrain_material.set_shader_parameter("foreign_units", ImageTexture.create_from_image(image))
	terrain_material.set_shader_parameter("has_foreign", foreign > 0)
	_refresh_inspector()


## Display name of the neighbour that owns `unit`, "" for the player's own units.
func owner_of(unit: int) -> String:
	return owners[unit] if unit >= 0 and unit < owners.size() else ""


## Line on a foreign unit for the inspector and the hover texts.
static func foreign_note(country: String) -> String:
	return "%s: simulated, not governed. Its water, towns and rivers run in the model, but you cannot build, legislate or spend there, and it does not count in your budget, approval or national figures." % country


func _add_owner_banner(unit: int) -> void:
	var country := owner_of(unit)
	if country == "":
		return
	var banner := _label(_inspector_rows, foreign_note(country), 12, FOREIGN_TEXT, true)
	banner.custom_minimum_size = Vector2(240, 0)


func _label(parent: Control, text: String, font_size := 13, color := TEXT, wrap := false) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(100, 0)
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


func _build_ui() -> void:
	# Map view selector: the left dock (layout.gd); locked views are folded below the others.
	_selector = layout.left_body
	# Legend: bottom centre of the map area.
	var legend: Array = layout.add_region_panel(true, 480, 0.5)
	_legend_panel = legend[0]
	var legend_box: VBoxContainer = legend[1]
	_legend_title = _label(legend_box, "", 15)
	_legend_level = _label(legend_box, "", 12, DIM_TEXT)
	_legend_statement = _label(legend_box, "", 12, DIM_TEXT, true)
	_legend_body = VBoxContainer.new()
	legend_box.add_child(_legend_body)
	# Inspector: third tab of the right dock.
	var inspector: VBoxContainer = layout.add_page("Inspector")
	_inspector_title = _label(inspector, "Inspector", 15)
	_inspector_rows = VBoxContainer.new()
	inspector.add_child(_inspector_rows)
	_inspector_source = _label(inspector, "", 13, TEXT, true)


## Updates everything that depends on the player's knowledge or the season.
func refresh() -> void:
	_refresh_selector()
	var info: Dictionary = sim.view_info(current)
	if info.is_empty() or info["locked"]:
		current = "terrain"
	_apply_frame()
	_apply_ice()
	_refresh_markers()
	_refresh_lakes()
	if sites != null:
		sites.refresh()
	_refresh_inspector()


## Connects the settlement and industry layer (sites.gd); opens the inspector on the site named
## by UPSTREAM_INSPECT_SITE.
func attach_sites(p_sites) -> void:
	sites = p_sites
	var wanted := OS.get_environment("UPSTREAM_INSPECT_SITE")
	if wanted != "" and ":" in wanted:
		var parts := wanted.split(":")
		select_site({"kind": parts[0], "index": int(parts[1])})
	else:
		sites.refresh()


func select_view(id: String) -> void:
	if id in _ids:
		current = id
		refresh()


func _pips(level: int, max_level: int) -> String:
	var text := ""
	for i in max_level:
		text += "■" if i < level else "□"
	return text


func _refresh_selector() -> void:
	for child in _selector.get_children():
		_selector.remove_child(child)
		child.queue_free()
	_buttons.clear()
	var group := ButtonGroup.new()
	var locked: Array[String] = []
	for id in _ids:
		var info: Dictionary = sim.view_info(id)
		# A view whose layer the package lacks (no towns, no glaciers, ...) is not offered.
		if info.is_empty() or (not info.get("available", true) and id != current):
			continue
		if info["locked"]:
			locked.append(id)
			continue
		_add_view_row(_selector, id, info, group)
	if locked.is_empty():
		return
	_locked_toggle = Button.new()
	_locked_toggle.flat = true
	_locked_toggle.alignment = HORIZONTAL_ALIGNMENT_LEFT
	_locked_toggle.add_theme_font_size_override("font_size", 12)
	_locked_toggle.add_theme_color_override("font_color", DIM_TEXT)
	_locked_toggle.focus_mode = Control.FOCUS_NONE
	_locked_toggle.tooltip_text = "Views that need research, stations or knowledge you do not have yet."
	_selector.add_child(_locked_toggle)
	_locked_box = VBoxContainer.new()
	_locked_box.add_theme_constant_override("separation", 3)
	_locked_box.visible = _locked_open
	_selector.add_child(_locked_box)
	var count := locked.size()
	_locked_toggle.text = "%s Locked views (%d)" % ["▾" if _locked_open else "▸", count]
	_locked_toggle.pressed.connect(func():
		_locked_open = not _locked_open
		_locked_box.visible = _locked_open
		_locked_toggle.text = "%s Locked views (%d)" % ["▾" if _locked_open else "▸", count])
	for id in locked:
		_add_view_row(_locked_box, id, sim.view_info(id), group)


func _add_view_row(parent: Control, id: String, info: Dictionary, group: ButtonGroup) -> void:
	var row := VBoxContainer.new()
	row.add_theme_constant_override("separation", 0)
	parent.add_child(row)
	var line := HBoxContainer.new()
	row.add_child(line)
	var button := Button.new()
	button.text = info["name"]
	button.toggle_mode = true
	button.button_group = group
	button.button_pressed = id == current
	button.disabled = info["locked"]
	button.alignment = HORIZONTAL_ALIGNMENT_LEFT
	button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	button.clip_text = true
	button.add_theme_font_size_override("font_size", 15)
	button.tooltip_text = _tooltip(info)
	button.pressed.connect(select_view.bind(id))
	line.add_child(button)
	var pips := _label(line, _pips(info["level"], info["max_level"]), 12, LOCKED_TEXT if info["locked"] else TEXT)
	# A fixed width keeps the view buttons aligned whatever the number of levels.
	pips.custom_minimum_size = Vector2(36, 0)
	pips.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	pips.tooltip_text = _tooltip(info)
	pips.mouse_filter = Control.MOUSE_FILTER_STOP
	if info["locked"]:
		_label(row, "  " + info["needs"], 11, LOCKED_TEXT, true)
	_buttons[id] = button


func _tooltip(info: Dictionary) -> String:
	var text: String = info["description"]
	if info["locked"]:
		return "%s\nLocked: %s" % [text, info["needs"]]
	text += "\nDetail level %d of %d: %s\n%s" % [info["level"], info["max_level"], info["level_name"], info["level_note"]]
	if info["needs"] != "":
		text += "\nNext level %s" % info["needs"]
	return text


func _apply_frame() -> void:
	var info: Dictionary = sim.view_info(current)
	var frame: Dictionary = sim.view_frame(current)
	var width: int = frame["width"]
	var height: int = frame["height"]
	var cells := Image.create_from_data(width, height, false, Image.FORMAT_RGBAF, (frame["cells"] as PackedFloat32Array).to_byte_array())
	terrain_material.set_shader_parameter("view_cells", ImageTexture.create_from_image(cells))
	var palette: PackedFloat32Array = frame["palette"]
	if palette.size() == 256 * 3:
		var image := Image.create_from_data(256, 1, false, Image.FORMAT_RGBF, palette.to_byte_array())
		terrain_material.set_shader_parameter("palette", ImageTexture.create_from_image(image))
	var legend: Dictionary = frame["legend"]
	var ramp: PackedColorArray = legend["ramp"]
	var mode := 0
	if current == "snow" and frame["level"] == 1:
		mode = 3
	elif info["categorical"]:
		mode = 2
	elif ramp.size() == 3:
		mode = 1
		terrain_material.set_shader_parameter("ramp_low", ramp[0])
		terrain_material.set_shader_parameter("ramp_mid", ramp[1])
		terrain_material.set_shader_parameter("ramp_high", ramp[2])
	terrain_material.set_shader_parameter("mode", mode)
	terrain_material.set_shader_parameter("selected_unit", selected_unit)
	_apply_rivers(frame)
	_fill_legend(info, frame, mode)


## Glacier ice of the current model state on the plain terrain (`UpstreamSim.ice_cover`): ice is
## visible from the ground, so every view draws it where it shows the terrain itself.
func _apply_ice() -> void:
	var ice: PackedFloat32Array = sim.ice_cover()
	var size := Vector2i(terrain.grid_size())
	if ice.size() != size.x * size.y or ice.is_empty():
		terrain_material.set_shader_parameter("has_ice", false)
		return
	var image := Image.create_from_data(size.x, size.y, false, Image.FORMAT_RF, ice.to_byte_array())
	terrain_material.set_shader_parameter("ice_cells", ImageTexture.create_from_image(image))
	terrain_material.set_shader_parameter("has_ice", true)


## River width and colour follow the flow only where the rivers view has values; elsewhere
## all reaches get the same neutral flow so that no true flow shows.
func _neutral_flow() -> float:
	return 3.0


func _apply_rivers(frame: Dictionary) -> void:
	var units: int = sim.unit_count()
	var flow := PackedFloat32Array()
	flow.resize(units)
	var show_values: bool = current == "rivers" and frame["level"] >= 2
	var values: PackedFloat32Array = frame["unit_value"]
	var kinds: PackedInt64Array = frame["unit_kind"]
	for u in units:
		var neutral := _neutral_flow()
		if show_values and kinds[u] >= 2 and not is_nan(values[u]):
			flow[u] = values[u]
		else:
			flow[u] = neutral
	var image := Image.create_from_data(units, 1, false, Image.FORMAT_RF, flow.to_byte_array())
	river_material.set_shader_parameter("unit_flow", ImageTexture.create_from_image(image))


## Shows or hides the legend (the build panel uses its place).
func set_legend_visible(shown: bool) -> void:
	_legend_hidden = not shown
	if _legend_panel != null:
		_legend_panel.visible = shown and _legend_wanted


func _fill_legend(info: Dictionary, frame: Dictionary, mode: int) -> void:
	var legend: Dictionary = frame["legend"]
	_legend_title.text = legend["title"]
	if info["level"] > 0:
		_legend_level.text = "Detail level %d of %d: %s" % [info["level"], info["max_level"], info["level_name"]]
	else:
		_legend_level.text = ""
	var statement: String = frame["statement"]
	if info["needs"] != "":
		statement += ("  " if statement != "" else "") + "Next level " + info["needs"] + "."
	_legend_statement.text = statement
	var history: Control = sites.history_control() if sites != null else null
	for child in _legend_body.get_children():
		_legend_body.remove_child(child)
		if child != history:
			child.queue_free()
	var ramp: PackedColorArray = legend["ramp"]
	if mode == 1 and ramp.size() == 3 and info["source"] in ["stations", "model", "static"]:
		var gradient := Gradient.new()
		gradient.colors = ramp
		gradient.offsets = PackedFloat32Array([0.0, 0.5, 1.0])
		var texture := GradientTexture1D.new()
		texture.gradient = gradient
		texture.width = 256
		var bar := TextureRect.new()
		bar.texture = texture
		bar.custom_minimum_size = Vector2(0, 12)
		bar.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		bar.stretch_mode = TextureRect.STRETCH_SCALE
		_legend_body.add_child(bar)
		var ends := HBoxContainer.new()
		_legend_body.add_child(ends)
		var low := _label(ends, legend["low"], 12)
		low.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_label(ends, legend["high"], 12)
	var classes: Array = legend["classes"]
	if mode == 2:
		var flow := HFlowContainer.new()
		flow.add_theme_constant_override("h_separation", 12)
		flow.add_theme_constant_override("v_separation", 2)
		_legend_body.add_child(flow)
		for entry in classes:
			var row := HBoxContainer.new()
			flow.add_child(row)
			row.add_child(Swatch.new(entry["color"], 0.0))
			_label(row, entry["name"], 11)
	# Key: the view's own key, else measured, estimated, unknown.
	var own_key: Array = legend.get("key", [])
	if not own_key.is_empty():
		var key := HFlowContainer.new()
		key.add_theme_constant_override("h_separation", 6)
		_legend_body.add_child(key)
		var mid: Color = ramp[1] if ramp.size() == 3 else Color(0.6, 0.65, 0.7)
		for entry in own_key:
			var hatch := float(entry["hatch"])
			key.add_child(Swatch.new(mid.lerp(Color(0.6, 0.6, 0.6), 0.6 * hatch), hatch))
			_label(key, entry["label"], 12)
	elif info["source"] in ["stations", "model", "qualitative"]:
		var key := HFlowContainer.new()
		key.add_theme_constant_override("h_separation", 6)
		_legend_body.add_child(key)
		var mid: Color = ramp[1] if ramp.size() == 3 else Color(0.6, 0.65, 0.7)
		key.add_child(Swatch.new(mid, 0.0))
		_label(key, "measured", 12)
		key.add_child(Swatch.new(mid.lerp(Color(0.6, 0.6, 0.6), 0.5), 0.8))
		_label(key, "estimated (hatching grows with the uncertainty)", 12)
		key.add_child(Swatch.new(Color(0.62, 0.64, 0.68), 1.0))
		_label(key, "unknown", 12)
	# The history control of the settlements and industry (sites.gd) in the water use view.
	if history != null and current == "water_use":
		_legend_body.add_child(history)
	_legend_wanted = info["level"] > 0 and current != "terrain"
	_legend_panel.visible = _legend_wanted and not _legend_hidden


func _refresh_markers() -> void:
	for child in _markers.get_children():
		child.queue_free()
	var shape := CylinderMesh.new()
	shape.top_radius = 0.0
	shape.bottom_radius = 0.5
	shape.height = 1.5
	for s in sim.stations():
		if s["unit"] < 0:
			continue
		var marker := MeshInstance3D.new()
		marker.mesh = shape
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.albedo_color = Color(0.85, 0.25, 0.2) if s["failed"] else Color(0.12, 0.2, 0.45)
		marker.material_override = material
		marker.position = Vector3(s["x"], s["y"] + 1.2, s["z"])
		marker.name = "Station%d" % s["id"]
		_markers.add_child(marker)


func _refresh_lakes() -> void:
	for child in _lakes.get_children():
		child.queue_free()
	for lake in sim.lake_surfaces():
		var disc := MeshInstance3D.new()
		var mesh := CylinderMesh.new()
		mesh.top_radius = lake["radius"]
		mesh.bottom_radius = lake["radius"]
		mesh.height = 0.15
		disc.mesh = mesh
		var material := StandardMaterial3D.new()
		material.albedo_color = Color(0.25, 0.5, 0.78, 0.9)
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		disc.material_override = material
		disc.position = Vector3(lake["x"], lake["y"] + 0.3, lake["z"])
		_lakes.add_child(disc)


func _refresh_inspector() -> void:
	for child in _inspector_rows.get_children():
		_inspector_rows.remove_child(child)
		child.queue_free()
	terrain_material.set_shader_parameter("selected_unit", selected_unit)
	if not selected_site.is_empty() and sites != null:
		_refresh_site_inspector()
		return
	if selected_unit < 0:
		_inspector_title.text = "Inspector"
		_label(_inspector_rows, "Click a unit, a town or a factory on the map.", 12, DIM_TEXT)
		_inspector_source.text = ""
		return
	var info: Dictionary = sim.view_inspect(current, selected_unit)
	if info.is_empty():
		return
	_inspector_title.text = "%s, unit %d" % [info["title"], selected_unit]
	if owner_of(selected_unit) != "":
		_inspector_title.text += " (%s)" % owner_of(selected_unit)
	_add_owner_banner(selected_unit)
	_add_rows(info["rows"])
	var source: String = info["source"]
	_inspector_source.text = "Source: " + source
	var tint: Color = KIND_COLORS.get(info["kind"], TEXT)
	_inspector_source.add_theme_color_override("font_color", tint)


func _add_rows(rows: Array) -> void:
	for pair in rows:
		var row := HBoxContainer.new()
		_inspector_rows.add_child(row)
		var name_label := _label(row, pair[0], 12, DIM_TEXT)
		name_label.custom_minimum_size = Vector2(110, 0)
		name_label.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		_label(row, pair[1], 12, TEXT, true)


## A settlement or an industrial site: its register data, then what the active view shows of
## the unit it belongs to (the river at the discharge point for industry), with its source and
## uncertainty, so the player sees only what the view allows.
func _refresh_site_inspector() -> void:
	var site: Dictionary = sites.describe(selected_site)
	if site["title"] == "":
		return
	_inspector_title.text = site["title"]
	_add_owner_banner(int(site["unit"]))
	_add_rows(site["rows"])
	if site.has("sparkline"):
		var line: Dictionary = site["sparkline"]
		_inspector_rows.add_child(Sparkline.new(line["years"], line["values"], line["year"]))
	var source := "Source: " + str(site["source"])
	var unit: int = site["unit"]
	var view_info: Dictionary = sim.view_info(current)
	if unit >= 0 and current != "terrain" and not view_info.is_empty() and not view_info["locked"]:
		var unit_info: Dictionary = sim.view_inspect(current, unit)
		if not unit_info.is_empty():
			var heading := _label(_inspector_rows, "%s, unit %d" % [view_info["name"], unit], 13, TEXT)
			heading.add_theme_constant_override("line_spacing", 4)
			_add_rows(unit_info["rows"])
			source += "\n%s: %s" % [view_info["name"], unit_info["source"]]
	_inspector_source.text = source
	_inspector_source.add_theme_color_override("font_color", TEXT)


## Opens the inspector on a settlement or industrial site (`{kind, index}` from sites.gd).
func select_site(hit: Dictionary) -> void:
	selected_site = hit
	if sites != null:
		sites.select(hit)
	if not hit.is_empty() and sites != null:
		selected_unit = sites.describe(hit)["unit"]
		layout.show_page("Inspector")
	terrain_material.set_shader_parameter("selected_unit", selected_unit)
	_refresh_inspector()


func select_unit(unit: int) -> void:
	selected_site = {}
	if sites != null:
		sites.select({})
	selected_unit = unit
	if unit >= 0:
		layout.show_page("Inspector")
	_refresh_inspector()


func _process(_delta: float) -> void:
	if _hover_dirty:
		_hover_dirty = false
		var unit := _pick(_hover_position) if _hover_position.x >= 0.0 else -1
		if unit != hover_unit:
			hover_unit = unit
			hover_changed.emit(unit)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion and (event as InputEventMouseMotion).button_mask == 0:
		_hover_position = (event as InputEventMouseMotion).position
		_hover_dirty = true
		return
	if camera == null or not event is InputEventMouseButton:
		return
	var button := event as InputEventMouseButton
	if button.button_index != MOUSE_BUTTON_LEFT:
		return
	if button.pressed:
		_press_position = button.position
	elif button.position.distance_to(_press_position) < 5.0:
		var ground := _ground_point(button.position)
		var hit: Dictionary = sites.pick(ground) if sites != null and ground.is_finite() else {}
		if not hit.is_empty():
			select_site(hit)
		else:
			select_unit(_pick(button.position))


## Point of the terrain surface under a screen position (marches the camera ray down);
## `Vector3(INF, INF, INF)` when the ray misses.
func _ground_point(screen: Vector2) -> Vector3:
	var origin := camera.project_ray_origin(screen)
	var direction := camera.project_ray_normal(screen)
	var t := 0.0
	var step := 0.4
	while t < 700.0:
		var p := origin + direction * t
		if p.y <= terrain_height(p.x, p.z):
			return p
		t += step
	return Vector3(INF, INF, INF)


## Unit under a screen position.
func _pick(screen: Vector2) -> int:
	var p := _ground_point(screen)
	if not p.is_finite():
		return -1
	return sim.unit_at_cell(int(floor(p.x)), int(floor(p.z)))


func terrain_height(x: float, z: float) -> float:
	return sim.ground_height(x, z)
