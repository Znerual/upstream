extends SceneTree
## Smoke test of the national borders on the map (docs/modules/views.md, "National borders"): the
## package has `borders.json`, the extension loads the same lines, and the map draws them: the
## distance field that `main.gd apply_borders` gives the terrain shader is zero on every border line
## (within a texel) and the shader is switched on exactly when the package has lines. A catchment map
## that no border crosses passes with no lines. Prints BORDERS OK. Run:
##   godot --headless --path frontend -s res://scripts/border_checks.gd
## Packages: UPSTREAM_DATA or the default (data_paths.gd), plus the directories in
## UPSTREAM_BORDER_PACKAGES (separated by ":"; check.sh passes every exported package).

const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")
const Main := preload("res://scripts/main.gd")


func _init() -> void:
	var dirs := [DataPaths.package_dir()]
	for d in OS.get_environment("UPSTREAM_BORDER_PACKAGES").split(":", false):
		if not dirs.has(d):
			dirs.append(d)
	var failures := PackedStringArray()
	for dir in dirs:
		failures.append_array(_check(dir))
	if failures.is_empty():
		print("BORDERS OK")
		quit(0)
	else:
		printerr("BORDERS FAIL:\n" + "\n".join(failures))
		quit(1)


func _check(dir: String) -> PackedStringArray:
	var out := PackedStringArray()
	var name := dir.get_file()
	var path := dir.path_join("borders.json")
	if not FileAccess.file_exists(path):
		out.append("%s: no borders.json in the package (re-export it)" % name)
		return out
	var data = JSON.parse_string(FileAccess.get_file_as_string(path))
	if not data is Dictionary or not data.get("lines") is Array:
		out.append("%s: borders.json cannot be read" % name)
		return out
	var terrain = Native.make("UpstreamTerrain")
	var err: String = terrain.load(dir)
	if err != "":
		out.append("%s: terrain: %s" % [name, err])
		return out
	var lines: Array = terrain.border_lines()
	if lines.size() != data["lines"].size():
		out.append("%s: the extension loaded %d border lines, the file has %d" % [name, lines.size(), data["lines"].size()])
	var material := ShaderMaterial.new()
	material.shader = load("res://shaders/terrain_view.gdshader")
	var drawn: int = Main.apply_borders(terrain, material)
	if drawn != lines.size():
		out.append("%s: %d lines drawn of %d" % [name, drawn, lines.size()])
	if bool(material.get_shader_parameter("has_borders")) != (lines.size() > 0):
		out.append("%s: the terrain shader's border switch does not match the package" % name)
	var national := 0
	if lines.size() > 0:
		var grid: Vector2i = terrain.grid_size()
		var k: int = Main.border_texels(grid)
		var field: Dictionary = terrain.border_field(k, Main.BORDER_CAP_CELLS)
		var bytes: PackedByteArray = field["data"]
		var w: int = field["width"]
		var texel := 1.0 / k
		for line in lines:
			var channel := 0 if line["kind"] == "national" else 1
			if channel == 0:
				national += 1
			for p in line["points"]:
				var i := clampi(int(p.x * k), 0, w - 1)
				var j := clampi(int(p.y * k), 0, field["height"] - 1)
				var d := bytes.decode_float(((j * w + i) * 2 + channel) * 4)
				if d > texel:
					out.append("%s: the border field is %.2f cells from a %s border point at %s" % [name, d, line["kind"], p])
					break
	print("borders: %s: %d lines (%d national), sources: %s" % [name, lines.size(), national, ", ".join(terrain.border_sources())])
	return out
