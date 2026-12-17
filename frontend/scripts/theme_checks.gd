extends SceneTree
## Check that the whole interface uses the design system (docs/ui-design.md, style.gd). Prints
## THEME CHECK OK; frontend/check.sh fails on THEME CHECK FAIL.
##   godot --headless --path frontend -s res://scripts/theme_checks.gd
##
## 1. Scripts: no colour literal (`Color(0.1, ...)`, `Color("#...")`), no `StyleBoxFlat.new()` and no
##    `ThemeDB.fallback_font` in the interface scripts; colours, boxes and fonts come from style.gd.
##    A line that needs a literal for data (not for looks) carries the comment `# ink: data`.
## 2. The running game: the start screen of the map detail (map_detail.gd) is walked first; then the
##    default package is loaded with the main scene, two seasons are played,
##    and in every state (the map, each window, the saves and the start screen, the build panel of every tool, the newspaper, the
##    About window, the introduction, an enlarged chart) every visible control is walked. A colour
##    override must be a token of the palette, a font override one of the design's fonts, a box
##    override an ink box (ink_box.gd) or empty. A window or panel with a box of its own that is
##    not from style.gd fails here.
## 3. Readability (docs/ui-design.md, section 9): every visible chart has its axes labelled with a
##    unit and opens enlarged on a click; no visible text writes a unit in the ASCII form of the model
##    (m3, km2, degC: `Style.units` sets them as m³, km², °C); the top bar keeps one row; the inspector
##    of every view leads with the view's own value, never with the rock of the unit or the health
##    figures of another view.

const Style := preload("res://scripts/style.gd")
const InkBox := preload("res://scripts/ink_box.gd")
const MapDetail := preload("res://scripts/map_detail.gd")
const DataPaths := preload("res://scripts/data_paths.gd")
const StartScreen := preload("res://scripts/start_screen.gd")
const Store := preload("res://scripts/save_store.gd")

## Scripts that are not interface code (checks, tools) or that define the design itself.
const EXEMPT := ["style.gd", "ink_box.gd", "make_theme.gd", "theme_checks.gd", "check_scripts.gd",
	"check_package.gd", "load_timing.gd"]
const COLOR_NAMES := ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color",
	"font_disabled_color", "font_hover_pressed_color", "default_color", "font_selected_color",
	"font_unselected_color", "font_outline_color"]
const BOX_NAMES := ["panel", "normal", "hover", "pressed", "hover_pressed", "disabled", "focus", "fill",
	"background", "slider", "grabber_area", "grabber_area_highlight", "tab_selected", "tab_unselected",
	"tab_hovered", "scroll", "grabber"]

