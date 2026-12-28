extends RefCounted
## Access to the Rust extension (`upstream.gdextension`, library in `frontend/bin/`).
##
## Scripts create the extension classes through `make()` instead of naming them directly, so
## that a missing or outdated library cannot turn into a script parse error. `problem()` runs
## first at start-up: in a checkout with the Rust sources it compares the fingerprint the
## library was built from (`sim/upstream-godot/build.rs`) with the sources on disk, and when
## they differ `rebuild()` runs `frontend/build.sh` and restarts the game once.
##
## `package_problem()` does the same for the game package: it compares the package's manifest
## (`sim/upstream-godot/src/package_manifest.rs`: hashes of the region tables, processed inputs and
## exporter code the package was made from) with the checkout, and `reexport()` reruns the display
## step of `pipeline/build_region.py` for the package and restarts the game once.

const CLASSES := ["UpstreamSim", "UpstreamTerrain", "UpstreamActions", "UpstreamClimate", "UpstreamSites", "UpstreamPackage", "UpstreamLanguage", "UpstreamLicence", "UpstreamFeatures"]
const CRATES := ["upstream-godot", "upstream-sim", "upstream-game", "upstream-language", "upstream-licence"]
## Set for the restarted process, so a failed rebuild does not loop.
const REBUILT_ENV := "UPSTREAM_LIBRARY_REBUILT"
## Set for the process restarted after a re-export of the package, so a failed one does not loop.
const REEXPORTED_ENV := "UPSTREAM_PACKAGE_REEXPORTED"
const STALE_MESSAGE := "The game data is older than the region tables."


## A new object of the extension class `name`, or null when the library lacks it.
static func make(name: String) -> Object:
	if not ClassDB.class_exists(name):
		return null
	return ClassDB.instantiate(name)


## Empty when the library is loaded and built from the sources in the checkout (or the
## sources are absent, as in an exported game); otherwise the reason it is not.
static func problem() -> String:
	for name in CLASSES:
		if not ClassDB.class_exists(name):
			return "The game library frontend/bin/libupstream_godot.so is missing or lacks %s." % name
	var probe = make("UpstreamSim")
	if not probe.has_method("source_fingerprint"):
		return "The game library frontend/bin/libupstream_godot.so is older than the scripts."
	var expected := source_fingerprint()
	if expected != "" and expected != probe.source_fingerprint():
		return "The game library frontend/bin/libupstream_godot.so was built from other Rust sources than the checkout."
	return ""


## Fingerprint of the Rust sources in the checkout, computed as in `build.rs`; empty when the
## sources are not next to the project.
static func source_fingerprint() -> String:
	if OS.has_feature("template"):
		return ""
	var sim_dir := ProjectSettings.globalize_path("res://").path_join("../sim").simplify_path()
	if not DirAccess.dir_exists_absolute(sim_dir):
		return ""
	var lines := PackedStringArray()
	for crate in CRATES:
		var base := sim_dir.path_join(crate)
		_add(lines, sim_dir, base.path_join("Cargo.toml"))
		_walk(lines, sim_dir, base.path_join("src"))
	lines.sort()
	return "".join(lines).sha256_text()


static func _add(lines: PackedStringArray, root: String, path: String) -> void:
	if FileAccess.file_exists(path):
		lines.append("%s:%s\n" % [path.trim_prefix(root + "/"), FileAccess.get_sha256(path)])


static func _walk(lines: PackedStringArray, root: String, dir: String) -> void:
	for file in DirAccess.get_files_at(dir):
		if file == "tests.rs" or file.ends_with("_tests.rs"):
			continue  # not in the library (build.rs)
		_add(lines, root, dir.path_join(file))
	for sub in DirAccess.get_directories_at(dir):
		_walk(lines, root, dir.path_join(sub))


