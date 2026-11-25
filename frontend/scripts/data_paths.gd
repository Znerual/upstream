extends RefCounted
## Where the exported package lives.

const ENV_VAR := "UPSTREAM_DATA"
const DEFAULT_RELATIVE := "res://../data/export/ybbs-opponitz"


static func package_dir() -> String:
	var from_env := OS.get_environment(ENV_VAR)
	if from_env != "":
		return resolve(from_env)
	return ProjectSettings.globalize_path(DEFAULT_RELATIVE).simplify_path()


## An absolute path as it is. A relative one (`UPSTREAM_DATA=data/export/austria`) is meant from
## the folder the game was started in, but Godot runs in the project folder (`--path frontend`):
## it is resolved against the shell's folder (`PWD`), else against the repository root, whichever
## holds the package; else the shell's folder (so the error names the path the player meant).
static func resolve(path: String) -> String:
	if path.is_absolute_path():
		return path.simplify_path()
	var shell := OS.get_environment("PWD")
	var root := ProjectSettings.globalize_path("res://").path_join("..").simplify_path()
	for base in [shell, root]:
		if base != "" and DirAccess.dir_exists_absolute(base.path_join(path)):
			return base.path_join(path).simplify_path()
	return (shell if shell != "" else root).path_join(path).simplify_path()


## Name of the catchment for the player: its entry in `regions/<region>/catchment_titles.toml` of
## the checkout (keyed by the catchment name, which is the file name of `catchment_toml` in the
## package manifest, else the package's folder name), else that name in words ("ybbs-opponitz"
## gives "Ybbs Opponitz"). An exported game without `regions/` uses the words.
static func catchment_title(dir: String) -> String:
	var name := dir.simplify_path().get_file()
	var manifest_path := dir.path_join("manifest.json")
	var manifest = JSON.parse_string(FileAccess.get_file_as_string(manifest_path)) if FileAccess.file_exists(manifest_path) else null
	if manifest is Dictionary and manifest.get("catchment_toml") is String:
		name = (manifest["catchment_toml"] as String).get_file().get_basename()
	var regions := ProjectSettings.globalize_path("res://").path_join("../regions").simplify_path()
	if DirAccess.dir_exists_absolute(regions):
		var entry := RegEx.create_from_string("(?m)^\\s*\"?" + name + "\"?\\s*=\\s*\"([^\"]+)\"")
		for region in DirAccess.get_directories_at(regions):
			var path := regions.path_join(region).path_join("catchment_titles.toml")
			if not FileAccess.file_exists(path):
				continue
			var found := entry.search(FileAccess.get_file_as_string(path))
			if found != null:
				return found.get_string(1)
	return name.replace("-", " ").capitalize()


## Text of `key` in the flat table `regions/common/<file>` of the checkout (lines `key = "text"`
## or `"key" = "text"`), "" when the table or the key is missing (an exported game without
## `regions/`).
static func common_text(file: String, key: String) -> String:
	var path := ProjectSettings.globalize_path("res://").path_join("../regions/common").path_join(file).simplify_path()
	if not FileAccess.file_exists(path):
		return ""
	var entry := RegEx.create_from_string("(?m)^\\s*\"?" + _escape(key) + "\"?\\s*=\\s*\"([^\"]+)\"")
	var found := entry.search(FileAccess.get_file_as_string(path))
	return found.get_string(1) if found != null else ""


## `text` with the regular-expression characters escaped.
static func _escape(text: String) -> String:
	var out := ""
	for c in text:
		out += ("\\" + c) if c in ".^$*+?()[]{}|\\-" else c
	return out