var failures := PackedStringArray()
var _fonts := {}
var _ascii_units := RegEx.create_from_string("\\b(k|M|h|c)?m[23]\\b|\\bdeg ?C\\b|\\bdegrees C\\b|\\+-")
## Expert terms that stay out of the player's text (the tooltips and the About window may cite
## them): fish-region names, legal and survey acronyms, raw indices, zero-cost lines.
var _jargon := RegEx.create_from_string("rhithral|potamal|\\bWFD\\b|\\bQZV\\b|\\bNGP\\b|CO2e\\b|GtCO2|weighted open barriers|of the natural regime|\\b0\\.0 million EUR|nitrate-N")
## Height of a top bar of one row at 1440 x 810 (two rows are about 110 px).
const TOP_BAR_MAX := 90.0
## Height of the map legend at most (a map of many classes folds them, views.gd LEGEND_CLASSES).
const LEGEND_MAX := 300.0


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_check_scripts()
	for f in Style.all_fonts():
		_fonts[_font_key(f)] = true
	# Automated, without screenshot: the game neither asks about a stale package nor quits.
	OS.set_environment("UPSTREAM_THEME_CHECK", "1")
	OS.set_environment("UPSTREAM_INTRO", "0")
	# The reference screen of the design (1440 x 810); headless runs start smaller.
	root.size = Vector2i(1440, 810)
	# The start screen of the map detail (map_detail.gd), with the package's variants or, for a map in one
	# detail, the package twice.
	var list: Array = MapDetail.variants(DataPaths.package_dir())
	if list.size() < 2:
		list = [list[0], list[0]]
	var detail = MapDetail.new()
	root.add_child(detail)
	detail.setup("Map detail check", list)
	var none := Node.new()
	await _walk(none, "map detail start screen")
	none.free()
	detail.queue_free()
	var main: Node = load("res://scenes/main.tscn").instantiate()
	root.add_child(main)
	var ready := false
	for i in 6000:
		await process_frame
		if main.get("intro") != null:
			ready = true
			break
	if not ready:
		_finish("the game did not start")
		return
	await _walk(main, "map")
	for s in 2:
		main._advance()
	await _walk(main, "after two seasons")
	_check_inspector_leads(main)
	await _walk_weather(main)
	# Every map view with its legend and inspector (the views that are open after two seasons).
	var start_view: String = main.views.current
	for id in main.views._ids:
		var info: Dictionary = main.sim.view_info(id)
		if info.is_empty() or not info.get("available", true) or int(info.get("level", 0)) == 0:
			continue
		main.views.select_view(id)
		await _walk(main, "view " + id)
	main.views.select_view(start_view)
	if main.hud != null:
		main.hud.show_summary()
		await _walk(main, "season summary")
	var panels = main.action_panels
	if panels != null:
		for id in ["research", "law", "supply", "budget", "energy", "food", "health", "diplomacy", "politics"]:
			panels.open_window(id)
			await _walk(main, "window " + id)
		panels._close_window()
		# The law window with every section unfolded.
		for key in ["water", "buildings", "health", "land", "energy", "food"]:
			panels._law_open[key] = true
		panels.open_window("law")
		await _walk(main, "law window, all sections")
		panels._close_window()
		for tool in main.actions.TOOLS:
			main.actions.select_tool(tool["id"])
			await _walk(main, "tool " + tool["id"])
		main.actions.select_tool("")
		for tray in ["build", "world", "menu"]:
			main.layout.open_tray(tray)
			await _walk(main, "tray " + tray)
		main.layout.open_tray("")
	if main.analysis != null:
		main.analysis.open()
		await _walk(main, "find regions, state of the country")
		main.analysis._start("", main.analysis._order_open().map(func(id): return [id, main.analysis._measures[id]["start"]]), false)
		await _walk(main, "find regions, every measure")
		for r in main.analysis.READY:
			main.analysis.start_ready(r["id"])
			await _walk(main, "find regions, " + r["id"])
		main.analysis._fill_names("zzzz")
		await _walk(main, "find regions, no town")
		main.analysis._fill_names("")
		main.analysis.clear()
		main.layout.show_page("Map views")
		main.goals._all = true
		main.goals.show_again()
		for goal in main.goals._list():
			main.goals._last = goal["title"]
			main.goals._praise = 60.0
			main.goals._fill()
			await _walk(main, "goals, " + goal["id"])
			main.goals.done[goal["id"]] = true
		main.goals._fill()
		await _walk(main, "goals, all met")
		main.goals._all = false
		main.goals.close()
	if main.run_panel != null:
		main.run_panel.open()
		await _walk(main, "run window")
		main.run_panel.close()
	if main.explain != null:
		main.explain.open_questions()
		await _walk(main, "questions of the chain of causes")
		for root_page in main.actions.api.explain_roots():
			main.explain.open(root_page["id"])
			await _walk(main, "cause " + root_page["id"])
		main.explain.close()
		main.balance.open("above:0")
		await _walk(main, "water balance")
		main.balance.close()
		main.hud.advisors.asked = true
		main.hud.refresh()
		await _walk(main, "advisors")
		main.hud.advisors.asked = false
		main.tutorial.start()
		for i in main.tutorial.STEPS.size():
			await _walk(main, "guided tour, step %d" % (i + 1))
			main.tutorial.skip_step()
	if main.climate_panel != null and main.climate_panel.available():
		main.climate_panel.open()
		await _walk(main, "climate window")
		main.climate_panel.toggle()
	if main.saves != null:
		await _walk_saves(main)
	main.hud.toggle_about()
	await _walk(main, "About window")
	main.hud.toggle_about()
	if main.news != null and main.actions.api.news_count() > 0:
		main.news.open_page(-1)
		await _walk(main, "newspaper")
		main.news.open_archive()
		await _walk(main, "newspaper archive")
		main.news.close()
	main.intro.open()
	await _walk(main, "introduction")
	main.intro.close()
	# An enlarged chart (the first chart of the season report).
	var charts := root.find_children("*", "Control", true, false).filter(func(c): return c.has_method("open_enlarged") and c.is_visible_in_tree())
	if not charts.is_empty():
		charts[0].open_enlarged()
		await _walk(main, "enlarged chart")
	_finish("")


