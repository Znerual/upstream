extends Node3D
## Map scene: builds the low-poly terrain from the Rust extension, drives the season
## loop and colours the unit catchments by the selected layer; river width follows the
## outflow of each unit.
##
## Environment variables for automated runs:
##   UPSTREAM_SEASONS=N     advance N seasons before the screenshot
##   UPSTREAM_LAYER=ID      map layer of the screenshot: terrain, soil, snow, groundwater, flow, spring
##   UPSTREAM_SCREENSHOT=P  save a PNG of the viewport to P, then quit
##   UPSTREAM_TOOL=ID       open build mode with the tool (reservoir, wells, pipeline, treatment, station)
##   UPSTREAM_PICK=N        pick unit N with that tool (UPSTREAM_PICK2=M picks the pipeline target)
##   UPSTREAM_PREVIEW=1     show the preview ghost of the tool
##   UPSTREAM_ORDER=1       order the picked project (it appears in the project queue)
##   UPSTREAM_PANEL=ID      open a window: research, law, supply, budget
##   UPSTREAM_DEMAND_STRESS=F  sandbox factor on all water demands (see actions.gd)

const DataPaths := preload("res://scripts/data_paths.gd")
const Hud := preload("res://scripts/hud.gd")
const Actions := preload("res://scripts/actions.gd")
const BuildMode := preload("res://scripts/build_mode.gd")
const ActionPanels := preload("res://scripts/action_panels.gd")

## Snow water equivalent at which the snow cover whitens the terrain (63 %), mm.
const SNOW_COVER_SCALE_MM := 40.0
## Snow layer scale end, mm.
const SNOW_LAYER_MAX_MM := 300.0
## River flow layer: outflow range of the logarithmic scale, m3/s.
const FLOW_MIN_M3S := 0.1
const FLOW_MAX_M3S := 100.0
## Karst spring layer: discharge range of the logarithmic scale, m3/s.
const SPRING_MIN_M3S := 0.01
const SPRING_MAX_M3S := 10.0

## Extra layer when the player actions are loaded: delivered share of the water demand.
const SUPPLY_LAYER := {
	"id": "supply", "name": "Supply", "title": "Delivered share of the water demand of the unit",
	"ramp": [Color("c0392b"), Color("f1c40f"), Color("2e9d5b")],
}

## Map layers: colour ramps (low, middle, high) and legend titles.
const LAYERS := [
	{"id": "terrain", "name": "Terrain"},
	{
		"id": "soil", "name": "Soil moisture", "title": "Soil moisture (share of field capacity)",
		"ramp": [Color("e9d7a6"), Color("6fae8c"), Color("1c5a8c")],
	},
	{
		"id": "snow", "name": "Snow", "title": "Snow water equivalent",
		"ramp": [Color("7f9a86"), Color("bcd6ee"), Color("ffffff")],
	},
	{
		"id": "groundwater", "name": "Groundwater", "title": "Groundwater head above the drain",
		"ramp": [Color("f4eec4"), Color("3fa7a0"), Color("2a2870")],
	},
	{
		"id": "flow", "name": "River flow", "title": "River outflow of the unit (log scale)",
		"ramp": [Color("d4e8f6"), Color("5498d2"), Color("08306b")],
	},
	{
		"id": "spring", "name": "Karst springs", "title": "Karst spring discharge of the unit (log scale)",
		"ramp": [Color("f3e9d2"), Color("e08a3c"), Color("7a1f1f")],
	},
]

var sim
var terrain
var hud
var actions  # player actions (actions.gd) or null when the package has no demand tables
var build_mode
var action_panels
var layers: Array = LAYERS.duplicate()
var camera: Camera3D
var terrain_material: ShaderMaterial
var river_material: ShaderMaterial
var layer_index := 0
var _unit_data: ImageTexture
var _flow_data: ImageTexture
var map_centre := Vector3.ZERO
var _dragging := false


func _ready() -> void:
	var dir := DataPaths.package_dir()
	terrain = UpstreamTerrain.new()
	var err: String = terrain.load(dir)
	if err != "":
		push_error("terrain: " + err)
		return
	sim = UpstreamSim.new()
	actions = Actions.attach(sim, dir)
	if actions != null:
		layers.append(SUPPLY_LAYER)
	else:
		err = sim.load(dir)
		if err != "":
			push_error("simulation: " + err)
			return

	_build_environment()
	_build_map()
	_build_camera()
	hud = Hud.new()
	add_child(hud)
	hud.setup(sim, terrain, layers)
	hud.next_season_pressed.connect(_advance)
	hud.layer_selected.connect(_select_layer)
	if actions != null:
		_build_actions()
	_update_visuals()
	hud.refresh()

	var shot := OS.get_environment("UPSTREAM_SCREENSHOT")
	if shot != "":
		_screenshot_run(shot)


func _advance() -> void:
	var played: bool = actions.advance() if actions != null else sim.advance_season()
	if played:
		hud.record_season()
	_update_visuals()
	hud.refresh()
	if action_panels != null:
		action_panels.show_messages()
		action_panels.refresh()


