extends SceneTree
## Writes the interface theme `res://assets/theme/upstream.tres` from the tokens of style.gd, or
## checks that the saved theme still matches them:
##   godot --headless --path frontend -s res://scripts/make_theme.gd            (write)
##   godot --headless --path frontend -s res://scripts/make_theme.gd -- --check (check, prints THEME OK)
## The game loads the saved theme through the project setting `gui/theme/custom`, so the editor
## shows the same look; `frontend/check.sh` runs the check.

const Style := preload("res://scripts/style.gd")
const PATH := "res://assets/theme/upstream.tres"


func _init() -> void:
	var built: Theme = Style.build_theme()
	if "--check" in OS.get_cmdline_user_args():
		var saved: Theme = load(PATH) if ResourceLoader.exists(PATH) else null
		var problem := "missing" if saved == null else _difference(built, saved)
		if problem == "":
			print("THEME OK")
			quit(0)
		else:
			printerr("THEME STALE: %s differs from style.gd (%s); run scripts/make_theme.gd" % [PATH, problem])
			quit(1)
		return
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(PATH.get_base_dir()))
	var err := ResourceSaver.save(built, PATH)
	print("theme written to %s (%s)" % [PATH, error_string(err)])
	quit(0 if err == OK else 1)


## First difference between two themes ("" when equal): every colour, constant, font size,
## font and stylebox of every type, and the type variations.
func _difference(a: Theme, b: Theme) -> String:
	if a.default_font_size != b.default_font_size or _font_path(a.default_font) != _font_path(b.default_font):
		return "default font"
	var types := {}
	for t in a.get_type_list():
		types[t] = true
	for t in b.get_type_list():
		types[t] = true
	for type in types:
		if a.get_type_variation_base(type) != b.get_type_variation_base(type):
			return "variation %s" % type
		for name in _union(a.get_color_list(type), b.get_color_list(type)):
			if not a.get_color(name, type).is_equal_approx(b.get_color(name, type)):
				return "colour %s/%s" % [type, name]
		for name in _union(a.get_constant_list(type), b.get_constant_list(type)):
			if a.get_constant(name, type) != b.get_constant(name, type):
				return "constant %s/%s" % [type, name]
		for name in _union(a.get_font_size_list(type), b.get_font_size_list(type)):
			if a.get_font_size(name, type) != b.get_font_size(name, type):
				return "font size %s/%s" % [type, name]
		for name in _union(a.get_font_list(type), b.get_font_list(type)):
			if _font_path(a.get_font(name, type)) != _font_path(b.get_font(name, type)):
				return "font %s/%s" % [type, name]
		for name in _union(a.get_stylebox_list(type), b.get_stylebox_list(type)):
			if _box(a.get_stylebox(name, type)) != _box(b.get_stylebox(name, type)):
				return "stylebox %s/%s" % [type, name]
	return ""


func _union(x: PackedStringArray, y: PackedStringArray) -> Array:
	var out := {}
	for n in x:
		out[n] = true
	for n in y:
		out[n] = true
	return out.keys()


func _font_path(f: Font) -> String:
	if f == null:
		return ""
	if f is FontVariation:
		return "variation:" + _font_path((f as FontVariation).base_font)
	return f.resource_path


## The stored properties of a stylebox as text, for comparison.
func _box(s: StyleBox) -> String:
	if s == null:
		return ""
	var script: Script = s.get_script()
	var parts := PackedStringArray([s.get_class(), script.resource_path if script != null else ""])
	for p in s.get_property_list():
		if p["usage"] & PROPERTY_USAGE_STORAGE and not p["name"] in ["resource_path", "resource_local_to_scene", "script"]:
			var v = s.get(p["name"])
			parts.append("%s=%s" % [p["name"], (v as Color).to_html() if v is Color else str(v)])
	return ";".join(parts)
