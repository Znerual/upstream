extends Node
## First goals (docs/modules/explain.md): after the tour, or instead of it, a short list of things worth
## doing in the first ten seasons. A card below the left dock names the next one, says why it matters, and
## "Show me" opens the place where it is done. A goal is met by what the player does, in any order; nothing
## depends on it and the card can be closed (the tray "Menu" brings it back).
##
## UPSTREAM_GOALS=1 shows them in automated runs.

const Style := preload("res://scripts/style.gd")
const Audio := preload("res://scripts/audio.gd")
const MapDetail := preload("res://scripts/map_detail.gd")

const ENV_VAR := "UPSTREAM_GOALS"
## `tool`: the goal is left out when the map does not offer that tool.
const GOALS := [
	{"id": "look", "title": "Find the region that needs you most",
		"text": "Open Find, choose Too little water and click the first region of the list."},
	{"id": "supply", "title": "Bring water to a dry region",
		"text": "Order wells, a reservoir or a pipeline. Preview effect shows what changes before you pay."},
	{"id": "treat", "title": "Make the tap water safe",
		"text": "A plant cleans the water of a whole town. Begin where most people drink untreated water."},
	{"id": "research", "title": "Learn to measure",
		"text": "Start Rain gauges or Stream gauges in Research. Without them you steer blind."},
	{"id": "station", "title": "Put up your first station",
		"text": "Build, then Station. From then on the map knows this river or this rain."},
	{"id": "law", "title": "Pass a law",
		"text": "Laws cost influence and work slowly, but they work everywhere at once."},
	{"id": "flood", "tool": "flood_protection", "title": "Protect a town from floods",
		"text": "Levees protect people at once. A floodplain given back helps everybody downstream."},
	{"id": "delivered", "title": "Deliver 95 % of the water",
		"text": "Supply shows who went short last season, and why."},
	{"id": "approval", "title": "Bring the approval to 50",
		"text": "Below 50 the next election can be lost. Click Approval in the top bar to see how it moves."},
]
const SUPPLY_KINDS := ["well", "reservoir", "pipeline", "desalination"]
const FLOOD_KINDS := ["flood_protection", "floodplain_restoration", "retention_polder", "storm_retention", "storm_unsealing", "sewer_separation"]

var main  # main.gd
var on := false
var done := {}  # id -> true

var _panel: PanelContainer
var _box: VBoxContainer
var _clock := 0.0
var _last := ""  # title of the goal met a moment ago
var _praise := 0.0  # seconds it still shows
var _all := false  # the whole list is open
var _chosen := 0  # regions chosen from the list of the search before the goals began
var _owned := 0  # research finished before the goals began


func setup(p_main) -> void:
	main = p_main
	_panel = PanelContainer.new()
	_panel.visible = false
	main.layout.left_foot.add_child(_panel)
	_box = VBoxContainer.new()
	_box.add_theme_constant_override("separation", Style.SPACE_1)
	_panel.add_child(_box)
	set_process(false)


## Shows the goals once the tour or the introduction is over; automated runs only on request.
func begin() -> void:
	if MapDetail.interactive() or OS.get_environment(ENV_VAR) == "1":
		show_again()


func show_again() -> void:
	if not on:
		_chosen = main.analysis.chosen
		_owned = main.sim.owned_nodes().size()
	on = true
	refresh()


func close() -> void:
	on = false
	refresh()


func save_state() -> Dictionary:
	return {"on": on, "done": done, "owned": _owned}


func restore_state(state: Dictionary) -> void:
	on = state.get("on", false)
	done = state.get("done", {})
	_owned = state.get("owned", 0)
	_chosen = main.analysis.chosen
	refresh()


func _list() -> Array:
	return GOALS.filter(func(g): return not g.has("tool") or main.actions.tool_available(g["tool"]))


func next_goal() -> Dictionary:
	for g in _list():
		if not done.has(g["id"]):
			return g
	return {}


func refresh() -> void:
	_panel.visible = on
	set_process(on)
	if on:
		_look()
		_fill()


func _process(delta: float) -> void:
	_clock += delta
	if _praise > 0.0:
		_praise -= delta
		if _praise <= 0.0:
			_fill()
	if _clock < 0.5:
		return
	_clock = 0.0
	if _look():
		_fill()