## Build mode, action bar and panels of the player actions.
func _build_actions() -> void:
	build_mode = BuildMode.new()
	add_child(build_mode)
	build_mode.setup(actions, terrain, camera, terrain_material)
	action_panels = ActionPanels.new()
	add_child(action_panels)
	action_panels.setup(actions, build_mode)


func _select_layer(index: int) -> void:
	layer_index = index
	hud.show_layer(index)
	_update_visuals()
	hud.refresh()


## One-row float texture with one texel per unit.
func _texture_of(values: PackedFloat32Array, rows := 1) -> ImageTexture:
	var image := Image.create_from_data(values.size() / rows, rows, false, Image.FORMAT_RF, values.to_byte_array())
	return ImageTexture.create_from_image(image)


## Normalised (0 to 1) layer values per unit and the legend end labels.
func _layer_values(id: String) -> Dictionary:
	var out := PackedFloat32Array()
	var low := "0"
	var high := ""
	match id:
		"soil":
			var capacity: float = maxf(sim.field_capacity(), 1.0)
			for v in sim.unit_soil():
				out.append(clampf(v / capacity, 0.0, 1.0))
			low = "0 mm"
			high = "%.0f mm" % capacity
		"snow":
			for v in sim.unit_snow():
				out.append(clampf(v / SNOW_LAYER_MAX_MM, 0.0, 1.0))
			low = "0 mm"
			high = "%.0f mm" % SNOW_LAYER_MAX_MM
		"groundwater":
			var head: PackedFloat32Array = sim.unit_head()
			var top := 1.0
			for v in head:
				top = maxf(top, v)
			top = ceilf(top / 5.0) * 5.0
			for v in head:
				out.append(clampf(v / top, 0.0, 1.0))
			low = "0 m"
			high = "%.0f m" % top
		"flow":
			var span := log(FLOW_MAX_M3S / FLOW_MIN_M3S)
			for v in sim.unit_outflow():
				out.append(clampf(log(maxf(v, FLOW_MIN_M3S) / FLOW_MIN_M3S) / span, 0.0, 1.0))
			low = "%.1f m3/s" % FLOW_MIN_M3S
			high = "%.0f m3/s" % FLOW_MAX_M3S
		"supply":
			for v in actions.api.unit_reliability():
				out.append(clampf(v, 0.0, 1.0))
			low = "0 %"
			high = "100 %"
		"spring":
			var span := log(SPRING_MAX_M3S / SPRING_MIN_M3S)
			for v in sim.unit_spring():
				out.append(clampf(log(maxf(v, SPRING_MIN_M3S) / SPRING_MIN_M3S) / span, 0.0, 1.0))
			low = "%.2f m3/s" % SPRING_MIN_M3S
			high = "%.0f m3/s" % SPRING_MAX_M3S
	return {"values": out, "low": low, "high": high}


func _update_visuals() -> void:
	var layer: Dictionary = layers[layer_index]
	var units: int = sim.unit_count()
	var data := PackedFloat32Array()
	data.resize(units * 2)
	# Row 1: snow cover for the terrain layer.
	var snow: PackedFloat32Array = sim.unit_snow()
	for u in units:
		data[units + u] = 1.0 - exp(-maxf(snow[u], 0.0) / SNOW_COVER_SCALE_MM)
	if layer["id"] == "terrain":
		terrain_material.set_shader_parameter("layer_mode", 0)
	else:
		var layer_data := _layer_values(layer["id"])
		var values: PackedFloat32Array = layer_data["values"]
		for u in units:
			data[u] = values[u]
		var ramp: Array = layer["ramp"]
		terrain_material.set_shader_parameter("layer_mode", 1)
		terrain_material.set_shader_parameter("ramp_low", ramp[0])
		terrain_material.set_shader_parameter("ramp_mid", ramp[1])
		terrain_material.set_shader_parameter("ramp_high", ramp[2])
		hud.set_legend(layer["title"], layer_data["low"], layer_data["high"], ramp)
	if layer["id"] == "terrain":
		hud.set_legend("", "", "", [])
	_unit_data = _texture_of(data, 2)
	terrain_material.set_shader_parameter("unit_data", _unit_data)
	_flow_data = _texture_of(sim.unit_outflow())
	river_material.set_shader_parameter("unit_flow", _flow_data)


func _build_environment() -> void:
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.86, 0.90, 0.93)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.82, 0.86, 0.92)
	env.ambient_light_energy = 0.75
	var world_env := WorldEnvironment.new()
	world_env.environment = env
	add_child(world_env)

	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48.0, -125.0, 0.0)
	sun.light_energy = 0.9
	add_child(sun)


