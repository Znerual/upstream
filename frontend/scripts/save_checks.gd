extends SceneTree
## Check of the saved campaigns in the real game (docs/modules/save.md), in two processes:
##   UPSTREAM_SAVES=DIR UPSTREAM_SAVE_PHASE=write     plays, saves (quick, by name, automatically), plays
##                                                    on and writes checksums; prints SAVE WRITE OK
##   UPSTREAM_SAVES=DIR UPSTREAM_SAVE_PHASE=continue  loads the quick save, plays the same seasons and
##                                                    compares; then a load from the running game, the start
##                                                    screen, damaged and foreign files, a scenario saved on
##                                                    the way and at its end, a sandbox; prints SAVE OK
## Run by frontend/check.sh. The comparison of every number of the simulation is `save_check` in Rust; this
## one covers the interface.

const Store := preload("res://scripts/save_store.gd")
const StartScreen := preload("res://scripts/start_screen.gd")
const DataPaths := preload("res://scripts/data_paths.gd")
const Actions := preload("res://scripts/actions.gd")
const Native := preload("res://scripts/native.gd")

const EXPECTED := "expected.bin"
const BEFORE := 5  # seasons before the save: a year begins among them
const AFTER := 3

var failures := PackedStringArray()


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


func _finish(word: String) -> void:
	for f in failures:
		printerr("SAVE FAIL " + f)
	if failures.is_empty():
		print(word)
	quit(0 if failures.is_empty() else 1)


## Starts the main scene and waits until it is ready; null when it does not get there.
func _start() -> Node:
	var main: Node = load("res://scenes/main.tscn").instantiate()
	root.add_child(main)
	current_scene = main
	return await _ready_scene()


func _ready_scene() -> Node:
	for i in 12000:
		await process_frame
		if current_scene != null and current_scene.get("intro") != null:
			return current_scene
	failures.append("the game did not start")
	return null


## What the player can see of the last season and the state of the country.
func _facts(main: Node) -> Dictionary:
	return {
		"date": main.sim.current_date(),
		"season": main.sim.last_season(),
		"outcome": main.actions.api.outcome(),
		"history": main.hud.history.size(),
		"figures": main.hud._figure_history,
		"news": main.actions.api.news_count(),
		"politics": main.actions.api.politics(),
	}


## Equal bit for bit (NaN equals NaN).
func _same(a: Variant, b: Variant) -> bool:
	return var_to_bytes(a) == var_to_bytes(b)


func _written(main: Node) -> Dictionary:
	for i in 2000:
		var r: Dictionary = main.actions.api.save_result()
		if not r["busy"]:
			return r
		await process_frame
	return {"ok": false, "error": "the save did not finish"}


func _run() -> void:
	OS.set_environment("UPSTREAM_THEME_CHECK", "1")  # automated: no questions
	OS.set_environment("UPSTREAM_INTRO", "0")
	OS.set_environment("UPSTREAM_AUTOSAVE", "1")
	root.size = Vector2i(1440, 810)
	if OS.get_environment(Store.FOLDER_ENV) == "":
		failures.append("set %s to an empty folder" % Store.FOLDER_ENV)
		_finish("")
	elif OS.get_environment("UPSTREAM_SAVE_PHASE") == "write":
		await _write()
		_finish("SAVE WRITE OK")
	else:
		await _continue()
		_finish("SAVE OK")


