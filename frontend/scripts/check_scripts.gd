extends SceneTree
## Loads every script under res://scripts/ once, so parse errors show up in one run without
## starting each script. Used by frontend/check.sh:
##   godot --headless --path frontend -s res://scripts/check_scripts.gd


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
	print("CHECK SCRIPTS OK" if failed == 0 else "CHECK SCRIPTS: %d failed" % failed)
	quit(1 if failed > 0 else 0)
