extends Node
## The run in play (docs/modules/modes.md): the strip at the head of the Season page (mode, progress,
## objectives) and the Run window, which is the debrief once the run has ended: what happened and why,
## the score and its parts over time, the decisions with their previewed and actual effect, and what
## stayed hidden. Data from `UpstreamActions.run_status` and `.debrief`.
##
## UPSTREAM_PANEL=run opens the window in a screenshot run, UPSTREAM_PANEL=run_end scrolled to the end.

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Chart := preload("res://scripts/chart.gd")
const ModeScreen := preload("res://scripts/mode_screen.gd")

const ROLE_TEXT := {
	"junior": "Junior partner: laws on water supply and water rights, motions for all others.",
	"minority": "You govern without a majority: every law costs more political capital.",
}
const FALLEN_TEXT := "Laws that other governments took back"
const GOVERNMENTS_TEXT := "Who governed"
## Lines of a list before it is folded.
const MAX_DECISIONS := 12

var api  # UpstreamActions
var layout  # layout.gd
var _strip: VBoxContainer
var _window: PanelContainer
var _body: VBoxContainer
var _title: Label
var _subtitle: Label
var _actions: HBoxContainer
var _all_decisions := false

signal free_play_started
signal new_run_requested


## `page` is the Season page of the right dock (hud.gd); the strip goes to its head.
func setup(p_api, p_layout, page: VBoxContainer) -> void:
	api = p_api
	layout = p_layout
	_strip = VBoxContainer.new()
	_strip.add_theme_constant_override("separation", Style.SPACE_1)
	page.add_child(_strip)
	page.move_child(_strip, 0)
	_window = layout.add_window(Vector2(900, 660), Style.PAPER)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", Style.SPACE_2)
	_window.add_child(outer)
	var header := HBoxContainer.new()
	outer.add_child(header)
	var names := VBoxContainer.new()
	names.add_theme_constant_override("separation", 0)
	names.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(names)
	_title = Style.text(names, "", "display", true)
	_subtitle = Style.text(names, "", "small", true)
	_actions = HBoxContainer.new()
	_actions.add_theme_constant_override("separation", Style.SPACE_2)
	_actions.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	header.add_child(_actions)
	Style.rule(outer, Style.HAIRLINE, Style.INK)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(scroll)
	var margin := MarginContainer.new()
	margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	margin.add_theme_constant_override("margin_right", Style.SPACE_3)
	scroll.add_child(margin)
	_body = VBoxContainer.new()
	_body.add_theme_constant_override("separation", Style.SPACE_2)
	margin.add_child(_body)
	_window.set_meta("scroll", scroll)


func ended() -> bool:
	return api.run_status().get("phase", "") == "ended"


## "Campaign to 2100", "Scenario: ..." or "Sandbox".
static func run_name(s: Dictionary) -> String:
	if s.get("phase", "") == "free_play":
		return "Free play, no score"
	match s.get("mode", ""):
		"scenario":
			return "Scenario: %s" % s["title"]
		"sandbox":
			return "Sandbox, no score"
	return "Campaign to %d" % s.get("end_year", 0)


func refresh() -> void:
	_clear(_strip)
	var s: Dictionary = api.run_status()
	if s.is_empty():
		return
	var head := HBoxContainer.new()
	_strip.add_child(head)
	var free: bool = s["mode"] == "sandbox" or s["phase"] == "free_play"
	var name := Style.text(head, run_name(s), "kicker", true, Style.CAUTION if free else Style.INK_2)
	name.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var open_button := Button.new()
	open_button.theme_type_variation = "LinkLikeButton"
	open_button.text = "Debrief" if s["phase"] == "ended" else "Details"
	open_button.pressed.connect(open)
	head.add_child(open_button)
	if not free:
		var bar := Progress.new()
		bar.fraction = s["progress"]
		_strip.add_child(bar)
		var left: int = s["seasons_left"]
		Style.text(_strip, "The run is over." if s["phase"] == "ended" else "%d season%s left, to autumn %d" % [left, "" if left == 1 else "s", s["end_year"]], "small")
		if s["administers"] and s["role"] in ["junior", "minority"] and s["phase"] == "playing":
			Style.text(_strip, ROLE_TEXT[s["role"]], "small", true)
		if not s["administers"] and s["phase"] == "playing":
			Style.text(_strip, "The government runs the water administration. You propose laws and campaign (window Politics).", "small", true, Style.CAUTION)
		elif s["in_opposition"] and s["phase"] == "playing":
			var until: int = s["next_election_year"]
			Style.text(_strip, "In opposition: laws only by motions" + (", next election before spring %d." % until if until > 0 else " to the end of the run."), "small", true, Style.CAUTION)
	for o in s["objectives"]:
		_objective(_strip, o, s["phase"] == "ended")
	Style.rule(_strip)


