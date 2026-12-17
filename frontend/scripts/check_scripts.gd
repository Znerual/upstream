extends SceneTree
## Loads every script under res://scripts/ once, so parse errors show up in one run without
## starting each script. Used by frontend/check.sh:
##   godot --headless --path frontend -s res://scripts/check_scripts.gd
##
## The scripts call each other through untyped variables, so a member that was renamed fails only when its line
## runs. A use of `object._member` therefore has to find a declaration of `_member` in some script.


func _init() -> void:
	var failed := 0
	var files := DirAccess.get_files_at("res://scripts")
	for file in files:
		if not file.ends_with(".gd"):
			continue
		var script: Script = load("res://scripts/" + file)
		if script == null or not script.can_instantiate():
			printerr("CHECK SCRIPTS FAIL: ", file)
			failed += 1
	failed += _check_members(files)
	print("CHECK SCRIPTS OK" if failed == 0 else "CHECK SCRIPTS: %d failed" % failed)
	quit(1 if failed > 0 else 0)


## Uses of a private member (leading underscore) through another object without a declaration anywhere.
func _check_members(files: PackedStringArray) -> int:
	var declared := {}
	var declaration := RegEx.create_from_string("(?m)^\\s*(?:@\\w+(?:\\([^)]*\\))?\\s+)*(?:static )?(?:func|var|const|signal|class|enum)\\s+(_\\w+)")
	var use := RegEx.create_from_string("[\\w\\])]\\.(_[a-z]\\w*)")
	var sources := {}
	for file in files:
		if file.ends_with(".gd"):
			sources[file] = FileAccess.get_file_as_string("res://scripts/" + file)
			for m in declaration.search_all(sources[file]):
				declared[m.get_string(1)] = true
	var failed := 0
	for file in sources:
		var lines: PackedStringArray = sources[file].split("\n")
		for i in lines.size():
			if lines[i].strip_edges().begins_with("#"):
				continue
			for m in use.search_all(lines[i]):
				if not declared.has(m.get_string(1)):
					printerr("CHECK SCRIPTS FAIL: %s:%d: no script declares %s" % [file, i + 1, m.get_string(1)])
					failed += 1
	return failed
