extends SceneTree
## Check of the search for regions and the first goals (docs/modules/analysis.md) in the real game: every measure
## answers for every unit, a search finds exactly the units beyond its limit and counts the unknown ones apart, all
## and any combine as they say, the list is ranked, a click flies to the region, the search survives a save, and the
## goals are met by what the player does. Prints ANALYSIS OK. Run:
##   godot --headless --path frontend -s res://scripts/analysis_checks.gd

const Analysis := preload("res://scripts/analysis.gd")

var failures := PackedStringArray()
var main: Node


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


func _frames(n: int) -> void:
	for i in n:
		await process_frame


func _run() -> void:
	OS.set_environment("UPSTREAM_THEME_CHECK", "1")  # automated: no questions
	OS.set_environment("UPSTREAM_INTRO", "0")
	OS.set_environment("UPSTREAM_AUTOSAVE", "0")
	OS.set_environment("UPSTREAM_DEV_KEEP_OFFICE", "1")
	root.size = Vector2i(1440, 810)
	var scene: Node = load("res://scenes/main.tscn").instantiate()
	root.add_child(scene)
	for i in 12000:
		await process_frame
		if scene.get("intro") != null:
			main = scene
			break
	if main == null or main.analysis == null:
		failures.append("the game did not start")
	else:
		main._advance()
		await _frames(3)
		_measures()
		_limits()
		await _combined()
		await _fly()
		await _page()
		_state()
		await _goals()
	for f in failures:
		printerr("ANALYSIS FAIL " + f)
	if failures.is_empty():
		print("ANALYSIS OK")
	quit(0 if failures.is_empty() else 1)


func _own_units() -> Array:
	return range(main.sim.unit_count()).filter(func(u): return main.views.owner_of(u) == "")


## Every measure has a value or a kind for every unit, and its scale keeps the limit it is given.
func _measures() -> void:
	var a = main.analysis
	var n: int = main.sim.unit_count()
	_check(a._order.size() >= 10, "measures: only %d" % a._order.size())
	for id in a._order:
		var m: Dictionary = a._measures[id]
		var started := Time.get_ticks_msec()
		var d: Dictionary = a._values_of(id)
		var took := Time.get_ticks_msec() - started
		_check(took < 500, "measure %s takes %d ms" % [id, took])
		_check(d["values"].size() == n and d["kinds"].size() == n, "measure %s: %d values for %d units" % [id, d["values"].size(), n])
		for u in n:
			if d["kinds"][u] > Analysis.UNKNOWN and not is_finite(d["values"][u]):
				_check(false, "measure %s: unit %d has no value" % [id, u])
				break
		_check(m["low"] < m["high"] and m["start"] >= m["low"] and m["start"] <= m["high"], "measure %s: limit %s outside %s to %s" % [id, m["start"], m["low"], m["high"]])
		for x in [0.0, 0.25, 0.5, 0.75, 1.0]:
			var v := Analysis.value_at(m, x)
			_check(absf(Analysis.scale_of(m, v) - x) < 0.06 or m["high"] - m["low"] < 10.0, "measure %s: the slider at %s means %s" % [id, x, v])
	for r in Analysis.READY:
		for c in r["conditions"]:
			_check(a._measures.has(c[0]) or c[0] in ["hazards"], "ready search %s: no measure %s" % [r["id"], c[0]])


## The found units are those beyond the limit, no more and no fewer.
func _limits() -> void:
	var a = main.analysis
	for id in a._order:
		var m: Dictionary = a._measures[id]
		if m["needs"] != "":
			continue
		var d: Dictionary = a._values_of(id)
		a._start("", [[id, m["start"]]], true)
		var wanted := 0
		var unknown := 0
		for u in _own_units():
			if d["kinds"][u] == Analysis.UNKNOWN:
				unknown += 1
			elif d["kinds"][u] != Analysis.NOT_APPLICABLE:
				var v: float = d["values"][u]
				wanted += 1 if (v < m["start"] - 0.005 * absf(m["start"]) if m["low_is_bad"] else v >= m["start"]) else 0
		_check(a.found().size() == wanted, "search %s: %d regions, %d expected" % [id, a.found().size(), wanted])
		_check(a._unknown == unknown, "search %s: %d unknown, %d expected" % [id, a._unknown, unknown])
		for i in range(1, a.found().size()):
			if a._severity[a.found()[i]] > a._severity[a.found()[i - 1]]:
				_check(false, "search %s: the list is not ranked" % id)
				break
	_check(main.views.finding, "search: the map does not show it")
	a.clear()
	_check(not main.views.finding and a.found().is_empty(), "search: clearing it leaves the map coloured")


