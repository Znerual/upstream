extends "res://scripts/theme_checks.gd"
## Check of a translation (docs/modules/language.md): walks the states of theme_checks.gd in the
## language of UPSTREAM_LANG (de without it) and prints LANGUAGE CHECK OK or LANGUAGE CHECK FAIL.
##   godot --headless --path frontend -s res://scripts/language_checks.gd
##
## 1. Every text a control was given, with its tooltip, is translated in full: what the catalogue
##    could not read is listed with the part that stayed English.
## 2. No text is cut off: no line of a label or button wider than its place, nothing outside its panel
##    or the window, no scroll bar from side to side, the top bar in two rows at most, the legend not too high.
## 3. The language changes in the running game: the labels take the widths of English and then those of the
##    translation again.
## UPSTREAM_LANG_REPORT=FILE writes the whole list to a file.

const Language := preload("res://scripts/language.gd")
const Continent := preload("res://scripts/continent.gd")
## Pixels by which a text may pass its place (rounding, the outline of the hand-drawn boxes).
const SLACK := 3.0
## Texts that are English on purpose: proper names of data sets, people and works, and technical paths.
const ENGLISH := "res://lang/english.txt"

var _misses := {}
var _allowed := []
var _seen := []


func _initialize() -> void:
	if OS.get_environment(Language.ENV_VAR) == "":
		OS.set_environment(Language.ENV_VAR, "de")
	Language.setup()
	if FileAccess.file_exists(ENGLISH):
		for line in FileAccess.get_file_as_string(ENGLISH).split("\n"):
			if line != "" and not line.begins_with("# "):
				_allowed.append(RegEx.create_from_string(line))
	super()


## The design is checked in English by theme_checks.gd.
func _check_scripts() -> void:
	pass


func _check_inspector_leads(main: Node) -> void:
	# The inspector of every open view is read for its text alone.
	for id in main.views._ids:
		for unit in [0, maxi(main.views.selected_unit, 0)]:
			for r in main.sim.view_inspect(id, unit).get("rows", []):
				for cell in r:
					if cell is String:
						Language.text(cell)
	_collect("inspector")


func _walk(main: Node, state: String) -> void:
	for i in 3:
		await process_frame
	var seen := {}
	var screen := Rect2(Vector2.ZERO, Vector2(root.size)).grow(SLACK)
	for node in root.find_children("*", "Control", true, false):
		var c := node as Control
		if not c.is_visible_in_tree():
			continue
		if c.tooltip_text != "":
			Language.text(c.tooltip_text)
		var where := "%s: %s" % [state, _short_path(c)]
		if c is ScrollContainer and (c as ScrollContainer).get_h_scroll_bar().visible:
			_fail(seen, where, "scrolls from side to side")
		if not (c is Label or c is Button) or str(c.get("text")) == "":
			continue
		var rect := c.get_global_rect()
		var line := _cut(c)
		if line != "":
			_fail(seen, where, "cut off: " + line)
		var place := _place(c)
		if place == null:
			if rect.position.x < screen.position.x or rect.end.x > screen.end.x:
				_fail(seen, where, "outside the window (%s)" % rect)
		else:
			var frame := (place as Control).get_global_rect().grow(SLACK)
			if rect.position.x < frame.position.x or rect.end.x > frame.end.x:
				_fail(seen, where, "wider than its panel %s (%s in %s)" % [place.name, rect, frame])
	for child in root.find_children("*", "PanelContainer", true, false):
		var p := child as Control
		if p.is_visible_in_tree() and _place(p) == null and not screen.encloses(p.get_global_rect()) and p.get_global_rect().size.x > 0.0:
			_fail(seen, "%s: %s" % [state, _short_path(p)], "panel outside the window (%s)" % p.get_global_rect())
	if main.get("layout") != null and main.layout.top_bar != null and main.layout.top_bar.size.y > TOP_BAR_MAX:
		_fail(seen, state + ": top bar", "more than two rows (%.0f px high)" % main.layout.top_bar.size.y)
	var legend = main.views.get("_legend_panel") if main.get("views") != null else null
	if legend != null and legend.is_visible_in_tree() and legend.size.y > LEGEND_MAX:
		_fail(seen, state + ": legend", "%.0f px high" % legend.size.y)
	_collect(state)