## Rebuilds the library after `problem()` returned `reason`. Returns "restart" when it rebuilt
## the library and the caller should quit (the game then starts again with the new library),
## or a message for the player when it cannot.
static func rebuild(reason: String) -> String:
	var build := ProjectSettings.globalize_path("res://build.sh")
	if OS.has_feature("template") or OS.get_environment(REBUILT_ENV) == "1" or not FileAccess.file_exists(build):
		return reason + "\nRun frontend/build.sh and start the game again."
	print("upstream: %s Rebuilding with frontend/build.sh ..." % reason)
	var output := []
	var code := OS.execute("bash", [build], output, true)
	if code != 0:
		var text := "".join(output).strip_edges()
		return "%s\nfrontend/build.sh failed (exit %d):\n%s" % [reason, code, text.right(1500)]
	OS.set_environment(REBUILT_ENV, "1")
	_restart_on_exit()
	return "restart"


## Restarts with the same arguments. `get_cmdline_args` leaves out what the engine itself used, so a headless
## check would come back as a window on the desktop.
static func _restart_on_exit() -> void:
	var args := OS.get_cmdline_args()
	if DisplayServer.get_name() == "headless":
		args.insert(0, "--headless")
	OS.set_restart_on_exit(true, args)


## Repository root of the checkout, or "" when the sources are not next to the project (an
## exported game), in which case the package is not checked.
static func checkout_root() -> String:
	if OS.has_feature("template"):
		return ""
	var root := ProjectSettings.globalize_path("res://").path_join("..").simplify_path()
	if not DirAccess.dir_exists_absolute(root.path_join("regions")) or not DirAccess.dir_exists_absolute(root.path_join("pipeline")):
		return ""
	return root


## Empty when the package in `dir` matches the checkout (or there is no checkout); otherwise
## `message`, `problems` (what changed) and `catchment_toml` (the configuration to re-export from,
## relative to the root; empty when unknown).
static func package_problem(dir: String) -> Dictionary:
	var root := checkout_root()
	if root == "":
		return {}
	var checker = make("UpstreamPackage")
	var result: Dictionary = checker.check(dir, root)
	if not result["stale"]:
		return {}
	var toml: String = result["catchment_toml"]
	if toml == "":
		toml = _catchment_toml_for(root, dir)
	return {"message": STALE_MESSAGE, "problems": result["problems"], "catchment_toml": toml}


## A package without manifest: the catchment configuration whose file name is the package's folder
## name (`data/export/<catchment name>`), or "".
static func _catchment_toml_for(root: String, dir: String) -> String:
	var name := dir.simplify_path().get_file()
	var regions := root.path_join("regions")
	for region in DirAccess.get_directories_at(regions):
		var candidate := "regions".path_join(region).path_join("catchments").path_join(name + ".toml")
		if FileAccess.file_exists(root.path_join(candidate)):
			return candidate
	return ""


## The script that builds a package: catchments have their configuration in a folder `catchments`, the country maps
## (`regions/<region>/country*.toml`) have their own script.
static func _build_script(catchment_toml: String) -> String:
	return "pipeline/build_region.py" if catchment_toml.contains("/catchments/") else "pipeline/build_country.py"


## The command that re-exports the package in `dir`: the display step of its build script.
static func reexport_command(dir: String, catchment_toml: String) -> PackedStringArray:
	var root := checkout_root()
	return PackedStringArray([
		"run", "--project", root.path_join("pipeline"), "python", "-I",
		root.path_join(_build_script(catchment_toml)), root.path_join(catchment_toml),
		"--steps", "display", "--out", dir,
	])


## Re-exports the package after `package_problem()` returned `problem`. Returns "restart" when it
## re-exported and the caller should quit (the game starts again with the new package), or a
## message for the player when it cannot.
static func reexport(dir: String, problem: Dictionary) -> String:
	var reason: String = problem["message"]
	var toml: String = problem["catchment_toml"]
	if OS.get_environment(REEXPORTED_ENV) == "1":
		return reason + "\nThe re-export did not make it current:\n" + "\n".join(problem["problems"])
	if toml == "":
		return reason + "\nThe catchment configuration of the package is unknown; run pipeline/build_region.py <catchment toml> --steps display."
	var args := reexport_command(dir, toml)
	print("upstream: %s Re-exporting: uv %s" % [reason, " ".join(args)])
	var output := []
	var code := OS.execute("uv", args, output, true)
	if code != 0:
		var text := "".join(output).strip_edges()
		return "%s\nThe re-export failed (exit %d):\n%s" % [reason, code, text.right(1500)]
	OS.set_environment(REEXPORTED_ENV, "1")
	_restart_on_exit()
	return "restart"
