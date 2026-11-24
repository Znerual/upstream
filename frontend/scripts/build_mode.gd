extends Node3D
## Build mode on the map: unit picking under the mouse, hover highlight (green where the
## current tool can be placed, red where not), markers of projects and stations, pipeline
## lines and the lake surface of reservoirs. Placement rules come from the Rust quote; this
## script only draws.

signal hovered(unit: int)
signal clicked(unit: int)

const CLICK_SLOP_PX := 6.0
const VALID_COLOR := Color(0.25, 0.85, 0.40)
const INVALID_COLOR := Color(0.92, 0.28, 0.25)
const NEUTRAL_COLOR := Color(1.0, 0.95, 0.45)
const KIND_COLORS := {
	"reservoir": Color(0.20, 0.45, 0.85),
	"well": Color(0.55, 0.40, 0.25),
	"treatment_plant": Color(0.20, 0.65, 0.55),
	"pipeline": Color(0.85, 0.55, 0.15),
	"monitoring": Color(0.55, 0.30, 0.75),
	"station": Color(0.55, 0.30, 0.75),
	"land_use": Color(0.35, 0.70, 0.25),
	"wastewater_plant": Color(0.62, 0.45, 0.20),
	"flood_protection": Color(0.45, 0.50, 0.55),
}

var controller
var terrain
var camera: Camera3D
var terrain_material: ShaderMaterial
var anchors := PackedVector3Array()
var hover_unit := -1
var hover_valid := true
var _press_position := Vector2.ZERO
var _markers: Node3D
var _lakes: Node3D
var _lines: MeshInstance3D
var _lake_mesh: CylinderMesh


func setup(p_controller, p_terrain, p_camera: Camera3D, p_material: ShaderMaterial) -> void:
	controller = p_controller
	terrain = p_terrain
	camera = p_camera
	terrain_material = p_material
	anchors = controller.api.unit_anchors(terrain, 0.35)
	_markers = Node3D.new()
	_markers.name = "ProjectMarkers"
	add_child(_markers)
	_lakes = Node3D.new()
	_lakes.name = "Lakes"
	add_child(_lakes)
	_lines = MeshInstance3D.new()
	_lines.name = "Pipelines"
	add_child(_lines)
	controller.tool_changed.connect(_on_tool_changed)
	controller.selection_changed.connect(_update_highlight)
	refresh()


func _on_tool_changed() -> void:
	hover_unit = -1
	_update_highlight()


func _unhandled_input(event: InputEvent) -> void:
	if camera == null or controller == null:
		return
	if event is InputEventMouseMotion:
		var unit := _unit_under(event.position)
		if unit != hover_unit:
			hover_unit = unit
			_update_highlight()
			hovered.emit(unit)
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_press_position = event.position
		elif controller.tool != "" and event.position.distance_to(_press_position) <= CLICK_SLOP_PX:
			var unit := _unit_under(event.position)
			if unit >= 0:
				controller.pick(unit)
				clicked.emit(unit)


func _unit_under(screen_position: Vector2) -> int:
	var origin := camera.project_ray_origin(screen_position)
	var direction := camera.project_ray_normal(screen_position)
	var hit: Dictionary = controller.api.pick_unit(terrain, origin, direction)
	return hit["unit"]


## Sets the highlight shader parameters from the hovered and picked units.
func _update_highlight() -> void:
	if terrain_material == null:
		return
	var shown := hover_unit if controller.tool != "" else -1
	hover_valid = true
	if shown >= 0:
		if controller.tool == "pipeline" and controller.picked["from"] < 0:
			hover_valid = true  # the first click only picks the source unit
		else:
			var q: Dictionary = controller.quote(shown)
			hover_valid = q["ok"]
	terrain_material.set_shader_parameter("hover_unit", float(shown))
	terrain_material.set_shader_parameter("hover_color", VALID_COLOR if hover_valid else INVALID_COLOR)
	var chosen := -1
	if controller.tool == "pipeline":
		chosen = controller.picked["from"]
	elif controller.tool != "":
		chosen = controller.picked["unit"]
	terrain_material.set_shader_parameter("pick_unit", float(chosen))
	terrain_material.set_shader_parameter("pick_color", NEUTRAL_COLOR)


## Rebuilds markers, lakes and pipeline lines from the state in Rust (after every season and
## every order).
func refresh() -> void:
	for child in _markers.get_children():
		child.queue_free()
	for child in _lakes.get_children():
		child.queue_free()
	var per_unit := {}
	for m in controller.api.markers():
		var unit: int = m["unit"]
		var slot: int = per_unit.get(unit, 0)
		per_unit[unit] = slot + 1
		var kind: String = m["kind"]
		var color: Color = KIND_COLORS.get(kind, Color.WHITE)
		var node := MeshInstance3D.new()
		if kind == "station":
			var ball := SphereMesh.new()
			ball.radius = 0.5
			ball.height = 1.0
			node.mesh = ball
		else:
			var cube := BoxMesh.new()
			cube.size = Vector3(0.9, 0.9, 0.9)
			node.mesh = cube
		var material := StandardMaterial3D.new()
		material.albedo_color = color if not m["building"] else Color(color, 0.45)
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		if m["building"]:
			material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		node.material_override = material
		node.position = anchors[unit] + Vector3(-1.5 + 1.1 * slot, 0.9, -1.2)
		_markers.add_child(node)
	for lake in controller.api.lakes():
		var disc := MeshInstance3D.new()
		var cyl := CylinderMesh.new()
		# One world unit is one grid cell; the lake keeps at least one cell of radius so
		# that it is visible at this map scale.
		var cell_m: float = terrain.cell_m()
		var area_cells: float = lake["area_m2"] / (cell_m * cell_m)
		var radius := maxf(sqrt(area_cells / PI), 1.0)
		cyl.top_radius = radius
		cyl.bottom_radius = radius
		cyl.height = 0.12
		cyl.radial_segments = 24
		disc.mesh = cyl
		var material := StandardMaterial3D.new()
		material.albedo_color = Color(0.16, 0.42, 0.80, 0.85)
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		disc.material_override = material
		var unit: int = lake["unit"]
		disc.position = anchors[unit] + Vector3(0, 0.05, 0)
		_lakes.add_child(disc)
	var immediate := ImmediateMesh.new()
	var pipes: Array = controller.api.pipelines()
	if pipes.size() > 0:
		immediate.surface_begin(Mesh.PRIMITIVE_LINES)
		for p in pipes:
			immediate.surface_add_vertex(anchors[p["from"]] + Vector3(0, 0.6, 0))
			immediate.surface_add_vertex(anchors[p["to"]] + Vector3(0, 0.6, 0))
		immediate.surface_end()
	_lines.mesh = immediate
	var line_material := StandardMaterial3D.new()
	line_material.albedo_color = KIND_COLORS["pipeline"]
	line_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_lines.material_override = line_material