func _combined() -> void:
	var a = main.analysis
	var one := [["people", 500.0]]
	var two := [["untreated", 100.0]]
	var sets := []
	for list in [one, two]:
		a._start("", list, true)
		sets.append(Array(a.found()))
	a._start("", one + two, true)
	var both := Array(a.found())
	both.sort()
	var common: Array = sets[0].filter(func(u): return u in sets[1])
	common.sort()
	_check(both == common, "all: %d regions, %d expected" % [both.size(), common.size()])
	a._start("", one + two, false)
	var union := {}
	for s in sets:
		for u in s:
			union[u] = true
	_check(a.found().size() == union.size(), "any: %d regions, %d expected" % [a.found().size(), union.size()])
	await _frames(2)


func _fly() -> void:
	var a = main.analysis
	a._start("", [["people", 1.0]], true)
	_check(not a.found().is_empty(), "nobody lives in the country")
	var unit: int = a.found()[0]
	a.choose(unit)
	_check(main.views.selected_unit == unit, "fly: the region is not selected")
	var size: float = main.camera.size
	for i in 600:
		main._process(1.0 / 60.0)
	var target: Vector3 = main.views.focus_point(PackedInt32Array([unit]))
	var seen: Vector2 = main.camera.unproject_position(target)
	_check(seen.distance_to(root.get_visible_rect().get_center()) < 250.0, "fly: the region lies at %s of the window" % seen)
	_check(main.camera.size <= size + 0.01, "fly: the map moves away")
	await _frames(1)


## The page: the state of the country, the cards of a search, the town field.
func _page() -> void:
	var a = main.analysis
	a.clear()
	a.open()
	await _frames(2)
	_check(a.is_open() and main.layout.shown_page(true) == Analysis.PAGE, "page: Find does not open it")
	for r in Analysis.READY:
		a.start_ready(r["id"])
		await _frames(2)
		a.clear()
	var towns: Array = a._town_list()
	_check(not towns.is_empty(), "names: no towns")
	if not towns.is_empty():
		var found: Array = a.find_names(str(towns[0][1]).left(4))
		_check(found.any(func(f): return f[0] == towns[0][1]), "names: %s is not found" % towns[0][1])
	_check(a.find_names("zzzz").is_empty(), "names: zzzz is found")
	a.toggle()
	_check(main.layout.shown_page(true) == "Map views", "page: the second press goes back to the views")


func _state() -> void:
	var a = main.analysis
	a._start("", [["people", 300.0, true], ["untreated", 50.0]], false)
	var before := Array(a.found())
	var state: Dictionary = bytes_to_var(var_to_bytes(main.interface_state()))
	a.clear()
	a.restore_state(state["analysis"])
	_check(Array(a.found()) == before and not a.match_all and a.conditions.size() == 2, "save: the search does not come back")
	a.clear()


func _goals() -> void:
	var g = main.goals
	g.show_again()
	await _frames(2)
	_check(g._panel.is_visible_in_tree(), "goals: not shown")
	_check(g.next_goal().get("id", "") == "look", "goals: the first is %s" % g.next_goal())
	for goal in g._list():
		g.show_me(goal["id"])
		await _frames(2)
		main.action_panels._close_window()
		main.actions.select_tool("")
	g.done.clear()
	g._chosen = main.analysis.chosen
	main.analysis.start_ready("untreated")
	main.analysis.choose(main.analysis.found()[0] if not main.analysis.found().is_empty() else 0)
	g.refresh()
	_check(g.done.has("look"), "goals: choosing a region does not meet the first")
	_check(not g.done.has("research") and not g.done.has("law") and not g.done.has("treat"), "goals: met without an act: %s" % [g.done])
	_check(main.actions.api.plan_research("rain_gauges") == "", "goals: research")
	g.refresh()
	_check(g.done.has("research"), "goals: research does not meet its goal")
	var town: int = main.actions.api.treasury()["capital_unit"]
	var err: String = main.actions.api.plan("treatment", {"unit": town})
	if err == "":
		g.refresh()
		_check(g.done.has("treat"), "goals: a plant does not meet its goal")
	var state: Dictionary = bytes_to_var(var_to_bytes(main.interface_state()))["goals"]
	g.close()
	_check(not g._panel.visible, "goals: they do not close")
	g.restore_state(state)
	_check(g.on and g.done.has("look"), "goals: they do not come back with a save")