## The water of the country in the seasons with and without the player's administration.
func _office(parts: Array) -> void:
	Style.text(_body, "Who ran the water administration", "label")
	var grid := GridContainer.new()
	grid.columns = 5
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	_body.add_child(grid)
	for word in ["", "Seasons", "Safe drinking water", "State of the rivers", "Debt (or reserve) of the water fund, share of the output"]:
		Style.text(grid, word, "small")
	for x in parts:
		Style.text(grid, "Your party" if x["yours"] else "Other governments", "label")
		for word in ["%d" % x["seasons"], "%.1f %%" % x["safe_percent"], "%.2f" % x["ecology"], "%.2f %%" % x["debt_percent"] if x["debt_percent"] >= 0.0 else "%.2f %% in reserve" % -x["debt_percent"]]:
			Style.text(grid, word, "small")
	Style.text(_body, "The score judges the water of the country in all seasons.", "small", true)


## One objective: its text, and where it stands.
func _objective(parent: Control, o: Dictionary, over: bool) -> void:
	var word: String = ("met" if o["met"] else "missed") if over else ("on track" if o["met"] else "behind")
	if not o["known"]:
		word = "not counted yet"
	var row := VBoxContainer.new()
	row.add_theme_constant_override("separation", 0)
	parent.add_child(row)
	Style.text(row, o["text"], "body", true)
	Style.text(row, "%s %s: %s" % ["Reached" if over else "Now", o["value"], word] if o["known"] else word.capitalize(), "small", true,
		Style.INK_2 if o["met"] or not o["known"] else Style.CAUTION)


func open() -> void:
	_fill()
	_window.visible = true


func close() -> void:
	_window.visible = false


## Screenshots: the last page of the window.
func scroll_to_end() -> void:
	var scroll: ScrollContainer = _window.get_meta("scroll")
	scroll.scroll_vertical = int(scroll.get_v_scroll_bar().max_value)


func is_open() -> bool:
	return _window.visible


func _clear(node: Node) -> void:
	for c in node.get_children():
		node.remove_child(c)
		c.queue_free()


func _button(text: String, callback: Callable) -> void:
	var b := Button.new()
	b.text = text
	b.pressed.connect(callback)
	_actions.add_child(b)


func _fill() -> void:
	_clear(_body)
	_clear(_actions)
	var s: Dictionary = api.run_status()
	var d: Dictionary = api.debrief()
	if s.is_empty() or d.is_empty():
		return
	var over: bool = d["ended"]
	_title.text = d["headline"] if over else run_name(s)
	_subtitle.text = run_name(s) + ", debrief" if over else "From %d on. The debrief at the end uses the same record." % s["start_year"]
	if s["phase"] == "ended" and d["lost"] == "":
		_button("Play on without a score", func():
			var err: String = api.continue_free_play()
			if err == "":
				close()
				free_play_started.emit()
			else:
				push_warning(err))
	if s["phase"] == "ended":
		_button("New run", func(): new_run_requested.emit())
	_button("Close", close)
	if s["mode"] == "sandbox":
		_sandbox(s)
	if s["task"] != "":
		Style.text(_body, s["task"], "body", true)
	if over and not d["causes"].is_empty():
		_head("Why it ended" if d["lost"] != "" else "What was missed")
		var box := PanelContainer.new()
		box.add_theme_stylebox_override("panel", Style.story_box(Style.Level.CRITICAL if d["lost"] != "" else Style.Level.CAUTION))
		_body.add_child(box)
		var lines := VBoxContainer.new()
		box.add_child(lines)
		for line in d["causes"]:
			Style.text(lines, line, "body", true)
	if not d["objectives"].is_empty():
		_head("Objectives")
		for o in d["objectives"]:
			_objective(_body, o, over)
	if s["mode"] != "sandbox":
		_score(d, over)
	_charts(d)
	if not d["events"].is_empty():
		_head("What happened")
		for e in d["events"]:
			_dated(e["when"], e["text"])
	_decisions(d["decisions"])
	if over and not d["violations"].is_empty():
		_head("What you never saw")
		for line in d["violations"]:
			Style.text(_body, line, "body", true)


