extends "res://scripts/theme_checks.gd"
## Check of the preview "with and without a work" (docs/modules/actions.md) in the real game. Prints PREVIEW OK or PREVIEW FAIL.
##   godot --headless --path frontend -s res://scripts/preview_checks.gd
##
## The button of the build panel starts it; the game draws on while it runs; the table comes in the end, with its horizon
## and the words "not a forecast"; the save is bit for bit the one before; another place, another tool and the next season end
## it; a station has none. The panel is walked by the design rules of theme_checks.gd. With UPSTREAM_LANG=de in German.

const Language := preload("res://scripts/language.gd")
const WorkPreview := preload("res://scripts/work_preview.gd")
## Place of the length of the header in a save (sim/upstream-godot/src/save.rs).
const HEADER_AT := 12
## A frame while the preview runs, ms: far from the seconds a season takes on the main thread, and generous for a busy machine.
const LONGEST_FRAME := 400.0

var main: Node
var _german := false


func _expect(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


func _frames(n: int) -> void:
	for i in n:
		await process_frame


func _run() -> void:
	for f in Style.all_fonts():
		_fonts[_font_key(f)] = true
	for pair in [["UPSTREAM_THEME_CHECK", "1"], ["UPSTREAM_INTRO", "0"], ["UPSTREAM_AUTOSAVE", "0"], ["UPSTREAM_DEV_KEEP_OFFICE", "1"], ["UPSTREAM_DEV_PRESET", "gauges,weather"]]:
		OS.set_environment(pair[0], pair[1])
	_german = OS.get_environment("UPSTREAM_LANG") == "de"
	root.size = Vector2i(1440, 810)
	var scene: Node = load("res://scenes/main.tscn").instantiate()
	root.add_child(scene)
	for i in 12000:
		await process_frame
		if scene.get("intro") != null:
			main = scene
			break
	if main == null:
		_expect(false, "the game did not start")
	else:
		await _cases()
	for child in root.get_children():
		child.queue_free()
	await _frames(4)
	for f in failures.slice(0, 40):
		printerr("PREVIEW FAIL " + f)
	if failures.is_empty():
		print("PREVIEW OK")
	quit(0 if failures.is_empty() else 1)


## The state of the campaign as it is saved, without the header (it holds the time of saving).
func _state() -> PackedByteArray:
	var path := ProjectSettings.globalize_path("user://preview-check-%d.upsave" % OS.get_process_id())
	var err: String = main.actions.api.save_campaign(path, "check", "check", "", true)
	_expect(err == "", "cannot save: " + err)
	var b := FileAccess.get_file_as_bytes(path)
	DirAccess.remove_absolute(path)
	return b.slice(HEADER_AT + 4 + b.decode_u32(HEADER_AT), b.size() - 32)


## All visible text of the preview.
func _text() -> String:
	var out := PackedStringArray()
	for l in main.action_panels._preview_box.find_children("*", "Label", true, false):
		if l.is_visible_in_tree():
			out.append(l.atr(l.text))
	return "\n".join(out)


## First unit where the tool can build.
func _place(tool: String) -> int:
	main.actions.select_tool(tool)
	for unit in main.sim.unit_count():
		main.actions.pick(unit)
		if main.actions.quote()["ok"]:
			return unit
	return -1


## Starts the preview and waits for its end; returns the longest frame, ms.
func _play() -> float:
	var panels = main.action_panels
	panels.show_preview()
	var longest := 0.0
	var last := Time.get_ticks_usec()
	for i in 100000:
		await process_frame
		var now := Time.get_ticks_usec()
		longest = maxf(longest, (now - last) / 1000.0)
		last = now
		if not panels.work_preview.running():
			break
	return longest


func _cases() -> void:
	var api = main.actions.api
	var panels = main.action_panels
	main._advance()
	main._advance()
	await _frames(2)
	for tool in ["wells", "flood_protection", "reservoir"]:
		var unit := _place(tool)
		if unit < 0:
			print("no place for ", tool)
			continue
		var before := _state()
		var asked: int = main.actions.previews
		var longest: float = await _play()
		print("%s at unit %d: longest frame %.0f ms" % [tool, unit, longest])
		_expect(longest < LONGEST_FRAME, "%s: a frame of %.0f ms while the preview runs" % [tool, longest])
		_expect(main.actions.previews == asked + 1, "%s: the guided tour does not see the preview" % tool)
		_expect(before == _state(), "%s: the preview changed the campaign" % tool)
		var s: Dictionary = api.trial_state()
		_expect(s.get("error", "none") == "" and s.get("done", 0) == s.get("courses", -1), "%s: not finished: %s" % [tool, s])
		_expect(int(s.get("played", 0)) == int(s.get("steps", -1)), "%s: the progress does not end at its full length" % tool)
		_expect(s.has("flood") == (tool == "flood_protection"), "%s: the design flood" % tool)
		var ids: Array = s["rows"].map(func(r): return r["id"])
		for id in ids:
			_expect(WorkPreview.QUANTITIES.has(id), "%s: no name for the quantity %s" % [tool, id])
		_expect(ids.has("gdp") == api.economy_on() and ids.has("lost_output") == api.economy_on(), "%s: the figures of the economy" % tool)
		var text := _text()
		_expect(text.contains("follows in" if not _german else "folgt ab") == (api.economy_on() and not main.economy.structure()), "%s: the years of the economy: %s" % [tool, text])
		_expect(text.contains("Prognose" if _german else "ot a forecast"), "%s: does not say that it is no forecast: %s" % [tool, text])
		if not _german:
			for part in ["seasons from", "Without", "With", "Difference", "building cost"]:
				_expect(text.contains(part), "%s: '%s' is missing in: %s" % [tool, part, text])
		await _walk(main, "preview " + tool)
		if api.economy_on():
			await _closed_lines(tool, s)
			await _own_capital(tool, s)
	await _law()
	await _ends()


## The interface in a year of the simulated economy, with or without transport links: the short game of this check does not reach it.
class LaterYear:
	extends RefCounted

	var api
	var links := true

	func economy_season() -> Dictionary:
		var s: Dictionary = api.economy_season()
		s["time"] = s["structure_from"]
		return s

	func economy_transport_on() -> bool:
		return links

	func economy_places() -> Dictionary:
		return api.economy_places()


## With the lost output in the table the panel says that chance closes roads and railways in these courses; without links it does not.
func _closed_lines(tool: String, state: Dictionary) -> void:
	var preview = main.action_panels.work_preview
	var later := LaterYear.new()
	later.api = preview.api
	preview.api = later
	var note: String = Language.text(WorkPreview.CHANCE_CLOSES)
	for links in [true, false]:
		later.links = links
		preview._fill(state)
		await _frames(2)
		var text := _text()
		_expect(text.contains("follows in" if not _german else "folgt ab") == false, "%s: the economy is still to follow: %s" % [tool, text])
		_expect(text.contains(note) == links, "%s: the note on closed roads and railways with links %s: %s" % [tool, links, text])
	preview.api = later.api
	preview._fill(state)


## The output of the country and, under it, what the building itself is worth, once the work moves the output.
func _own_capital(tool: String, state: Dictionary) -> void:
	var preview = main.action_panels.work_preview
	var later := LaterYear.new()
	later.api = preview.api
	preview.api = later
	var note: String = Language.text(WorkPreview.CAPITAL)
	for meur in [65.2, 0.0]:
		var s := state.duplicate()
		var each := PackedFloat64Array([meur, meur, meur])
		s["gdp_parts"] = {"total": each, "capital": each, "season": each, "aftermath": each, "other": each}
		preview._fill(s)
		await _frames(2)
		_expect(_text().contains(note) == (meur > 0.0), "%s: the row of the building itself at %.1f million EUR: %s" % [tool, meur, _text()])
	await _walk(main, "preview capital " + tool)
	preview.api = later.api
	preview._fill(state)


## A law: rows of the country only, the save untouched, and the preview of a work does not read its result.
func _law() -> void:
	var api = main.actions.api
	_place("wells")
	main.action_panels.show_preview()
	await _frames(2)
	var before := _state()
	_expect(api.start_law_trial("no_such_law", 1.0, "") != "", "an unknown law has a preview")
	_expect(api.start_law_trial("road_salt_limit", 1.0, "") == "", "a law has no preview")
	var law := WorkPreview.new(main.actions)
	law.law = ["road_salt_limit", 1.0, ""]
	root.add_child(law)
	law.start()
	await _frames(2)
	_expect(not main.action_panels.work_preview.running(), "the preview of the wells goes on with that of a law")
	for i in 100000:
		await process_frame
		if not law.running():
			break
	var s: Dictionary = api.trial_state()
	_expect(s.get("law", false) and s.get("error", "none") == "" and s.get("done", 0) == s.get("courses", -1), "law: not finished: %s" % s)
	_expect(s.has("gdp_parts") == api.economy_on(), "law: the parts of the output")
	for r in s.get("rows", []):
		_expect(r["place"] == "country", "law: a row of a place: %s" % r["id"])
	_expect(before == _state(), "the preview of a law changed the campaign")
	law.queue_free()
	main.actions.select_tool("")
	await _law_window()


## The button of a law shows the same table under the water, in games with the economic model.
func _law_window() -> void:
	var panels = main.action_panels
	panels.open_window("law")
	await _frames(2)
	# Another setting than the one in force: the first slider, then the button that follows it.
	var moved := false
	for n in panels._window_body.find_children("*", "Control", true, false):
		if n is Slider and not moved:
			n.value = n.max_value
			moved = true
		elif moved and n is Button and n.text == "Preview effect":
			n.pressed.emit()
			break
	_expect(moved, "no law with a slider")
	await _frames(2)
	var found: Array = panels._law_preview_box.get_children().filter(func(n): return n is WorkPreview)
	_expect(found.size() == (1 if main.actions.api.economy_on() else 0), "the window of the laws has %d previews of the seasons" % found.size())
	for preview in found:
		for i in 100000:
			await process_frame
			if not preview.running():
				break
		_expect(preview._status.text.contains("law were in force"), "the window of the laws: " + preview._status.text)
	await _walk(main, "preview law")
	panels._toggle_window("law")
	await _frames(2)


## What ends a preview, and what has none.
func _ends() -> void:
	var api = main.actions.api
	var panels = main.action_panels
	var unit := _place("wells")
	panels.show_preview()
	await _frames(2)
	_expect(panels.work_preview.running(), "the preview does not start")
	main.actions.pick(unit + 1 if unit + 1 < main.sim.unit_count() else unit - 1)
	await _frames(2)
	_expect(api.trial_state().is_empty(), "another place leaves the old preview running")
	_place("wells")
	panels.show_preview()
	await _frames(2)
	main.actions.select_tool("")
	await _frames(2)
	_expect(api.trial_state().is_empty(), "closing the tool leaves the preview running")
	_place("wells")
	panels.show_preview()
	await _frames(2)
	main._advance()
	await _frames(2)
	_expect(api.trial_state().is_empty(), "the next season leaves the old preview running")
	main.actions.select_tool("")
	_expect(api.start_trial("station", {"type": "rain_gauge", "unit": 0}) != "", "a station has a preview of the water")
	_expect(api.trial_state().is_empty(), "a refused preview left something behind")
	# A refusal stays readable: no place is chosen.
	main.actions.select_tool("wells")
	panels.show_preview()
	await _frames(4)
	_expect(("Keine Vorschau" if _german else "No preview") in _text(), "the reason of a refusal is gone: " + _text())
	main.actions.select_tool("")
	_expect(_place("station") >= 0, "no place for a station")
	var saved := _state()
	var sure := 0
	for type in api.buildable_stations():
		main.actions.set_station_type(type["id"])
		panels.show_preview()
		await _frames(3)
		var s: Dictionary = main.actions.station_preview()
		if s["error"] != "":
			_expect(s["error"] in _text() or _german, "%s: the reason is not shown: %s" % [type["id"], s["error"]])
			continue
		var values := 0
		for r in s["rows"]:
			_expect(r["with"] >= 0.0 or r["why"] != "", "%s, %s: neither an uncertainty nor a reason" % [type["id"], r["name"]])
			if not _german:
				var worse: bool = r["now"] >= 0.0 and r["with"] >= r["now"]
				_expect(("already more certain" in _text()) == worse, "%s, %s: whether the station adds anything" % [type["id"], r["name"]])
			values += int(r["with"] >= 0.0)
		_expect(("±" in _text()) == (values > 0), "%s: the uncertainty is not shown: %s" % [type["id"], _text()])
		sure += values
	_expect(sure > 0, "no station has an uncertainty to show")
	_expect(saved == _state(), "the preview of a station changed the campaign")
	await _walk(main, "preview station")
	_expect(not main.news._folded_layer.visible, "the folded newspaper lies on the build panel")
	main.actions.select_tool("")
	_expect(main.news._folded_layer.visible, "the folded newspaper does not come back")
