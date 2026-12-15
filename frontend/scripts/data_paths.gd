extends RefCounted
## Where the exported package and the region tables live.
##
## Two layouts. In the repository (editor, `godot --path frontend`) the project folder is
## `frontend/` and the root is its parent: `regions/` and `data/export/<package>/` sit there. In a
## release made by `scripts/release.sh` the game is an exported build and the root is the folder of
## the executable, which holds the same two folders next to it. Nothing is read from an absolute path
## compiled in or from the repository: a release runs wherever it is unpacked.
##
## The package to play, in this order: `UPSTREAM_DATA` (a folder, absolute or relative to the shell's
## folder), the command-line argument `-- --package NAME_OR_FOLDER` (a name is a folder of
## `data/export/`), the default `data/export/ybbs-opponitz`, else the first package of `data/export/`
## (a release made for another map).

const ENV_VAR := "UPSTREAM_DATA"
const DEFAULT_PACKAGE := "ybbs-opponitz"
const PACKAGE_ARG := "--package"


## Root folder that holds `regions/` and `data/export/`: the executable's folder in an exported
## game, the repository root when the game runs from the project.
static func root_dir() -> String:
	if OS.has_feature("template"):
		return OS.get_executable_path().get_base_dir().simplify_path()
	return ProjectSettings.globalize_path("res://").path_join("..").simplify_path()


## True in an exported game (a release): there is no repository, no Rust toolchain, no `uv`.
static func is_release() -> bool:
	return OS.has_feature("template")


static func package_dir() -> String:
	var from_env := OS.get_environment(ENV_VAR)
	if from_env != "":
		return resolve(from_env)
	var args := OS.get_cmdline_user_args()
	var at := args.find(PACKAGE_ARG)
	if at >= 0 and at + 1 < args.size():
		var named: String = args[at + 1]
		var in_data := root_dir().path_join("data/export").path_join(named)
		return in_data.simplify_path() if not named.contains("/") and DirAccess.dir_exists_absolute(in_data) else resolve(named)
	var default := root_dir().path_join("data/export").path_join(DEFAULT_PACKAGE).simplify_path()
	if is_release() and not FileAccess.file_exists(default.path_join("basin.json")):
		var first := first_package()
		if first != "":
			return first
	return default


## The first package (by name) of `data/export/` next to the game, "" when there is none.
static func first_package() -> String:
	var base := root_dir().path_join("data/export")
	var names := Array(DirAccess.get_directories_at(base))
	names.sort()
	for name in names:
		if FileAccess.file_exists(base.path_join(name).path_join("basin.json")):
			return base.path_join(name).simplify_path()
	return ""


## An absolute path as it is. A relative one (`UPSTREAM_DATA=data/export/austria`) is meant from
## the folder the game was started in, but Godot runs in the project folder (`--path frontend`):
## it is resolved against the shell's folder (`PWD`), else against the repository root, whichever
## holds the package; else the shell's folder (so the error names the path the player meant).
static func resolve(path: String) -> String:
	if path.is_absolute_path():
		return path.simplify_path()
	var shell := OS.get_environment("PWD")
	var root := root_dir()
	for base in [shell, root]:
		if base != "" and DirAccess.dir_exists_absolute(base.path_join(path)):
			return base.path_join(path).simplify_path()
	return (shell if shell != "" else root).path_join(path).simplify_path()


## Name of the catchment for the player: its entry in `regions/<region>/catchment_titles.toml` of
## the checkout (keyed by the catchment name, which is the file name of `catchment_toml` in the
## package manifest, else the package's folder name), else that name in words ("ybbs-opponitz"
## gives "Ybbs Opponitz"). A release without `regions/` uses the words.
static func catchment_title(dir: String) -> String:
	var name := dir.simplify_path().get_file()
	var manifest_path := dir.path_join("manifest.json")
	var manifest = JSON.parse_string(FileAccess.get_file_as_string(manifest_path)) if FileAccess.file_exists(manifest_path) else null
	if manifest is Dictionary and manifest.get("catchment_toml") is String:
		name = (manifest["catchment_toml"] as String).get_file().get_basename()
	var regions := root_dir().path_join("regions")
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
	var path := root_dir().path_join("regions/common").path_join(file).simplify_path()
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