func _build_map() -> void:
	map_centre = terrain.centre_position()

	terrain_material = ShaderMaterial.new()
	terrain_material.shader = load("res://shaders/terrain.gdshader")
	var terrain_node := MeshInstance3D.new()
	terrain_node.name = "Terrain"
	terrain_node.mesh = terrain.terrain_mesh()
	terrain_node.material_override = terrain_material
	add_child(terrain_node)

	var flat_material := ShaderMaterial.new()
	flat_material.shader = load("res://shaders/flat.gdshader")
	var outline := MeshInstance3D.new()
	outline.name = "CatchmentOutline"
	outline.mesh = terrain.outline_mesh(0.22, 0.12)
	outline.material_override = flat_material
	add_child(outline)

	river_material = ShaderMaterial.new()
	river_material.shader = load("res://shaders/river.gdshader")
	var rivers := MeshInstance3D.new()
	rivers.name = "Rivers"
	rivers.mesh = terrain.river_mesh(0.3)
	rivers.material_override = river_material
	add_child(rivers)

	var marker := MeshInstance3D.new()
	marker.name = "Gauge"
	var cone := CylinderMesh.new()
	cone.top_radius = 0.0
	cone.bottom_radius = 0.9
	cone.height = 2.2
	marker.mesh = cone
	var marker_material := StandardMaterial3D.new()
	marker_material.albedo_color = Color(0.85, 0.25, 0.2)
	marker_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	marker.material_override = marker_material
	marker.position = terrain.outlet_position() + Vector3(0, 1.3, 0)
	add_child(marker)
	var label := Label3D.new()
	label.text = "Opponitz"
	label.font_size = 48
	label.pixel_size = 0.03
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.modulate = Color(0.15, 0.18, 0.24)
	label.outline_size = 8
	label.outline_modulate = Color(1, 1, 1, 0.85)
	label.no_depth_test = true
	label.position = marker.position + Vector3(0, 2.6, 0)
	add_child(label)


func _build_camera() -> void:
	camera = Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 100.0
	camera.near = 0.1
	camera.far = 600.0
	camera.rotation_degrees = Vector3(-52.0, 0.0, 0.0)
	camera.position = map_centre + Vector3(0, 0, 0) + camera.transform.basis.z * 220.0
	camera.current = true
	add_child(camera)


func _unhandled_input(event: InputEvent) -> void:
	if camera == null:
		return
	if event is InputEventMouseButton:
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP:
				camera.size = clampf(camera.size * 0.9, 15.0, 160.0)
			MOUSE_BUTTON_WHEEL_DOWN:
				camera.size = clampf(camera.size / 0.9, 15.0, 160.0)
			MOUSE_BUTTON_LEFT, MOUSE_BUTTON_MIDDLE, MOUSE_BUTTON_RIGHT:
				_dragging = event.pressed
	elif event is InputEventMouseMotion and _dragging:
		_pan(-event.relative)


## Pans the camera over the ground plane by a screen-space delta in pixels.
func _pan(delta_px: Vector2) -> void:
	var units_per_px := camera.size / get_viewport().get_visible_rect().size.y
	var right := camera.global_transform.basis.x
	var forward := Vector3(camera.global_transform.basis.z.x, 0.0, camera.global_transform.basis.z.z).normalized()
	camera.position += (right * delta_px.x + forward * delta_px.y / sin(deg_to_rad(52.0))) * units_per_px


func _process(delta: float) -> void:
	if camera == null:
		return
	var step := Vector2(
		Input.get_axis(&"ui_left", &"ui_right"), Input.get_axis(&"ui_up", &"ui_down")
	)
	if step != Vector2.ZERO:
		_pan(step * delta * 500.0)


func _screenshot_run(path: String) -> void:
	var seasons := int(OS.get_environment("UPSTREAM_SEASONS"))
	var wanted := OS.get_environment("UPSTREAM_LAYER")
	await get_tree().process_frame
	for i in seasons:
		_advance()
	for i in layers.size():
		if layers[i]["id"] == wanted:
			_select_layer(i)
	if action_panels != null:
		_screenshot_actions()
	for i in 6:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	var result := image.save_png(path)
	print("screenshot ", path, " ", image.get_size(), " result=", result)
	get_tree().quit(0 if result == OK else 1)


## Opens the build mode, a pick, the preview or a window for the screenshot, from the
## environment variables listed at the top.
func _screenshot_actions() -> void:
	var tool_id := OS.get_environment("UPSTREAM_TOOL")
	if tool_id != "":
		actions.select_tool(tool_id)
		var pick := OS.get_environment("UPSTREAM_PICK")
		if pick != "":
			actions.pick(int(pick))
			build_mode.hover_unit = int(pick)
			var pick2 := OS.get_environment("UPSTREAM_PICK2")
			if pick2 != "":
				actions.pick(int(pick2))
				build_mode.hover_unit = int(pick2)
			build_mode._update_highlight()
			action_panels._on_hover(build_mode.hover_unit)
		if OS.get_environment("UPSTREAM_PREVIEW") != "":
			action_panels.show_preview()
		if OS.get_environment("UPSTREAM_ORDER") != "":
			actions.order()
			action_panels.refresh()
	var panel := OS.get_environment("UPSTREAM_PANEL")
	if panel != "":
		action_panels.open_window(panel)
