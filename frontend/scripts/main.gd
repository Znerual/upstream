extends Node3D
## Map scene: builds the low-poly terrain from the Rust extension, drives the season
## loop and feeds the simulation state back into snow tint and river width.
##
## Environment variables for automated runs:
##   UPSTREAM_SEASONS=N     advance N seasons before the screenshot
##   UPSTREAM_SCREENSHOT=P  save a PNG of the viewport to P, then quit

const DataPaths := preload("res://scripts/data_paths.gd")
const Hud := preload("res://scripts/hud.gd")

## Seasonal mean runoff that counts as flow 1.0 (river at reference width), mm per day.
const REFERENCE_RUNOFF_MM_DAY := 2.5
const MAX_BANDS := 16

var sim
var terrain
var hud
var camera: Camera3D
var terrain_material: ShaderMaterial
var river_material: ShaderMaterial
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
	err = sim.load(dir, DataPaths.LATITUDE_DEG)
	if err != "":
		push_error("simulation: " + err)
		return

	_build_environment()
	_build_map()
	_build_camera()
	hud = Hud.new()
	add_child(hud)
	hud.setup(sim, terrain)
	hud.next_season_pressed.connect(_advance)
	_update_visuals()
	hud.refresh()

	var shot := OS.get_environment("UPSTREAM_SCREENSHOT")
	if shot != "":
		_screenshot_run(shot)


func _advance() -> void:
	if sim.advance_season():
		hud.record_season()
	_update_visuals()
	hud.refresh()


func _update_visuals() -> void:
	var snow: PackedFloat32Array = sim.band_snow()
	snow.resize(MAX_BANDS)
	terrain_material.set_shader_parameter("snow_mm", snow)
	var flow := 0.6
	if sim.has_report():
		var info: Dictionary = sim.last_season()
		flow = info["runoff"] / maxf(info["days"], 1) / REFERENCE_RUNOFF_MM_DAY
	river_material.set_shader_parameter("flow", flow)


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
	river_material.set_shader_parameter("max_area_km2", terrain.max_river_area_km2())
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
	await get_tree().process_frame
	for i in seasons:
		_advance()
	for i in 6:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	var result := image.save_png(path)
	print("screenshot ", path, " ", image.get_size(), " result=", result)
	get_tree().quit(0 if result == OK else 1)
