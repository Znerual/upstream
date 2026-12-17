extends SceneTree
## Smoke test of the continent around the map (continent.gd, docs/modules/views.md "The land around the map"): the drawing
## is found for the package's reference system, the basin lies inside its box and on land, all kinds of lines and names
## are there in both languages, and the land outside the catchment dissolves from 0 at its edge to 1 at the edge of the
## grid. Prints CONTINENT OK. Run:
##   godot --headless --path frontend -s res://scripts/continent_checks.gd
## Packages: UPSTREAM_DATA or the default (data_paths.gd), plus those in UPSTREAM_BORDER_PACKAGES (as border_checks.gd).

const Continent := preload("res://scripts/continent.gd")
const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")


func _init() -> void:
	var dirs := [DataPaths.package_dir()]
	for d in OS.get_environment("UPSTREAM_BORDER_PACKAGES").split(":", false):
		if not dirs.has(d):
			dirs.append(d)
	var failures := PackedStringArray()
	for dir in dirs:
		failures.append_array(_check(dir))
	if failures.is_empty():
		print("CONTINENT OK")
		quit(0)
	else:
		printerr("CONTINENT FAIL:\n" + "\n".join(failures))
		quit(1)


func _check(dir: String) -> PackedStringArray:
	var out := PackedStringArray()
	var name := dir.get_file()
	var terrain = Native.make("UpstreamTerrain")
	var err: String = terrain.load(dir)
	if err != "":
		return PackedStringArray(["%s: terrain: %s" % [name, err]])
	var geo: Dictionary = terrain.georeference()
	var data: Dictionary = Continent.find(str(geo["crs"]))
	if data.is_empty():
		return PackedStringArray(["%s: no continent for %s in %s" % [name, geo["crs"], Continent.FOLDER]])
	for entry in data["labels"]:
		if str(entry["en"]) == "" or str(entry["de"]) == "":
			out.append("%s: a name without English or German text: %s" % [name, entry])
	var material := ShaderMaterial.new()
	material.shader = load("res://shaders/terrain_view.gdshader")
	var node = Continent.new()
	var started := Time.get_ticks_msec()
	if not node.setup(terrain, material, "Basin"):
		out.append("%s: the continent is not drawn" % name)
		node.free()
		return out
	print("%s: %s lines, %d names, built in %d ms" % [name, node.counts, node.names.size(), Time.get_ticks_msec() - started])
	var grid: Vector2i = terrain.grid_size()
	if not node.box.encloses(Rect2(Vector2.ZERO, Vector2(grid))):
		out.append("%s: the map %s is not inside the drawing %s" % [name, grid, node.box])
	for kind in ["coast", "border", "river"]:
		if int(node.counts.get(kind, 0)) == 0:
			out.append("%s: no line of the kind %s" % [name, kind])
	for kind in ["country", "sea", "city", "river"]:
		if not node.names.any(func(n): return n["kind"] == kind):
			out.append("%s: no name of the kind %s" % [name, kind])
	# The middle of the map is land on the water raster.
	var image := Image.load_from_file(data["folder"].path_join(data["name"] + "-water.png"))
	var middle: Vector2 = (Vector2(grid) / 2.0 - node.box.position) / node.box.size * Vector2(image.get_size())
	if image.get_pixelv(Vector2i(middle)).r * 255.0 >= 128.0:
		out.append("%s: the middle of the map lies in the water of the drawing" % name)
	if material.get_shader_parameter("has_sheet") != true:
		out.append("%s: the terrain shader does not know the sheet" % name)
	var fade: PackedFloat32Array = terrain.margin_fade()
	if fade.size() != (grid.x + 1) * (grid.y + 1):
		out.append("%s: %d values of the margin for %s cells" % [name, fade.size(), grid])
	else:
		var zero := 0
		for v in fade:
			zero += int(v == 0.0)
			if v < 0.0 or v > 1.0:
				out.append("%s: margin %f outside 0 to 1" % [name, v])
				break
		if zero == 0:
			out.append("%s: the catchment itself dissolves" % name)
	node.free()
	return out