## The text of a label or button that does not fit its place, "" when it fits.
func _cut(c: Control) -> String:
	if c is Label:
		var l := c as Label
		if l.max_lines_visible >= 0 and l.get_line_count() > l.max_lines_visible:
			return str(l.atr(l.text))
		if l.clip_text or l.text_overrun_behavior != TextServer.OVERRUN_NO_TRIMMING:
			if l.autowrap_mode == TextServer.AUTOWRAP_OFF:
				var font := l.get_theme_font("font")
				for line in str(l.atr(l.text)).split("\n"):
					if font.get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, l.get_theme_font_size("font_size")).x > l.size.x + SLACK:
						return line
	elif c is Button:
		var b := c as Button
		# A long headline may end in "..." when its tooltip has the whole text.
		if b.tooltip_text != "" and b.text.ends_with(b.tooltip_text):
			return ""
		if b.clip_text or b.text_overrun_behavior != TextServer.OVERRUN_NO_TRIMMING:
			var box := b.get_theme_stylebox("normal")
			var width := b.get_theme_font("font").get_string_size(b.atr(b.text), HORIZONTAL_ALIGNMENT_LEFT, -1, b.get_theme_font_size("font_size")).x
			if b.autowrap_mode == TextServer.AUTOWRAP_OFF and width + box.get_minimum_size().x > b.size.x + SLACK:
				return str(b.atr(b.text))
	return ""


## The panel or scroll area that holds `c`, null for the window itself.
func _place(c: Control) -> Node:
	var n := c.get_parent()
	while n != null and n != root:
		if n is PanelContainer or n is ScrollContainer:
			return n
		n = n.get_parent()
	return null


func _collect(state: String) -> void:
	var catalogue := Language.catalogue()
	if catalogue == null:
		return
	for miss in catalogue.take_misses():
		if not _misses.has(miss) and not _allowed.any(func(r): return r.search(miss.get_slice("  =>  ", 0)) != null):
			_misses[miss] = state


## Widths of the visible labels of one line, after the layout of the present language; their names and texts go to `_seen`.
func _widths() -> Array:
	for i in 3:
		await process_frame
	var labels := root.find_children("*", "Label", true, false) \
		.filter(func(c): return c.is_visible_in_tree() and c.autowrap_mode == TextServer.AUTOWRAP_OFF)
	_seen = labels.map(func(c): return "%s '%s' %.0f px" % [_short_path(c), c.text, c.get_minimum_size().x])
	return labels.map(func(c): return c.get_minimum_size().x)


func _check_switch() -> void:
	var language := Language.current()
	# The date of the weather on the map runs on and would change its width by itself.
	for main in root.get_children():
		if main.get("weather") != null:
			main.weather.stop()
		# A note on the map ("no tables of the economy") goes by the clock after some seconds, also between two measures.
		if main.get("saves") != null:
			main.saves._notice.visible = false
	var before: Array = await _widths()
	var seen_before := _seen
	Language._apply(Language.SOURCE)
	var english: Array = await _widths()
	_check_places()
	Language._apply(language)
	var after: Array = await _widths()
	_check_places()
	if english == before:
		failures.append("the labels did not change to English in the running game")
	if after != before:
		var gone := seen_before.filter(func(l): return l not in _seen)
		var new := _seen.filter(func(l): return l not in seen_before)
		failures.append("the labels did not change back to %s in the running game: before %s, after %s" % [language, gone, new])


## The names on the map: the continent around it follows the language, and a town of the package that has a German name of its
## own there (Munich, München) has an entry.
func _check_places() -> void:
	for node in root.find_children("*", "Node3D", true, false):
		if node.get_script() != Continent:
			continue
		for n in node.names:
			var entry: Dictionary = n["entry"]
			if n["label"].text != node._text(entry):
				failures.append("the map keeps the name %s in %s" % [n["label"].text, Language.current()])
			if Language.current() == "de" and entry["kind"] == "city" and entry["en"] != entry["de"] and Language._names.has(entry["en"]) and Language.text(entry["en"]) == entry["en"]:
				failures.append("the town %s has no entry (%s)" % [entry["en"], entry["de"]])


func _finish(problem: String) -> void:
	_collect("end")
	if problem != "":
		failures.append(problem)
	elif Language.current() != Language.SOURCE:
		await _check_switch()
	for child in root.get_children():
		child.queue_free()
	for i in 4:
		await process_frame
	for miss in _misses:
		failures.append("not translated in full (%s): %s" % [_misses[miss], miss.replace("\n", "\\n")])
	var report := OS.get_environment("UPSTREAM_LANG_REPORT")
	if report != "":
		FileAccess.open(report, FileAccess.WRITE).store_string("\n".join(failures) + "\n")
	if failures.is_empty():
		print("LANGUAGE CHECK OK")
		quit(0)
	else:
		printerr("LANGUAGE CHECK FAIL: %d\n" % failures.size() + "\n".join(failures.slice(0, 40)))
		quit(1)