func _write() -> void:
	var main := await _start()
	if main == null:
		return
	var api = main.actions.api
	_check(api.plan("wells", {"unit": 0, "capacity_m3d": 500.0}) == "", "wells can be planned")
	for i in BEFORE:
		main._advance()
	_check((await _written(main))["ok"], "the automatic save")
	# An open plan is part of the save.
	_check(api.plan("wells", {"unit": 1, "capacity_m3d": 750.0}) == "", "wells can be planned before the save")
	main.views.select_view("rivers")
	main.explain.open("approval")
	main.actions.api.set_advisors_enabled(false)
	main.saves.quick_save()
	var written := await _written(main)
	_check(written["ok"], "quick save: %s" % written["error"])
	main.explain.close()
	main.saves.open("save")
	main.saves._name_edit.text = "Check"
	main.saves._save_new()
	_check(main.saves._note.text.begins_with("Saved as"), "save by name: " + main.saves._note.text)
	var count := DirAccess.get_files_at(Store.folder()).size()
	main.saves._name_edit.text = "Check"
	main.saves._save_new()
	_check(DirAccess.get_files_at(Store.folder()).size() == count, "a name that is taken asks before it overwrites")
	main.saves.close()
	var kinds := {}
	for e in Store.list(DataPaths.package_dir()):
		_check(e["ok"], "readable: %s" % e)
		kinds[e["kind"]] = kinds.get(e["kind"], 0) + 1
	_check(kinds == {"named": 1, "quick": 1, "auto": 1}, "one save of every kind: %s" % kinds)
	for i in AFTER:
		main._advance()
	_check((await _written(main))["ok"], "saves finish")
	var expected := var_to_bytes(_facts(main))
	# Years later the automatic saves are still three, and the quick save is the one made above.
	for i in 12:
		main._advance()
	_check((await _written(main))["ok"], "automatic saves finish")
	var autos := Store.list(DataPaths.package_dir()).filter(func(e): return e["kind"] == "auto")
	_check(autos.size() == Store.AUTOSAVES, "%d automatic saves are kept: %d" % [Store.AUTOSAVES, autos.size()])
	_check(autos[0]["seasons_played"] - autos[-1]["seasons_played"] == 8, "the rotation replaces the oldest automatic save")
	var file := FileAccess.open(Store.folder().path_join(EXPECTED), FileAccess.WRITE)
	file.store_buffer(expected)
	file.close()
	main.queue_free()
	await process_frame


func _continue() -> void:
	var package := DataPaths.package_dir()
	var quick := Store.quick_path(package)
	OS.set_environment(Store.LOAD_ENV, quick)
	var main := await _start()
	if main == null:
		return
	_check(main.hud.history.size() == BEFORE, "the history of the charts comes back")
	_check(main.views.current == "rivers", "the map view comes back")
	_check(main.actions.api.planned_count() == 1, "the open plan comes back")
	_check(main.explain.is_open() and main.explain.trail == PackedStringArray(["approval"]), "the chain of causes comes back")
	_check(not main.actions.api.advisors_enabled(), "the switch of the advisors comes back")
	_check(not main.actions.api.explain_balance("country", true).is_empty(), "the water balance of the year comes back")
	_check(main.sim.has_report(), "the report of the last season comes back")
	for i in AFTER:
		main._advance()
	var expected: Dictionary = bytes_to_var(FileAccess.get_file_as_bytes(Store.folder().path_join(EXPECTED)))
	var facts := _facts(main)
	for key in expected:
		_check(_same(facts[key], expected[key]), "%s after %d seasons is that of the uninterrupted game" % [key, AFTER])
	# Loading from the running game starts the scene again with the save.
	var old := main.get_instance_id()
	main.saves.quick_load()
	_check(main.saves.is_open(), "quick load asks first")
	main.load_save(quick, package)
	for i in 10:
		await process_frame
	main = await _ready_scene()
	if main == null:
		return
	_check(main.get_instance_id() != old and main.hud.history.size() == BEFORE, "a load from the running game")
	main.queue_free()
	await process_frame
	# Damaged and foreign files are listed with the reason and never offered to continue.
	var bytes := FileAccess.get_file_as_bytes(quick)
	_store("save-1.upsave", bytes.slice(0, bytes.size() / 2))
	_store("save-2.upsave", "not a save at all, only some text".to_utf8_buffer())
	var bad := Store.list(package).filter(func(e): return not e["ok"])
	_check(bad.size() == 2 and bad[0]["error"] != "", "damaged files are listed with the reason")
	var screen = StartScreen.new()
	root.add_child(screen)
	screen.setup("Check", package)
	await process_frame
	var decisions := []
	screen.decided.connect(func(path: String, dir: String): decisions.append([path, dir]))
	screen._continue(Store.latest(Store.list(package)))
	await process_frame
	_check(decisions.size() == 1 and decisions[0][0].ends_with(Store.ENDING) and decisions[0][1] == package, "Continue on the start screen: %s" % [decisions])
	_check(Store.package_of("no-such-map", package) == "", "a map that is not installed is not found")
	await _runs(package)