## Head of a section of the window, with air above all but the first.
func _head(text: String) -> void:
	if _body.get_child_count() > 0:
		Style.gap(_body, Style.SPACE_2)
	Style.text(_body, text, "title")


func _dated(when: String, text: String) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	_body.add_child(row)
	var date := Style.text(row, when.capitalize(), "label")
	date.custom_minimum_size = Vector2(110, 0)
	date.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	Style.text(row, text, "body", true)


# ---------------------------------------------------------------------------------------------
# Score
# ---------------------------------------------------------------------------------------------

func _score(d: Dictionary, over: bool) -> void:
	_head("Score" if over else "Score so far")
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", Style.SPACE_4)
	_body.add_child(head)
	Style.text(head, "%.0f of 100" % d["points"], "figure").size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var words := VBoxContainer.new()
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	words.alignment = BoxContainer.ALIGNMENT_CENTER
	head.add_child(words)
	if over and d["lost"] != "":
		Style.text(words, "For the seasons you played. Only a completed run gets a grade.", "small", true)
	if d.has("grade"):
		Style.text(words, d["grade"], "title")
		Style.text(words, d["grade_text"], "small", true)
	if d.has("passive_points") and over and d["lost"] == "":
		Style.text(words, "For comparison on this map: %.0f points without any decision, %.0f with a simple steady plan." % [d["passive_points"], d["played_points"]], "small", true)
	var out: int = d["opposition_seasons"]
	if d.has("office"):
		_office(d["office"])
	elif out > 0:
		Style.text(_body, "%d of the %d seasons were played in opposition, with laws only by motions." % [out, d["series"]["t"].size()], "small", true)
	var grid := GridContainer.new()
	grid.columns = 4
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	grid.add_theme_constant_override("v_separation", Style.SPACE_2)
	_body.add_child(grid)
	for c in d["components"]:
		Style.text(grid, c["name"], "label")
		var bar := Progress.new()
		bar.fraction = c["value"]
		bar.custom_minimum_size = Vector2(200, 10)
		bar.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		grid.add_child(bar)
		Style.text(grid, "%.0f of %.0f points" % [c["points"], c["weight"]], "data")
		Style.text(grid, c["detail"], "small", true)
	for part in [["governments", GOVERNMENTS_TEXT], ["fallen", FALLEN_TEXT]]:
		_politics_lines(d[part[0]], part[1])