## The windows of the saved campaigns and the start screen, with the saves in a folder of their own.
func _walk_saves(main: Node) -> void:
	var dir := ProjectSettings.globalize_path("user://theme-check-saves")
	OS.set_environment(Store.FOLDER_ENV, dir)
	main.saves.open("save")
	main.saves._save_new()
	await _walk(main, "save window")
	main.saves._save_new()
	await _walk(main, "save window, overwrite question")
	main.saves.open("load")
	await _walk(main, "load window")
	for path in main.saves._list._cards:
		main.saves._list.ask_load(path)
	await _walk(main, "load window, question")
	main.saves.close()
	var start = StartScreen.new()
	root.add_child(start)
	start.setup("Start screen check", DataPaths.package_dir())
	await _walk(main, "start screen")
	start.show_saves()
	await _walk(main, "start screen, saves")
	for page in ["campaign", "scenario", "sandbox"]:
		start.show_modes(page)
		await _walk(main, "start screen, new game, " + page)
	start.free()
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)
	OS.set_environment(Store.FOLDER_ENV, "")


## The weather of the season with a hazard of every kind on the map: such events are rare in a short game.
func _walk_weather(main: Node) -> void:
	var weather = main.weather
	if not weather.start(false):
		failures.append("weather: the season has no playback")
		return
	var unit := 0
	var at: Vector3 = main.views.focus_point(PackedInt32Array([unit]))
	var events := []
	for kind in weather.EVENT_NAMES:
		events.append({"kind": kind, "unit": unit, "day": 0, "hour": -1, "x": at.x, "z": at.z})
	weather._data["events"] = events
	weather._elapsed = weather._event_second(events[0]) + 0.3
	weather._apply(1.0)
	if weather._marks.items.size() != events.size():
		failures.append("weather: %d marks for %d events" % [weather._marks.items.size(), events.size()])
	await _walk(main, "weather with events")
	weather.stop()


func _finish(problem: String) -> void:
	if problem != "":
		failures.append(problem)
	# Free the game before quitting, so nothing leaks at exit.
	for child in root.get_children():
		child.queue_free()
	for i in 4:
		await process_frame
	if failures.is_empty():
		print("THEME CHECK OK")
		quit(0)
	else:
		printerr("THEME CHECK FAIL:\n" + "\n".join(failures.slice(0, 40)) + ("\n... %d more" % (failures.size() - 40) if failures.size() > 40 else ""))
		quit(1)


## Static part: the scripts of the interface use no literals for looks.
func _check_scripts() -> void:
	var literal := RegEx.create_from_string("Color\\(\\s*([0-9.]|\"#)|StyleBoxFlat\\.new\\(\\)|ThemeDB\\.fallback_font")
	for file in DirAccess.get_files_at("res://scripts"):
		if not file.ends_with(".gd") or file in EXEMPT or file.ends_with("_checks.gd") or file.begins_with("smoke"):
			continue
		var lines := FileAccess.get_file_as_string("res://scripts/" + file).split("\n")
		for i in lines.size():
			var line: String = lines[i]
			if line.strip_edges().begins_with("#") or "# ink: data" in line:
				continue
			if literal.search(line) != null:
				failures.append("%s:%d: a literal colour, box or font instead of a style.gd token: %s" % [file, i + 1, line.strip_edges()])


