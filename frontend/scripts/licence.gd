extends RefCounted
## The licence key of this copy of the game (docs/modules/licence.md).
##
## A release (scripts/release.sh) loads a map only with a valid key: a text that names its holder and its
## last day, signed by the owner of the game and checked in the Rust library (`UpstreamLicence`,
## sim/upstream-licence). A checkout needs none: `required()` is false there and nothing below is asked.
##
## The key is looked for in this order, and the first valid one counts:
##   1. the file named by UPSTREAM_LICENCE_FILE,
##   2. `user://licence.key` (written when the player enters a key on the licence screen, licence_screen.gd),
##   3. `licence.key` next to the executable.

const Native := preload("res://scripts/native.gd")
const FILE := "user://licence.key"
const ENV_VAR := "UPSTREAM_LICENCE_FILE"
const BESIDE := "licence.key"
## What the player reads for each refusal of `UpstreamLicence.activate`.
const MESSAGES := {
	"malformed": "This is not a complete licence key. Copy the whole text, from UPSTREAM1 to the last character.",
	"signature": "This licence key was changed or was not made for this game.",
	"revoked": "This licence key was withdrawn.",
	"expired": "This licence key expired on %s. Ask for a new one.",
	"machine": "This licence key needs a newer version of the game.",
}


## Whether this copy of the game needs a key (a release).
static func required() -> bool:
	var api = Native.make("UpstreamLicence")
	return api != null and api.required()


## Tries the stored keys. Returns the result of `UpstreamLicence.activate` for the first valid one, else for
## the last one refused, else {} when no key is stored.
static func activate_stored() -> Dictionary:
	var result := {}
	for path in [OS.get_environment(ENV_VAR), FILE, OS.get_executable_path().get_base_dir().path_join(BESIDE)]:
		if path == "" or not FileAccess.file_exists(path):
			continue
		result = Native.make("UpstreamLicence").activate(FileAccess.get_file_as_string(path))
		if result["ok"]:
			return result
	return result


## Checks the key `text` and, when it is valid, keeps it in `user://licence.key` for the next start.
static func activate(text: String) -> Dictionary:
	var result: Dictionary = Native.make("UpstreamLicence").activate(text)
	if result["ok"]:
		var file := FileAccess.open(FILE, FileAccess.WRITE)
		if file != null:
			file.store_string(text.strip_edges() + "\n")
	return result


## The sentence for a refused key; "" for an accepted one or for {}.
static func message(result: Dictionary) -> String:
	if result.is_empty() or result["ok"]:
		return ""
	var problem: String = result["problem"]
	if problem == "expired":
		return MESSAGES[problem] % result["expires"]
	return MESSAGES.get(problem, MESSAGES["malformed"])


## "Licensed to NAME until DAY" for the accepted key; "" when the game runs without one.
static func line() -> String:
	var api = Native.make("UpstreamLicence")
	var current: Dictionary = api.current() if api != null else {}
	if current.is_empty():
		return ""
	return "Licensed to %s until %s" % [current["name"], current["expires"]]
