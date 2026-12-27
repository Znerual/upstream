extends Node
## The guided first game: short cards that explain one thing at a time and go on when the player has
## done it (docs/modules/explain.md). A card never blocks: it sits at the top of the map area, the
## whole interface stays usable, every step and the whole tour can be skipped. A pen frame marks the
## button a step talks about.
##
## The start screen offers the tour once, as a card of its own, on the smallest package; later it
## waits under New game and in the About window, where it starts on the running map. That it was
## offered is kept in `user://settings.cfg` (section `tutorial`, like map_detail.gd); the step of a
## running tour is saved with the campaign.
##
## UPSTREAM_TUTORIAL=1|<step id> starts it in automated runs (at that step).

const Style := preload("res://scripts/style.gd")
const MapDetail := preload("res://scripts/map_detail.gd")

const ENV_VAR := "UPSTREAM_TUTORIAL"
const SETTINGS := "user://settings.cfg"
## Smallest package: quick to load and to overlook.
const PACKAGE := "ybbs-opponitz"

const TEXTS := {
	"kicker": "%s · step %d of %d",
	"back": "Back",
	"skip": "Skip this step",
	"next": "Go on",
	"end": "End the tour",
	"finish": "Play on",
}
## The steps in their order: `done` is a condition of `_done` ("": read and go on), `mark` the part of the
## screen that gets the frame and the arrow (`_target`), "" for none, `task` what the player does now. A step
## whose condition holds from the start waits for "Go on".
const STEPS := [
	{"id": "welcome", "part": "The screen", "done": "", "mark": "", "title": "Your job",
		"text": "You run the water of this country. Everybody needs enough clean water, in dry years too. Rivers and groundwater must stay healthy, and the money must last."},
	{"id": "figures", "part": "The screen", "done": "", "mark": "figures", "title": "Keep an eye on these four",
		"text": "Reserve is your money. Approval below 50 can cost you the next election. Influence pays for laws. Stations measure: what nobody measures stays unknown. Click a figure to see what stands behind it."},
	{"id": "tools", "part": "The screen", "done": "", "mark": "tools", "title": "What you can do",
		"text": "Find shows where the problems are. Build puts up wells, plants and dams. Research and Law change what is possible. Everything with an outline can be clicked; the mouse shows what it does."},
	{"id": "map", "part": "The screen", "done": "unit", "mark": "", "title": "Your land",
		"text": "Drag moves the map, the wheel zooms.", "task": "Click a place on the map."},
	{"id": "place", "part": "The screen", "done": "", "mark": "right", "title": "What you know about a place",
		"text": "The Inspector tells what is known about the place you clicked. The tab Season keeps the report of the season, the tab Projects shows what is being built."},
	{"id": "views", "part": "The screen", "done": "", "mark": "left", "title": "Look at the land in another way",
		"text": "Each map view shows one thing: rivers, groundwater, water use. The small squares show how well you know it. Research and stations open the locked views."},
	{"id": "season", "part": "A season", "done": "season", "mark": "next", "title": "Time passes in seasons",
		"text": "One turn is one season. Rain falls, rivers rise, people drink.", "task": "Press Next season."},
	{"id": "report", "part": "A season", "done": "report", "mark": "right", "title": "The season report",
		"text": "The top story matters most. The report on the right has the rest.", "task": "Close the note with Dismiss or Read the season report."},
	{"id": "why", "part": "A season", "done": "why", "mark": "", "title": "Ask why",
		"text": "Every problem has causes, and every cause has a place on the map.", "task": "Press Why? under a story in the report. Then follow one of the lines."},
	{"id": "find", "part": "Find and fix", "done": "find", "mark": "find", "title": "Find the trouble",
		"text": "You do not have to click on every region. Find counts the regions with each problem.", "task": "Press Find, then one of the problems in the list."},
	{"id": "limit", "part": "Find and fix", "done": "limit", "mark": "left", "title": "Set your own limit",
		"text": "Coloured regions are beyond the limit, the darker the worse. Hatched ones are not known. You can add more measures and combine them.", "task": "Move the slider and watch the map."},
	{"id": "pick", "part": "Find and fix", "done": "pick", "mark": "left", "title": "Go there",
		"text": "The list puts the worst region first.", "task": "Click a region in the list. Is it empty? Move the slider until regions appear."},
	{"id": "wells", "part": "Find and fix", "done": "wells", "mark": "build", "title": "Build wells",
		"text": "Wells are the quickest help for a dry town. The panel below names the price.", "task": "Open Build, choose Wells and click a town on the map."},
	{"id": "preview", "part": "Find and fix", "done": "preview", "mark": "preview", "title": "Look before you pay",
		"text": "The table compares the next seasons with and without the wells.", "task": "Press Preview effect."},
	{"id": "order", "part": "Find and fix", "done": "order", "mark": "order", "title": "Give the order",
		"text": "Construction starts when the season ends. The tab Projects shows the queue.", "task": "Press Order."},
	{"id": "research", "part": "Knowledge and laws", "done": "research", "mark": "research", "title": "Knowledge comes first",
		"text": "Without stations the game tells you what it does not know.", "task": "Open Research and start Rain gauges or Stream gauges."},
	{"id": "law", "part": "Knowledge and laws", "done": "law", "mark": "law", "title": "Laws change what people do",
		"text": "A law costs influence and works only after some seasons, but it works everywhere.", "task": "Open Law, look at one of them, then close the window."},
	{"id": "wait", "part": "Knowledge and laws", "done": "season", "mark": "next", "title": "Let it happen",
		"text": "Your orders and your research begin when the season ends.", "task": "Press Next season again."},
	{"id": "station", "part": "Knowledge and laws", "done": "station", "mark": "build", "title": "Put up a station",
		"text": "From then on you know its river or its rain.", "task": "When the research is done, choose Station under Build and order one near a town. Not ready yet? Play a season or skip this."},
	{"id": "balance", "part": "Knowledge and laws", "done": "balance", "mark": "world", "title": "Where the water goes",
		"text": "Every stream of the diagram is as wide as its water. Click a place on the map to see only its catchment.", "task": "Open World, then Water balance."},
	{"id": "watch", "part": "On your own", "done": "", "mark": "", "title": "What to look out for",
		"text": "Dry summers: stores must be full before. Untreated tap water makes people ill. Debt grows by itself. Before an election the approval counts. The season report and Find tell you first."},
	{"id": "end", "part": "On your own", "done": "", "mark": "goals", "title": "It is your country now",
		"text": "Your first goals stand at the lower left, each with a button Show me. Ask Why? whenever something goes wrong."},
]

