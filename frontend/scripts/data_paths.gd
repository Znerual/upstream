extends RefCounted
## Where the exported package lives.

const ENV_VAR := "UPSTREAM_DATA"
const DEFAULT_RELATIVE := "res://../data/export/ybbs"
## Latitude of the Ybbs catchment, degrees north (PET).
const LATITUDE_DEG := 47.85


static func package_dir() -> String:
	var from_env := OS.get_environment(ENV_VAR)
	if from_env != "":
		return from_env
	return ProjectSettings.globalize_path(DEFAULT_RELATIVE).simplify_path()
