extends SceneTree
## Writes the licence texts of the Godot Engine and its bundled third-party components (the exported
## game contains them) to the file given after `--`; used by scripts/release.sh:
##   godot --headless --path frontend -s ../scripts/dump_godot_licenses.gd -- OUT.txt


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty():
		printerr("usage: -- OUT.txt")
		quit(2)
		return
	var text := "Godot Engine licence and third-party components bundled in the exported game\n"
	text += "(Engine.get_license_text, get_license_info and get_copyright_info of Godot %s)\n\n" % Engine.get_version_info()["string"]
	text += "=== Godot Engine ===\n\n" + Engine.get_license_text() + "\n\n"
	text += "=== Licence texts used by the components ===\n\n"
	var infos: Dictionary = Engine.get_license_info()
	for name in infos:
		text += "--- %s ---\n%s\n\n" % [name, infos[name]]
	text += "=== Copyright of the components ===\n\n"
	for part in Engine.get_copyright_info():
		text += "%s\n" % part["name"]
		for entry in part["parts"]:
			text += "  Files: %s\n" % ", ".join(entry["files"])
			text += "  Copyright: %s\n" % "; ".join(entry["copyright"])
			text += "  Licence: %s\n" % entry["license"]
		text += "\n"
	var file := FileAccess.open(args[0], FileAccess.WRITE)
	if file == null:
		printerr("cannot write ", args[0])
		quit(1)
		return
	file.store_string(text)
	file.close()
	quit(0)