## Marks in the top bar: the card leaves room for the arrow.
const TOP_MARKS := ["next", "figures", "tools", "find", "build", "research", "law", "world"]

## The start screen asked for the tour (start_screen.gd); main.gd starts it once the map is there.
static var requested := false

signal finished

var main  # main.gd
var step := -1  # index in STEPS, -1 without a tour

var _panel: PanelContainer
var _room: Control  # space for the arrow between the card and the top bar
var _box: VBoxContainer
var _frame: PenFrame
var _from := {}  # state when the step began
var _met := false  # the condition held when the step began
var _clock := 0.0
var _causes := 0  # pages of the chain opened
var _summary_seen := false


# ---------------------------------------------------------------------------------------------
# Offer
# ---------------------------------------------------------------------------------------------

## Folder of the tour's package beside the package in `dir`; "" when it is not there.
static func package_dir(dir: String) -> String:
	if dir.get_file() == PACKAGE:
		return dir
	var path := dir.get_base_dir().path_join(PACKAGE)
	return path if FileAccess.file_exists(path.path_join("manifest.json")) else ""


static func was_offered() -> bool:
	var cfg := ConfigFile.new()
	return cfg.load(SETTINGS) == OK and bool(cfg.get_value("tutorial", "offered", false))


## Automated runs leave the player's settings alone.
static func set_offered() -> void:
	if not MapDetail.interactive():
		return
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value("tutorial", "offered", true)
	cfg.save(SETTINGS)


static func wanted() -> bool:
	return requested or OS.get_environment(ENV_VAR) not in ["", "0"]


# ---------------------------------------------------------------------------------------------
# The tour
# ---------------------------------------------------------------------------------------------

func setup(p_main) -> void:
	main = p_main
	_panel = PanelContainer.new()
	_panel.add_theme_stylebox_override("panel", Style.panel_box(Style.PAPER, Style.SPACE_3, true, Style.INK))
	_panel.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	_panel.custom_minimum_size = Vector2(430, 0)
	_panel.visible = false
	main.layout.top_slot.add_child(_panel)
	main.layout.top_slot.move_child(_panel, 0)
	_room = Control.new()
	_room.custom_minimum_size = Vector2(0, 26)
	_room.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_room.visible = false
	main.layout.top_slot.add_child(_room)
	main.layout.top_slot.move_child(_room, 0)
	_box = VBoxContainer.new()
	_box.add_theme_constant_override("separation", Style.SPACE_1)
	_panel.add_child(_box)
	var layer := CanvasLayer.new()
	layer.layer = Style.LAYER_WINDOWS
	add_child(layer)
	_frame = PenFrame.new()
	layer.add_child(_frame)
	main.explain.page_opened.connect(func(_id): _causes += 1)
	set_process(false)


