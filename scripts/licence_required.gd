extends SceneTree
## Prints LICENCE REQUIRED when the library in frontend/bin/ loads a map only with a licence key
## (built with the feature `licence-required`), else LICENCE NOT REQUIRED. Used by scripts/release.sh.
##   godot --headless --path frontend -s ../scripts/licence_required.gd


func _initialize() -> void:
	var required: bool = ClassDB.class_exists("UpstreamLicence") and ClassDB.instantiate("UpstreamLicence").required()
	print("LICENCE REQUIRED" if required else "LICENCE NOT REQUIRED")
	quit(0)
