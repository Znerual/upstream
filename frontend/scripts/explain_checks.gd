extends SceneTree
## Check of what explains the country (docs/modules/explain.md) in the real game: every page of the
## chain of causes that can be reached draws and its links open, the water balance closes for the country, a
## catchment and a unit, the advisors follow their switch, the places the texts point to exist,
## and the guided tour runs from its first to its last step on what a player does.
## Run by frontend/check.sh; prints EXPLAIN OK. With UPSTREAM_DEV_PRESET (stations and a model from the start, best
## with UPSTREAM_DEMAND_STRESS, which makes towns run dry) the tour is left out and a dry tap is required.

const Tutorial := preload("res://scripts/tutorial.gd")

## Most pages of the chain that are opened (the chain of a country is long).
const PAGES := 120

var failures := PackedStringArray()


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
	var main: Node = load("res://scenes/main.tscn").instantiate()
	root.add_child(main)
	for i in 12000:
		await process_frame
		if main.get("intro") != null:
			break
	if main.get("intro") == null or main.explain == null:
		failures.append("the game did not start")
	else:
		if OS.get_environment("UPSTREAM_DEV_PRESET") == "":
			await _tour(main)
		for i in 6:
			main._advance()
		await _causes(main)
		await _balance(main)
		await _advisors(main)
		await _targets(main)
	for f in failures:
		printerr("EXPLAIN FAIL " + f)
	if failures.is_empty():
		print("EXPLAIN OK")
	quit(0 if failures.is_empty() else 1)


## The steps of the tour, each ended by what the player does (tutorial.gd polls five times a second).
func _tour(main: Node) -> void:
	var t = main.tutorial
	t.start()
	var town: int = main.actions.api.treasury()["capital_unit"]
	var acts := {
		"map": func(): main.views.select_unit(town),
		"season": func(): main._advance(),
		"report": func():
			main.hud.show_summary()
			t._process(1.0)
			main.hud.hide_summary(),
		"why": func():
			main.explain.open("disease" if main.explain.has_cause("disease") else "approval")
			var page: Dictionary = main.actions.api.explain_cause(main.explain.trail[0])
			for l in page["links"]:
				if l["id"] != "":
					main.explain.open(l["id"], true)
					return
			main.explain.open("approval", true),
		"find": func():
			main.analysis.open()
			main.analysis.start_ready("untreated"),
		"limit": func():
			main.analysis.conditions[0]["limit"] = 50.0
			main.analysis._changed(),
		"pick": func(): main.analysis.choose(main.analysis.found()[0]),
		"research": func(): _check(main.actions.api.plan_research("rain_gauges") == "", "tour: research"),
		"wells": func(): main.explain.open_target("tool:wells", PackedInt32Array([town])),
		"preview": func(): main.actions.preview(),
		"order": func(): main.actions.order(),
		"law": func():
			main.action_panels.open_window("law")
			t._process(1.0)
			main.action_panels._close_window(),
		"wait": func(): main._advance(),
		"station": func():
			for i in 3:
				main._advance()
			var err: String = main.actions.api.plan("station", {"type": "rain_gauge", "unit": town})
			_check(err == "", "tour: station: " + err),
		"balance": func(): main.balance.open("country"),
	}
	for s in Tutorial.STEPS:
		var id: String = s["id"]
		_check(t.running() and Tutorial.STEPS[t.step]["id"] == id, "tour: step %s is shown, not %s" % [id, Tutorial.STEPS[t.step]["id"] if t.running() else "none"])
		if not t.running():
			return
		if s["mark"] != "":
			t._process(1.0)
			_check(t._target(s["mark"]) != null or id in ["preview", "order"], "tour: step %s marks its button" % id)
		if not acts.has(id):
			# A step to read: it waits for "Go on", the last one stays.
			_check(s["done"] == "", "tour: step %s has no act in this check" % id)
			if id != "end":
				t.skip_step()
			continue
		_check(not t._met, "tour: step %s waits for the player" % id)
		acts[id].call()
		await _frames(2)
		if t.running() and Tutorial.STEPS[t.step]["id"] == id:
			t._process(1.0)
	_check(t.running() and t.step == Tutorial.STEPS.size() - 1, "tour: the last step")
	# The state of a running tour comes back with a save.
	var state: Dictionary = t.save_state()
	t.stop()
	_check(not t.running() and t.save_state()["step"] == "", "tour: it ends")
	t.restore_state(state)
	_check(t.running() and t.step == Tutorial.STEPS.size() - 1, "tour: a saved tour goes on")
	t.stop()
	# Every step can be skipped.
	t.start()
	for i in Tutorial.STEPS.size():
		t.skip_step()
	_check(not t.running(), "tour: skipping every step ends it")
	main.balance.close()
	main.actions.select_tool("")