func start() -> void:
	requested = false
	set_offered()
	var at := 0
	var wanted_step := OS.get_environment(ENV_VAR)
	for i in STEPS.size():
		if STEPS[i]["id"] == wanted_step:
			at = i
	_go(at)


func running() -> bool:
	return step >= 0


func stop() -> void:
	step = -1
	_panel.visible = false
	_room.visible = false
	_frame.target = null
	set_process(false)
	finished.emit()


func skip_step() -> void:
	if step + 1 < STEPS.size():
		_go(step + 1)
	else:
		stop()


func save_state() -> Dictionary:
	return {"step": STEPS[step]["id"] if running() else ""}


func restore_state(state: Dictionary) -> void:
	var id: String = state.get("step", "")
	for i in STEPS.size():
		if STEPS[i]["id"] == id:
			_go(i)


func _go(index: int) -> void:
	step = index
	_from = _state()
	_summary_seen = main.hud.summary_visible()
	_met = _done(STEPS[step]["done"])
	_frame.source = _panel
	if STEPS[step]["id"] == "place":
		main.layout.show_page("Inspector")
	elif STEPS[step]["id"] == "views":
		main.layout.show_page("Map views")
	elif STEPS[step]["id"] == "end":
		main.goals.show_again()
	_fill()
	_panel.visible = true
	_room.visible = STEPS[step]["mark"] in TOP_MARKS
	set_process(true)


func _fill() -> void:
	for child in _box.get_children():
		_box.remove_child(child)
		child.queue_free()
	var s: Dictionary = STEPS[step]
	Style.text(_box, TEXTS["kicker"] % [s["part"], step + 1, STEPS.size()], "kicker")
	Style.text(_box, s["title"], "title", true)
	Style.text(_box, s["text"], "body", true)
	if s.has("task"):
		# What to do now stands apart from what there is to know.
		var task := PanelContainer.new()
		task.add_theme_stylebox_override("panel", Style.story_box(Style.Level.NOTE))
		_box.add_child(task)
		var line := Style.text(task, s["task"], "data", true)
		line.add_theme_font_size_override("font_size", 14)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	_box.add_child(row)
	var last := step + 1 == STEPS.size()
	var read: bool = _met or s["done"] == ""
	if last:
		_button(row, TEXTS["finish"], stop, "PrimaryButton")
	else:
		_button(row, TEXTS["next"] if read else TEXTS["skip"], skip_step, "PrimaryButton" if read else "LinkLikeButton")
	if step > 0:
		_button(row, TEXTS["back"], func(): _go(step - 1))
	if not last:
		_button(row, TEXTS["end"], stop)


func _button(parent: Control, text: String, callback: Callable, variation := "LinkLikeButton") -> void:
	var b := Button.new()
	b.theme_type_variation = variation
	b.text = text
	b.pressed.connect(func(): callback.call_deferred())
	parent.add_child(b)


func _process(delta: float) -> void:
	_clock += delta
	if _clock < 0.2:
		return
	_clock = 0.0
	if main.hud.summary_visible():
		_summary_seen = true
	_frame.target = _target(STEPS[step]["mark"])
	if not _met and _done(STEPS[step]["done"]):
		skip_step()


## What the player has done so far, to compare with later.
func _state() -> Dictionary:
	var orders := 0
	var stations := 0
	for p in main.actions.api.projects():
		orders += 1
		if "station" in str(p["label"]).to_lower():
			stations += 1
	return {
		"seasons": main.hud.history.size(),
		"unit": main.views.selected_unit,
		"causes": _causes,
		"research": _research_begun(),
		"previews": main.actions.previews,
		"orders": orders,
		"stations": stations + int(main.actions.api.treasury().get("stations", 0)),
		"law": main.action_panels._open_window == "law",
		"chosen": main.analysis.chosen,
		"search": str(main.analysis.save_state()["conditions"]),
	}


