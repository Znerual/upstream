extends SceneTree
## Checks the game package for frontend/check.sh: it must match the checkout (the manifest of
## `sim/upstream-godot/src/package_manifest.rs`, compared as at the game start by native.gd), every
## exporter of the display step of `pipeline/build_region.py` must have written its section, and the
## files the smoke tests cannot tell apart from an intentionally smaller package must be there.
## Prints PACKAGE OK. Run:
##   godot --headless --path frontend -s res://scripts/check_package.gd
## The package is UPSTREAM_DATA or the default (data_paths.gd). UPSTREAM_PACKAGE_REQUIRE=none skips
## the completeness part (for a package that lacks components on purpose).

const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")

## Sections the manifest of a complete package has.
const EXPORTERS := ["display", "export_package", "export_demand", "export_climate", "export_landscape", "export_sites"]
## Files without which the game still starts, but with less than the full model: the smoke tests
## skip the sites without the tables, and the climate perturbation runs without the closure and the
## conservation without the two climate tables (a warning only).
const FILES := [
	"terrain.json", "borders.json", "basin.json", "forcing.f32", "params.txt", "water_use.toml",
	"climate/config.toml", "climate/patterns.csv", "climate/heavy_share.csv", "climate/land_params.csv",
	"climate/weather_generator.bin", "climate/player_emissions.csv",
	"landscape/landscape.json", "landscape/settlements.csv", "landscape/industry.csv",
]


func _init() -> void:
	quit(_run())


func _run() -> int:
	var dir := DataPaths.package_dir()
	print("package: ", dir)
	if Native.checkout_root() == "":
		printerr("PACKAGE FAIL: no checkout next to the project")
		return 1
	var failures := PackedStringArray()
	var stale := Native.package_problem(dir)
	if not stale.is_empty():
		var how := "uv " + " ".join(Native.reexport_command(dir, stale["catchment_toml"])) if stale["catchment_toml"] != "" else "pipeline/build_region.py <catchment toml> --steps display"
		failures.append("%s Re-export: %s" % [stale["message"], how])
		for problem in stale["problems"]:
			failures.append("  " + problem)
	if OS.get_environment("UPSTREAM_PACKAGE_REQUIRE") != "none":
		var checker = Native.make("UpstreamPackage")
		var recorded: PackedStringArray = checker.check(dir, Native.checkout_root())["exporters"]
		for exporter in EXPORTERS:
			if stale.is_empty() and not recorded.has(exporter):
				failures.append("the manifest has no section %s (the exporter did not run)" % exporter)
		for file in FILES:
			if not FileAccess.file_exists(dir.path_join(file)):
				failures.append("missing " + file)
		if DirAccess.get_files_at(dir.path_join("demand")).is_empty():
			failures.append("missing demand/ tables")
	if not failures.is_empty():
		printerr("PACKAGE FAIL:\n" + "\n".join(failures))
		return 1
	print("PACKAGE OK")
	return 0