func _causes(main: Node) -> void:
	var api = main.actions.api
	main.explain.open_questions()
	var open := PackedStringArray()
	for r in api.explain_roots():
		open.append(r["id"])
	if OS.get_environment("UPSTREAM_DEV_PRESET") != "":
		_check("shortage" in open, "causes: the stressed country has dry taps: %s" % open)
	_check("approval" in open, "causes: the approval is always a question: %s" % open)
	var seen := {}
	while not open.is_empty() and seen.size() < PAGES:
		var id := open[0]
		open.remove_at(0)
		if seen.has(id):
			continue
		seen[id] = true
		var page: Dictionary = api.explain_cause(id)
		if page.is_empty():
			failures.append("causes: no page %s" % id)
			continue
		for text in [page["title"], page["text"], page["rest"]]:
			_check(not "{" in text and not "}" in text, "causes: %s: a gap in '%s'" % [id, text])
		main.explain.open(id)
		_check(main.explain._page.get_child_count() > 2, "causes: %s draws" % id)
		for l in page["links"]:
			if l["id"] != "":
				open.append(l["id"])
	print("causes: %d pages, %d left: %s" % [seen.size(), open.size(), " ".join(seen.keys())])
	await process_frame
	var state: Dictionary = main.explain.save_state()
	main.explain.close()
	_check(not main.explain.is_open(), "causes: the page closes")
	main.explain.restore_state(state)
	_check(main.explain.is_open() and main.explain.trail == state["trail"], "causes: the trail comes back")
	main.explain.close()


func _balance(main: Node) -> void:
	var town: int = main.actions.api.treasury()["capital_unit"]
	for scope in ["country", "above:%d" % town, "unit:%d" % town]:
		for year in [false, true]:
			var d: Dictionary = main.actions.api.explain_balance(scope, year)
			_check(not d.is_empty() and d["closed"], "balance: %s closes: %s m3" % [scope, d.get("residual_m3", "no diagram")])
			main.balance.year = year
			main.balance.open(scope)
			await process_frame
	main.balance.close()


func _advisors(main: Node) -> void:
	var api = main.actions.api
	_check(api.advisors_council().size() == 5, "advisors: five answer when asked")
	_check(api.advisors_said().size() <= 2, "advisors: at most two speak unasked")
	api.set_advisors_enabled(false)
	for i in 4:
		main._advance()
		_check(api.advisors_said().is_empty(), "advisors: silent when switched off")
	api.set_advisors_enabled(true)
	var said := 0
	for i in 8:
		main._advance()
		said += api.advisors_said().size()
	print("advisors: %d pieces of advice in 8 seasons" % said)
	main.hud.advisors.asked = true
	main.hud.refresh()
	main.hud.advisors.asked = false
	await process_frame


## Everything the tables point to can be opened.
func _targets(main: Node) -> void:
	var found := {}
	for file in ["explain.toml", "advisors.toml"]:
		var text := FileAccess.get_file_as_string(ProjectSettings.globalize_path("res://../regions/common/" + file).simplify_path())
		var regex := RegEx.create_from_string("\"((window|law|tool|view|cause):[a-z_]+|climate)\"")
		for m in regex.search_all(text):
			found[m.get_string(1)] = true
	_check(found.size() > 8, "targets: the tables name them: %s" % [found.keys()])
	var ids: Array = main.actions.TOOLS.map(func(t): return t["id"])
	for target in found:
		var id: String = target.get_slice(":", 1)
		if target.begins_with("tool:"):
			_check(id in ids, "targets: %s is an order" % target)
		elif target.begins_with("view:"):
			_check(id in main.views._ids, "targets: %s is a map view" % target)
		elif target.begins_with("law:"):
			_check(main.action_panels.has_method("show_law_" + id), "targets: %s is a law" % target)
		main.explain.open_target(target, PackedInt32Array([0]))
		await process_frame
		if target.begins_with("window:") or target.begins_with("law:"):
			_check(main.action_panels._open_window != "", "targets: %s opens a window" % target)
		if main.climate_panel.available() and target == "climate":
			main.climate_panel.toggle()
	main.action_panels._close_window()
	main.actions.select_tool("")