## Notes the goals met since the last look; true when there is a new one.
func _look() -> bool:
	var news := false
	for g in _list():
		if not done.has(g["id"]) and _met(g["id"]):
			done[g["id"]] = true
			news = true
			_last = g["title"]
			_praise = 8.0
	if news and _clock == 0.0:
		Audio.cue("stamp")
	return news


func _met(id: String) -> bool:
	var api = main.actions.api
	match id:
		"look":
			return main.analysis.chosen > _chosen and main.analysis.active()
		"supply":
			return _ordered(SUPPLY_KINDS)
		"treat":
			return _ordered(["treatment_plant"])
		"research":
			return main.sim.owned_nodes().size() > _owned or api.research_list().any(func(r): return r.get("planned", false) or r.get("in_progress", false))
		"station":
			return int(api.treasury().get("stations", 0)) > 0 or _ordered(["monitoring"])
		"law":
			return api.policies().any(func(p): return p["planned"])
		"flood":
			return _ordered(FLOOD_KINDS)
		"delivered":
			return main.sim.has_report() and float(api.outcome().get("reliability", 0.0)) >= 0.95
		"approval":
			return main.sim.has_report() and float(api.treasury().get("approval", 0.0)) >= 50.0
	return false


func _ordered(kinds: Array) -> bool:
	return main.actions.api.projects().any(func(p): return p["kind"] in kinds)


## Opens the place where a goal is met.
func show_me(id: String) -> void:
	var find = main.analysis
	main.hud.hide_summary()
	match id:
		"look":
			find.clear()
			find.open()
		"supply":
			_start_at("thirst", "tool:wells")
		"treat":
			_start_at("untreated", "tool:treatment")
		"flood":
			_start_at("flood", "tool:flood_protection")
		"research", "law":
			main.action_panels.open_window(id)
		"station":
			main.explain.open_target("tool:station")
		"delivered":
			main.action_panels.open_window("supply")
		"approval":
			main.action_panels.open_window("politics")


## A ready search, its worst region, and the tool there.
func _start_at(search: String, target: String) -> void:
	var find = main.analysis
	find.open()
	find.start_ready(search)
	var at := PackedInt32Array()
	if not find.found().is_empty():
		at.append(find.found()[0])
		find.choose(at[0])
	main.explain.open_target(target, at)


func _fill() -> void:
	for child in _box.get_children():
		_box.remove_child(child)
		child.queue_free()
	var list := _list()
	var met := list.filter(func(g): return done.has(g["id"])).size()
	var head := HBoxContainer.new()
	_box.add_child(head)
	var kicker := Style.text(head, "First goals, %d of %d done" % [met, list.size()], "kicker", true)
	kicker.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var shut := _button(head, "✕", close, "QuietButton")
	shut.tooltip_text = "Close the goals. Menu, First goals brings them back."
	if _praise > 0.0:
		Style.text(_box, "✓ Done: %s" % _last, "data", true)
	var g := next_goal()
	if g.is_empty():
		Style.text(_box, "You know how it works", "title", true)
		Style.text(_box, "All first goals are met. The campaign runs to its end; the season report tells you what matters next.", "small", true)
	else:
		var title := Style.text(_box, g["title"], "title", true)
		title.add_theme_font_size_override("font_size", 17)
		Style.text(_box, g["text"], "small", true)
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", Style.SPACE_2)
		_box.add_child(row)
		_button(row, "Show me", func(): show_me(g["id"]))
		_button(row, "Hide the list" if _all else "All goals", func():
			_all = not _all
			_fill.call_deferred(), "LinkLikeButton")
	if _all:
		for entry in list:
			var ok: bool = done.has(entry["id"])
			Style.text(_box, ("✓ " if ok else "○ ") + entry["title"], "small", true, Style.INK_3 if ok else Style.INK)


func _button(parent: Control, text: String, callback: Callable, variation := "") -> Button:
	var b := Button.new()
	b.theme_type_variation = variation
	b.text = text
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(func(): callback.call_deferred())
	parent.add_child(b)
	return b