func _research_begun() -> int:
	var n: int = main.sim.owned_nodes().size()
	for r in main.actions.api.research_list():
		if r.get("planned", false) or r.get("in_progress", false):
			n += 1
	return n


## Whether the player has done what the step asks for, since it began.
func _done(condition: String) -> bool:
	var now := _state()
	match condition:
		"unit":
			return now["unit"] >= 0 and now["unit"] != _from["unit"]
		"season":
			return now["seasons"] > _from["seasons"]
		"report":
			return _summary_seen and not main.hud.summary_visible()
		"why":
			return now["causes"] >= _from["causes"] + 2
		"research":
			return now["research"] > _from["research"]
		"find":
			return main.analysis.active()
		"limit":
			return main.analysis.active() and now["search"] != _from["search"]
		"pick":
			return now["chosen"] > _from["chosen"]
		"wells":
			return main.actions.tool == "wells" and main.actions.picked["unit"] >= 0
		"preview":
			return now["previews"] > _from["previews"]
		"order":
			return now["orders"] > _from["orders"]
		"law":
			# Opened, and closed again.
			if now["law"]:
				_from["law"] = true
			return _from["law"] and not now["law"]
		"station":
			return now["stations"] > _from["stations"]
		"balance":
			return main.balance.is_open()
	return false


## The control a step talks about.
func _target(mark: String) -> Control:
	var panels = main.action_panels
	match mark:
		"next":
			return main.hud._next_button
		"build":
			return main.layout.tray_button("build") if main.actions.tool == "" else null
		"preview", "order":
			for c in panels._tool_header.get_children():
				if c is Button and c.text.begins_with("Preview" if mark == "preview" else "Order"):
					return c
		"world":
			return main.layout.tray_button("world")
		"figures":
			return main.layout.top_figures
		"tools":
			return main.layout.top_tools
		"left":
			return main.layout._left_dock
		"right":
			return main.layout._right_dock
		"find":
			return main.layout._left_dock if main.analysis.is_open() else main.analysis._tool
		"goals":
			return main.goals._panel if main.goals.on else null
		"research", "law":
			return panels._window_buttons[mark] if panels._open_window == "" else null
	return null


## A pen frame around a control, and an arrow to it from the card; it takes no clicks.
class PenFrame:
	extends Control

	var source: Control  # the card
	var target: Control = null:
		set(value):
			target = value
			visible = value != null
			queue_redraw()

	func _init() -> void:
		set_anchors_preset(Control.PRESET_FULL_RECT)
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		visible = false

	func _process(_delta: float) -> void:
		if visible:
			queue_redraw()

	## The part of the zone of the top bar that holds something (the zone of the figures is wider).
	static func filled(c: Control) -> Rect2:
		var r := c.get_global_rect()
		if c is HBoxContainer and c.get_child_count() > 0:
			var last := c.get_child(c.get_child_count() - 1) as Control
			if last != null:
				r = r.merge(last.get_global_rect())
				r.size.x = last.get_global_rect().end.x - r.position.x
		return r

	func _draw() -> void:
		if target == null or not is_instance_valid(target) or not target.is_visible_in_tree():
			return
		var r := filled(target).grow(4.0)
		draw_style_box(Style.ink_box(Color.TRANSPARENT, Style.ALERT, 2.6, Style.InkBox.Edge.ALL, 0), r)
		if source == null or not source.is_visible_in_tree():
			return
		var card := source.get_global_rect()
		if card.intersects(r):
			return
		# From the middle of the side of the card that faces the target to the nearest point of the frame.
		var to := card.get_center().clamp(r.position, r.end)
		var from := to.clamp(card.position, card.end)
		if to.y < card.position.y:
			from = Vector2(clampf(to.x, card.position.x + 20.0, card.end.x - 20.0), card.position.y)
		if from.distance_to(to) < 12.0:
			return
		var dir := (to - from).normalized()
		var side := Vector2(-dir.y, dir.x)
		var tip := to - dir * 3.0
		var bend := (from + tip) / 2.0 + side * minf(14.0, from.distance_to(to) * 0.12)
		var line := PackedVector2Array()
		for i in 17:
			var t := i / 16.0
			line.append(from.lerp(bend, t).lerp(bend.lerp(tip, t), t))
		draw_polyline(line, Style.ALERT, 2.6, true)
		for s in [1.0, -1.0]:
			draw_line(tip, tip - dir * 12.0 + side * 6.0 * s, Style.ALERT, 2.6, true)
