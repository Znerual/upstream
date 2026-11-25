extends SceneTree
## Loading check and timing: loads the package with the blocking call (`UpstreamActions.load`, the
## path of the smoke tests) and on the worker thread of the loading screen (`start_load`, polled
## once per frame like loading.gd), and checks that the threaded load reports every stage in
## order with a fraction that never falls, ends finished at 1, and gives the same game (units,
## date, spin-up, restorable floodplain from the flood statistics). Both timed loads start
## without the flood-record cache of the package (`cache/flood_record.bin`); a last threaded
## load reads the cache and must give the same game. Prints the times and LOADING OK. Run:
##   godot --headless --path frontend -s res://scripts/load_timing.gd
## UPSTREAM_LOAD_REPEAT=N alternates N blocking and N threaded loads (timing of a large package).

const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")

var _dir := ""
var _regions := ""
var _repeat := 1
var _round := 0
var _blocking_ms: Array = []
var _threaded_ms: Array = []
var _blocking_facts := {}
var _sim
var _api
var _started := 0
var _last_fraction := -1.0
var _stages: Array = []
var _polls := 0
var _failed := false
var _cached_phase := false
var _cached_ms := 0


func _initialize() -> void:
	# Poll at the frame rate of the loading screen (loading.gd).
	Engine.max_fps = 20
	_dir = DataPaths.package_dir()
	_regions = ProjectSettings.globalize_path("res://../regions").simplify_path()
	_repeat = maxi(1, int(OS.get_environment("UPSTREAM_LOAD_REPEAT"))) if OS.get_environment("UPSTREAM_LOAD_REPEAT") != "" else 1
	print("package: ", _dir)
	_blocking()
	if not _failed:
		_start_threaded()


func _fail(message: String) -> void:
	printerr("LOADING FAIL: ", message)
	_failed = true


func _facts(sim, api) -> Dictionary:
	var floodplain := 0.0
	for u in sim.unit_count():
		floodplain += api.unit_info(u).get("floodplain_potential_ha", 0.0)
	return {"units": sim.unit_count(), "date": sim.current_date(), "spinup": sim.spinup(), "floodplain_ha": "%.6f" % floodplain}


## Makes the next load simulate the flood record without touching the package: the shipped cache
## of the package is ignored for this run and the user cache lives in a temporary folder of the
## check, whose record files are removed here (the last threaded load then reads the record the
## earlier loads wrote there).
func _drop_cache() -> void:
	OS.set_environment("UPSTREAM_IGNORE_SHIPPED_CACHE", "1")
	var base := OS.get_cache_dir().path_join("upstream-load-timing-%d" % OS.get_process_id())
	OS.set_environment("UPSTREAM_CACHE_DIR", base)
	var flood := base.path_join("flood")
	for name in DirAccess.get_files_at(flood):
		DirAccess.remove_absolute(flood.path_join(name))


func _blocking() -> void:
	var sim = Native.make("UpstreamSim")
	var api = Native.make("UpstreamActions")
	_drop_cache()
	var t0 := Time.get_ticks_msec()
	var err: String = api.load(sim, _dir, _regions, "austria", 1, 0.0)
	_blocking_ms.append(Time.get_ticks_msec() - t0)
	if err != "":
		_fail("blocking load: " + err)
		return
	_blocking_facts = _facts(sim, api)


func _start_threaded() -> void:
	_sim = Native.make("UpstreamSim")
	_api = Native.make("UpstreamActions")
	_last_fraction = -1.0
	_stages = []
	_polls = 0
	if not _cached_phase:
		_drop_cache()
	_started = Time.get_ticks_msec()
	var err: String = _api.start_load(_sim, _dir, _regions, "austria", 1, 0.0)
	if err != "":
		_fail("start_load: " + err)


func _process(_delta: float) -> bool:
	if _failed:
		_cleanup()
		quit(1)
		return true
	var p: Dictionary = _api.load_progress()
	_polls += 1
	if p["fraction"] < _last_fraction:
		_fail("the fraction fell from %f to %f" % [_last_fraction, p["fraction"]])
		return false
	_last_fraction = p["fraction"]
	if _stages.is_empty() or _stages[-1] != p["stage"]:
		_stages.append(p["stage"])
	if not p["finished"]:
		return false
	var err: String = _api.finish_load()
	var ms := Time.get_ticks_msec() - _started
	if _cached_phase:
		_cached_ms = ms
	else:
		_threaded_ms.append(ms)
	if err != "":
		_fail("threaded load: " + err)
		return false
	if p["fraction"] != 1.0 or p["stage"] != "done":
		_fail("the finished load reports %s at %f" % [p["stage"], p["fraction"]])
		return false
	var order := ["reading", "building", "spinup", "landscape", "floodrecord", "views", "done"]
	var last := -1
	for s in _stages:
		var i := order.find(s)
		if i <= last:
			_fail("stages out of order: %s" % [_stages])
			return false
		last = i
	var seconds: Dictionary = p["stage_seconds"]
	if seconds.size() < 3:
		_fail("too few stages timed: %s" % [seconds])
		return false
	var facts := _facts(_sim, _api)
	if str(facts) != str(_blocking_facts):
		_fail("%s and blocking loads differ: %s against %s" % ["cached" if _cached_phase else "threaded", facts, _blocking_facts])
		return false
	_sim = null
	_api = null
	if _cached_phase:
		print("cached: threaded %d ms with the flood record from the cache, stages %s" % [_cached_ms, seconds])
	else:
		print("round %d: blocking %d ms, threaded %d ms (%d polls), stages %s" % [_round + 1, _blocking_ms[-1], _threaded_ms[-1], _polls, seconds])
		_round += 1
		if _round < _repeat:
			_blocking()
			_start_threaded()
			return false
		# A last load with the cache the threaded load wrote.
		_cached_phase = true
		_start_threaded()
		return false
	var b := _median(_blocking_ms)
	var t := _median(_threaded_ms)
	print("LOADING OK blocking %.2f s, threaded %.2f s (median of %d, without the cache), difference %+.1f %%; with the flood-record cache %.2f s" % [b / 1000.0, t / 1000.0, _repeat, 100.0 * (t - b) / maxf(b, 1.0), _cached_ms / 1000.0])
	_cleanup()
	quit(0)
	return true


static func _median(values: Array) -> float:
	var v := values.duplicate()
	v.sort()
	return float(v[v.size() / 2]) if v.size() % 2 == 1 else 0.5 * (v[v.size() / 2 - 1] + v[v.size() / 2])


## Removes the temporary user cache of the check (see `_drop_cache`).
func _cleanup() -> void:
	var base := OS.get_environment("UPSTREAM_CACHE_DIR")
	if base == "" or not base.contains("upstream-load-timing-"):
		return
	var flood := base.path_join("flood")
	for name in DirAccess.get_files_at(flood):
		DirAccess.remove_absolute(flood.path_join(name))
	DirAccess.remove_absolute(flood)
	DirAccess.remove_absolute(base)