## Runtime part: every visible control of the tree after a few frames.
func _walk(main: Node, state: String) -> void:
	for i in 3:
		await process_frame
	var seen := {}
	for node in root.find_children("*", "Control", true, false):
		var c := node as Control
		if not c.is_visible_in_tree():
			continue
		var where := "%s: %s" % [state, _short_path(c)]
		for name in COLOR_NAMES:
			if c.has_theme_color_override(name) and not Style.is_token(c.get_theme_color(name)):
				_fail(seen, where, "colour %s %s is not a token" % [name, c.get_theme_color(name).to_html()])
		if c.has_theme_font_override("font") and not _fonts.has(_font_key(c.get_theme_font("font"))):
			_fail(seen, where, "font override outside the design's fonts")
		for name in BOX_NAMES:
			if c.has_theme_stylebox_override(name):
				var box := c.get_theme_stylebox(name)
				if not (box is StyleBoxEmpty or box.get_script() == InkBox or box is StyleBoxTexture):
					_fail(seen, where, "box %s is a %s, not an ink box of style.gd" % [name, box.get_class()])
		if c.has_method("label_problems"):
			var problems: PackedStringArray = c.label_problems()
			if not problems.is_empty():
				_fail(seen, where, "chart without labelled axes: " + ", ".join(problems))
			if not c.get("enlargeable"):
				_fail(seen, where, "chart that does not open enlarged on a click")
		if (c is Label or c is Button) and _ascii_units.search(str(c.get("text"))) != null:
			_fail(seen, where, "unit in the model's ASCII form (use Style.text or Style.units): " + str(c.get("text")).left(60))
		if (c is Label or c is Button) and state != "About window":
			var term := _jargon.search(str(c.get("text")))
			if term != null:
				_fail(seen, where, "expert term \"%s\" in the player's text (plain words, the term in a tooltip): %s" % [term.get_string(), str(c.get("text")).left(80)])
	if main.get("layout") != null and main.layout.top_bar != null and main.layout.top_bar.size.y > TOP_BAR_MAX:
		_fail(seen, state, "the top bar wraps to a second row (%.0f px high)" % main.layout.top_bar.size.y)
	var legend = main.views.get("_legend_panel") if main.get("views") != null else null
	if legend != null and legend.is_visible_in_tree() and legend.size.y > LEGEND_MAX:
		_fail(seen, state, "the map legend is %.0f px high and covers the map (fold its classes)" % legend.size.y)


## The inspector of every view (unit 0 and the unit in focus) leads with the view's value: never the
## rock of the unit (geology and groundwater views only) nor the health figures (health, quality and
## bacteria views only).
func _check_inspector_leads(main: Node) -> void:
	var sim = main.sim
	for id in main.views._ids:
		var info: Dictionary = sim.view_info(id)
		if info.is_empty() or not info.get("available", true):
			continue
		for unit in [0, maxi(main.views.selected_unit, 0)]:
			var rows: Array = sim.view_inspect(id, unit).get("rows", [])
			for r in rows:
				var term := _jargon.search(str(r[1]))
				if term != null:
					failures.append("inspector of view %s: expert term \"%s\" in row %s: %s" % [id, term.get_string(), r[0], str(r[1]).left(80)])
			var lead := ""
			for r in rows:
				if r[0] != "Unit":
					lead = r[0]
					break
			if lead == "Rock" and not id in ["geology", "groundwater"]:
				failures.append("inspector of view %s leads with the rock of the unit" % id)
			if lead.begins_with("Health") and not id in ["health", "quality", "bacteria"]:
				failures.append("inspector of view %s leads with the health figures" % id)
			if id != "terrain" and lead == "":
				failures.append("inspector of view %s has no lead row" % id)


func _fail(seen: Dictionary, where: String, what: String) -> void:
	var key := where.get_slice(": ", 1) + what
	if seen.has(key):
		return
	seen[key] = true
	failures.append("%s: %s" % [where, what])


func _short_path(c: Control) -> String:
	var parts := PackedStringArray()
	var n: Node = c
	while n != null and n != root and parts.size() < 4:
		parts.insert(0, "%s(%s)" % [n.name, n.get_class()] if n == c else str(n.name))
		n = n.get_parent()
	if c is Label or c is Button:
		parts.append("\"%s\"" % str(c.get("text")).left(30))
	return "/".join(parts)


static func _font_key(f: Font) -> String:
	if f == null:
		return ""
	if f is FontVariation:
		return "variation:" + _font_key((f as FontVariation).base_font) + ":%d" % (f as FontVariation).spacing_glyph
	return f.resource_path