## The quick save of the present game, loaded by a new scene.
func _reload(main: Node, package: String) -> Node:
	main.saves.quick_save()
	_check((await _written(main))["ok"], "quick save of %s" % main.actions.api.run_status()["mode"])
	main.load_save(Store.quick_path(package, main.actions.api.run_status()["mode"]), package)
	for i in 10:
		await process_frame
	return await _ready_scene()


## Mode, objectives and record of a run survive a save; a finished run is never offered to continue.
func _runs(package: String) -> void:
	var campaign := FileAccess.get_md5(Store.quick_path(package))
	OS.set_environment("UPSTREAM_DEV_KEEP_OFFICE", "1")  # about the save, not about an election
	var info: Dictionary = Native.make("UpstreamActions").modes_info(package, Actions.regions_dir(), Actions.region())
	var open: Array = info["scenarios"].filter(func(s): return s["blocked"] == "")
	if open.is_empty():
		print("skip saved scenario (none for this package)")
		return
	open.sort_custom(func(a, b): return a["end_year"] - a["start_year"] < b["end_year"] - b["start_year"])
	OS.set_environment("UPSTREAM_MODE", "scenario:" + open[0]["id"])
	var main := await _start()
	OS.set_environment("UPSTREAM_MODE", "")
	if main == null:
		return
	for i in 6:
		main._advance()
	var before := {"status": main.actions.api.run_status(), "debrief": main.actions.api.debrief()}
	main = await _reload(main, package)
	if main == null:
		return
	var api = main.actions.api
	_check(_same(before, {"status": api.run_status(), "debrief": api.debrief()}), "objectives and record of a saved scenario come back")
	_check(api.save_header(Store.quick_path(package, "scenario"))["run_name"].begins_with("Scenario"), "the save names its scenario")
	for i in 100:
		if main.run_panel.ended():
			break
		main._advance()
	_check(main.run_panel.ended(), "the loaded scenario comes to its end")
	_check((await _written(main))["ok"], "the automatic save before the end")
	before = api.debrief()
	main = await _reload(main, package)
	if main == null:
		return
	api = main.actions.api
	_check(main.run_panel.ended() and _same(before, api.debrief()), "a finished run comes back with its debrief")
	_check(not api.advance_season(), "a finished run stays finished")
	_check(Store.latest(Store.list(package))["path"] != Store.quick_path(package, "scenario"), "a finished run is not offered to continue")
	_check(api.continue_free_play() == "" and api.advance_season(), "free play after a loaded end")
	main.queue_free()
	await process_frame
	OS.set_environment("UPSTREAM_MODE", "sandbox:warming_k=2,demand_factor=2,free_money=1")
	main = await _start()
	OS.set_environment("UPSTREAM_MODE", "")
	if main == null:
		return
	main._advance()
	var status: Dictionary = main.actions.api.run_status()
	main = await _reload(main, package)
	if main == null:
		return
	_check(_same(status, main.actions.api.run_status()), "a sandbox keeps its mode and levers")
	_check(FileAccess.get_md5(Store.quick_path(package)) == campaign, "the quick save of the campaign is untouched")
	main.queue_free()
	await process_frame


func _store(name: String, bytes: PackedByteArray) -> void:
	var f := FileAccess.open(Store.folder().path_join(name), FileAccess.WRITE)
	f.store_buffer(bytes)
	f.close()
