extends SceneTree
## Check of the accessors of the simulated avalanche danger (docs/modules/avalanche.md, section 5). Prints AVALANCHE OK or AVALANCHE FAIL.
##   godot --headless --path frontend -s res://scripts/avalanche_checks.gd
##
## A package without the tables: everything is empty and a note says why. With tables (frontend/tools/avalanche_fixture.py, or a real
## package): levels in winter, none in summer, and all lists agree with each other.

const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")

var failures := 0


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("AVALANCHE FAIL " + what)
		failures += 1


func _init() -> void:
	OS.set_environment("UPSTREAM_DEV_KEEP_OFFICE", "1")
	var sim = Native.make("UpstreamSim")
	var actions = Native.make("UpstreamActions")
	var err: String = actions.load(sim, DataPaths.package_dir(), OS.get_environment("UPSTREAM_REGIONS") if OS.has_environment("UPSTREAM_REGIONS") else DataPaths.root_dir() + "/regions", "austria", 1, 3.0)
	_check(err == "", err)
	if err == "":
		if DirAccess.dir_exists_absolute(DataPaths.package_dir() + "/avalanche"):
			_with_tables(actions)
		else:
			_without(actions)
	if failures == 0:
		print("AVALANCHE OK")
	quit(0 if failures == 0 else 1)


func _without(actions) -> void:
	_check(not actions.avalanche_on() and actions.avalanche_note() != "", "no note on a package without tables")
	_check(actions.advance_season(), actions.last_error())
	_check(actions.avalanche_regions().is_empty() and actions.avalanche_season().is_empty(), "regions or levels without tables")
	_check(actions.avalanche_levels(0).is_empty() and actions.avalanche_between(0).is_empty() and actions.avalanche_why(0, 0).is_empty(), "levels of a day without tables")
	_check(actions.avalanche_links().is_empty() and actions.avalanche_region_lines().is_empty(), "links or outlines without tables")


func _with_tables(actions) -> void:
	_check(actions.avalanche_on() and actions.avalanche_note() == "", "off: " + actions.avalanche_note())
	_check("not an official" in actions.avalanche_disclaimer(), "the disclaimer")
	_check(actions.avalanche_season().is_empty(), "levels before the first season")
	var regions: Array = actions.avalanche_regions()
	var n := regions.size()
	_check(n > 0, "no regions")
	for r in regions:
		var sum := 0.0
		for s in r["share"]:
			sum += s
		_check(r["id"] != "" and r["name"] != "" and r["units"].size() == r["share"].size() and absf(sum - 1.0) < 1e-6, "region: " + str(r))
	for r in actions.avalanche_unit_regions():
		_check(r >= -1 and r < n, "region of a unit: %d" % r)
	for l in actions.avalanche_links():
		_check(l["link"] != "" and l["units"].size() == l["km2"].size() and not l["units"].is_empty(), "link: " + str(l))
	var lines: Array = actions.avalanche_region_lines()
	_check(lines.is_empty() != FileAccess.file_exists(DataPaths.package_dir() + "/avalanche/region_lines.json"), "outlines of the regions")
	var beside := {}
	for l in lines:
		beside[l["a"]] = true
		beside[l["b"]] = true
		_check(l["a"] >= -1 and l["a"] < n and l["b"] >= -1 and l["b"] < n and l["points"].size() > 1, "outline: " + str(l))
	for r in n if not lines.is_empty() else 0:
		_check(beside.has(r), "region %d without an outline" % r)
	var areas: Dictionary = actions.avalanche_region_areas(608, 403, 1)
	_check(areas.is_empty() == lines.is_empty(), "areas of the regions")
	if not areas.is_empty():
		_check(areas["texels"].size() == 608 * 403 and areas["middles"].size() == n, "raster of the regions")
	var problems := {}
	for i in 8:
		_check(actions.advance_season(), actions.last_error())
		var s: Dictionary = actions.avalanche_season()
		_check(s["highest"].size() == n and s["level_days"].size() == 4 * n, "season: " + str(s))
		var days := 0
		for d in s["level_days"]:
			days += d
		if s["season"] == 2:
			_check(days == 0, "danger levels in summer")
		if s["season"] != 0:
			continue
		_check(days == s["days"] * n, "%d region days with a level in %d days of winter" % [days, s["days"]])
		for day in s["days"]:
			var near: PackedByteArray = actions.avalanche_between(day)
			var given: PackedByteArray = actions.avalanche_levels(day)
			_check(near.size() == n and range(n).all(func(r): return near[r] == 0 or given[r] in [2, 3]), "2 to 3 on day %d" % day)
		for r in n:
			var line: PackedByteArray = actions.avalanche_region_levels(r)
			var highest := 0
			for day in line.size():
				highest = maxi(highest, line[day])
				var why: Dictionary = actions.avalanche_why(r, day)
				problems[why["problem"]] = true
				_check(why["level"] == line[day] and why["level"] == actions.avalanche_levels(day)[r], "levels of region %d, day %d" % [r, day])
				_check((why["problem"] == "none") == (why["level"] == 1) and why["snow_3d_mm"] >= why["snow_1d_mm"] - 0.1, "why: " + str(why))
				_check(why["aspect"] in [0, 1, 2, 3] and why["from_m"] >= 0.0 and why["note"] == actions.avalanche_disclaimer(), "why: " + str(why))
			_check(highest == s["highest"][r], "highest level of region %d" % r)
	var events: Dictionary = actions.avalanche_events()
	_check(events["days"].size() == events["units"].size(), "avalanches: %s" % [events])
	print("avalanches: known %s, %d in the last season" % [events["on"], events["days"].size()])
	_check(problems.size() > 2, "problems: " + str(problems.keys()))
	_check(actions.avalanche_why(n, 0).is_empty() and actions.avalanche_why(-1, 0).is_empty() and actions.avalanche_why(0, 999).is_empty(), "out of range")
	print("avalanche: %d regions, %d outlines, %d links, problems %s" % [n, lines.size(), actions.avalanche_links().size(), problems.keys()])
