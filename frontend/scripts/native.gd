extends RefCounted
## Access to the Rust extension (`upstream.gdextension`, library in `frontend/bin/`).
##
## Scripts create the extension classes through `make()` instead of naming them directly, so
## that a missing or outdated library cannot turn into a script parse error. `problem()` runs
## first at start-up: in a checkout with the Rust sources it compares the fingerprint the
## library was built from (`sim/upstream-godot/build.rs`) with the sources on disk, and when
## they differ `rebuild()` runs `frontend/build.sh` and restarts the game once.

const CLASSES := ["UpstreamSim", "UpstreamTerrain", "UpstreamActions", "UpstreamClimate", "UpstreamSites"]
const CRATES := ["upstream-godot", "upstream-sim", "upstream-game"]
## Set for the restarted process, so a failed rebuild does not loop.
const REBUILT_ENV := "UPSTREAM_LIBRARY_REBUILT"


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
		_add(lines, root, dir.path_join(file))
	for sub in DirAccess.get_directories_at(dir):
		_walk(lines, root, dir.path_join(sub))


## Rebuilds the library after `problem()` returned `reason`. Returns "restart" when it rebuilt
## the library and the caller should quit (the game then starts again with the new library),
## or a message for the player when it cannot.
static func rebuild(reason: String) -> String:
	var build := ProjectSettings.globalize_path("res://build.sh")
	if OS.get_environment(REBUILT_ENV) == "1" or not FileAccess.file_exists(build):
		return reason + "\nRun frontend/build.sh and start the game again."
	print("upstream: %s Rebuilding with frontend/build.sh ..." % reason)
	var output := []
	var code := OS.execute("bash", [build], output, true)
	if code != 0:
		var text := "".join(output).strip_edges()
		return "%s\nfrontend/build.sh failed (exit %d):\n%s" % [reason, code, text.right(1500)]
	OS.set_environment(REBUILT_ENV, "1")
	OS.set_restart_on_exit(true, OS.get_cmdline_args())
	return "restart"