## Who governed when, and the laws that other governments took back; nothing with simple elections.
func _politics_lines(list: Array, head: String) -> void:
	if list.is_empty():
		return
	Style.gap(_body, Style.SPACE_1)
	Style.text(_body, head, "title")
	for x in list:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", Style.SPACE_3)
		_body.add_child(row)
		Style.text(row, String(x["when"]).capitalize(), "small").custom_minimum_size = Vector2(110, 0)
		var text := Style.text(row, x["text"], "small", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL


func _charts(d: Dictionary) -> void:
	var t: PackedFloat32Array = d["series"]["t"]
	if t.size() < 2:
		return
	_head("The parts over time")
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	grid.add_theme_constant_override("v_separation", Style.SPACE_2)
	_body.add_child(grid)
	for c in [
		["safe_percent", "People with safe drinking water", "Share of the people", "%"],
		["ecology", "Ecology index of the rivers", "Index", "0 bad to 1 high"],
		["debt_percent", "Debt of the water fund (below zero: reserve)", "Debt", "% of GDP"],
		["standing", "Standing abroad", "Standing", "points of 100"],
		["approval", "Approval", "Approval", "points of 100"],
	]:
		var chart := Chart.new("Year", c[2], c[3], 150.0)
		chart.title = c[1]
		chart.whole_years = true
		chart.add_line(t, d["series"][c[0]], Style.SERIES_PLAYER)
		grid.add_child(chart)


# ---------------------------------------------------------------------------------------------
# Decisions
# ---------------------------------------------------------------------------------------------

## The decisions, those with a preview first (they can be checked against what came), then by cost.
func _decisions(list: Array) -> void:
	_head("Your decisions")
	if list.is_empty():
		Style.text(_body, "None: you built nothing and passed no law.", "body", true)
		return
	var sorted := list.duplicate()
	sorted.sort_custom(func(a, b):
		if a["outcomes"].is_empty() != b["outcomes"].is_empty():
			return b["outcomes"].is_empty()
		return a["cost_meur"] > b["cost_meur"])
	if not list.any(func(x): return not x["outcomes"].is_empty()):
		Style.text(_body, "Open the preview of an order before you place it, and the debrief compares it with what came.", "small", true)
	var count := sorted.size() if _all_decisions else mini(sorted.size(), MAX_DECISIONS)
	for x in sorted.slice(0, count):
		var cost := ", %.1f million EUR" % x["cost_meur"] if x["cost_meur"] >= 0.05 else ""
		_dated(x["when"], x["text"] + cost + (". In effect from %s." % x["in_effect"] if x["in_effect"] != "" else "."))
		for o in x["outcomes"]:
			# Figure and unit are one insert of the sentence; two side by side could not be told apart in the translation.
			var unit: String = " " + Language.text(o["unit"]) if o["unit"] != "" else ""
			var came := _num(o["actual"]) + unit
			var without := _num(o["without"])
			if _num(o["p05"]) == _num(o["p95"]):
				_dated("", "%s in %s: expected %s (without it %s), came out at %s." % [o["label"], o["when"], _num(o["p50"]) + unit, without, came])
				continue
			_dated("", "%s in %s: expected %s to %s (without it %s), came out at %s. %s" % [
				o["label"], o["when"], _num(o["p05"]), _num(o["p95"]) + unit, without, came,
				"Within the preview." if o["inside"] else "Outside the preview."])
	if sorted.size() > count:
		var more := Button.new()
		more.theme_type_variation = "LinkLikeButton"
		more.text = "Show all %d decisions" % sorted.size()
		more.pressed.connect(func():
			_all_decisions = true
			_fill())
		_body.add_child(more)


static func _num(v: float) -> String:
	if absf(v) >= 100.0:
		return Style.grouped(v)
	if absf(v) >= 0.0001 and absf(v) < 0.1:
		return "%.4f" % v
	return "%.1f" % v if absf(v) >= 10.0 else "%.2f" % v


# ---------------------------------------------------------------------------------------------
# Sandbox levers
# ---------------------------------------------------------------------------------------------

func _sandbox(s: Dictionary) -> void:
	_head("Levers")
	Style.text(_body, "A change counts from the next season on.", "small", true)
	var levers: Dictionary = s["levers"].duplicate()
	var send := func(): api.set_sandbox_levers(levers)
	var range_of: Dictionary = s["sandbox"]
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	_body.add_child(grid)
	ModeScreen.lever_slider(grid, "Extra warming", range_of["warming_min_k"], range_of["warming_max_k"], ModeScreen.WARMING_STEP, levers["warming_k"],
		func(v): return "%+.1f °C" % v, func(v):
			levers["warming_k"] = v
			send.call())
	ModeScreen.lever_slider(grid, "Water demand", range_of["demand_min"], range_of["demand_max"], ModeScreen.DEMAND_STEP, levers["demand_factor"],
		func(v): return "%.2f times" % v, func(v):
			levers["demand_factor"] = v
			send.call())
	if not range_of["amoc"].is_empty():
		ModeScreen.amoc_lever(_body, grid, range_of["amoc"], levers, range_of["coming_year"], range_of["amoc_begun"], send)
	for c in [["free_money", "Free money"], ["free_capital", "Free political capital"]]:
		var check := CheckBox.new()
		check.text = c[1]
		check.button_pressed = levers[c[0]]
		var key: String = c[0]
		check.toggled.connect(func(on):
			levers[key] = on
			send.call())
		_body.add_child(check)


## A thin ink bar: a share of a whole.
class Progress:
	extends Control

	var fraction := 0.0

	func _init() -> void:
		custom_minimum_size = Vector2(0, 8)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		draw_rect(Rect2(Vector2.ZERO, size), Style.PAPER_DEEP)
		draw_rect(Rect2(Vector2.ZERO, Vector2(size.x * clampf(fraction, 0.0, 1.0), size.y)), Style.INK_2)
