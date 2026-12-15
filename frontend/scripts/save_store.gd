extends RefCounted
## The saved campaigns on disk: one file per save in `user://saves` (format and checks in Rust,
## sim/upstream-godot/src/save.rs; docs/modules/save.md). Three kinds, told apart by the file name:
##   save-<time>.upsave       named by the player
##   quick-<package>.upsave   quick save (F5), one per map
##   auto-<package>-<n>.upsave  automatic saves, one a year, the oldest of AUTOSAVES is replaced
## Scenarios and the sandbox have quick and automatic saves of their own (<package>-scenario,
## <package>-sandbox), so that an hour in the sandbox does not replace those of the campaign.
##
## UPSTREAM_LOAD=PATH|latest starts the game with a save (automated runs, and the restart of the
## scene when the player loads one); UPSTREAM_SAVES=DIR keeps the saves in another folder (checks).

const Native := preload("res://scripts/native.gd")
const Layout := preload("res://scripts/layout.gd")

const FOLDER := "user://saves"
const FOLDER_ENV := "UPSTREAM_SAVES"
const LOAD_ENV := "UPSTREAM_LOAD"
const ENDING := ".upsave"
const AUTOSAVES := 3
const MONTHS := ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]


## Absolute path of the folder of the saves.
static func folder() -> String:
	var other := OS.get_environment(FOLDER_ENV)
	return other if other != "" else ProjectSettings.globalize_path(FOLDER)


## Every save, the newest first: the header (`UpstreamActions.save_header`) with `path`, `kind`
## (named, quick or auto) and `dir`, the folder of its package ("" when it is not installed;
## looked for beside `package_dir`). A file that cannot be read has `ok` false and `error`.
static func list(package_dir: String) -> Array:
	var out := []
	if not DirAccess.dir_exists_absolute(folder()):
		return out
	var api = Native.make("UpstreamActions")
	for file in DirAccess.get_files_at(folder()):
		if not file.ends_with(ENDING):
			continue
		var path := folder().path_join(file)
		var entry: Dictionary = api.save_header(path)
		entry["path"] = path
		entry["kind"] = "auto" if file.begins_with("auto-") else ("quick" if file.begins_with("quick-") else "named")
		entry["dir"] = package_of(entry["package"], package_dir) if entry["ok"] else ""
		if not entry["ok"]:
			entry["label"] = file
			entry["saved_at"] = FileAccess.get_modified_time(path)
		out.append(entry)
	out.sort_custom(func(a, b): return _age(a) > _age(b))
	return out


## Order of two saves by age; the seasons tell apart two written within the same second.
static func _age(head: Dictionary) -> Array:
	return [head["saved_at"], head.get("seasons_played", 0), head.get("path", "")]


## The folder of the package called `name`: `package_dir` itself or a folder beside it; "" when
## there is none.
static func package_of(name: String, package_dir: String) -> String:
	var here := package_dir.simplify_path()
	if here.get_file() == name:
		return here
	var other := here.get_base_dir().path_join(name)
	return other if FileAccess.file_exists(other.path_join("basin.json")) else ""


## The newest save that can be loaded; {} when there is none.
static func latest(entries: Array) -> Dictionary:
	for e in entries:
		if e["ok"] and e["dir"] != "" and not e["over"]:
			return e
	return {}


## A path for a new save named by the player.
static func new_path() -> String:
	var stem := "save-%d" % int(Time.get_unix_time_from_system())
	var path := folder().path_join(stem + ENDING)
	var n := 2
	while FileAccess.file_exists(path):
		path = folder().path_join("%s-%d%s" % [stem, n, ENDING])
		n += 1
	return path


static func quick_path(package_dir: String, mode := "campaign") -> String:
	return folder().path_join("quick-" + _stem(package_dir, mode) + ENDING)


## Name of the package and, but for the campaign, of the mode (`run_status`) in a file name.
static func _stem(package_dir: String, mode: String) -> String:
	var package := package_dir.simplify_path().get_file()
	return package if mode in ["campaign", ""] else "%s-%s" % [package, mode]


## The path of the next automatic save: a free one of the rotation, else the oldest.
static func auto_path(package_dir: String, mode := "campaign") -> String:
	var oldest := ""
	var oldest_age := []
	for n in range(1, AUTOSAVES + 1):
		var path := folder().path_join("auto-%s-%d%s" % [_stem(package_dir, mode), n, ENDING])
		if not FileAccess.file_exists(path):
			return path
		var api = Native.make("UpstreamActions")
		var head: Dictionary = api.save_header(path)
		# A damaged file goes first.
		var age := _age(head) if head["ok"] else [0, 0, ""]
		if oldest == "" or age < oldest_age:
			oldest = path
			oldest_age = age
	return oldest


## The season a save goes on with: "Autumn 1962".
static func season_of(e: Dictionary) -> String:
	return Layout.season_name(e["season"], e["year"], e["date"])


## "15 December 2026, 18:20" in local time.
static func time_text(unix: int) -> String:
	var bias: int = Time.get_time_zone_from_system()["bias"]
	var t := Time.get_datetime_dict_from_unix_time(unix + 60 * bias)
	return "%d %s %d, %02d:%02d" % [t["day"], MONTHS[t["month"] - 1], t["year"], t["hour"], t["minute"]]


## One line on a save: map, season, what waits, when it was saved.
static func summary(e: Dictionary) -> String:
	if not e["ok"]:
		return "This save cannot be read: %s." % e["error"]
	var line := "%s, %s" % [e["title"], season_of(e)]
	if e.get("run_name", "") != "":
		line = "%s. %s" % [e["run_name"], line]
	if e["over"]:
		line += ", ended"
	elif e["planned"] > 0:
		line += ", %d %s planned" % [e["planned"], "order" if e["planned"] == 1 else "orders"]
	return line + ". Saved %s." % time_text(e["saved_at"])
