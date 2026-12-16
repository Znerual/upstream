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
	"kicker": "Guided tour, %d of %d",
	"skip": "Skip this step",
	"next": "Go on",
	"end": "End the tour",
	"finish": "Play on",
}
## The steps in their order: `done` is a condition of `_done`, `mark` the control that gets the frame
## (`_target`), "" for none. A step whose condition holds from the start waits for "Go on".
const STEPS := [
	{"id": "map", "done": "unit", "mark": "", "title": "Your valley",
		"text": "This is the land you look after. Drag the map, zoom with the wheel, then click a place. The list on the left shows what you know about it. Much is still locked."},
	{"id": "season", "done": "season", "mark": "next", "title": "Time passes in seasons",
		"text": "Press Next season. Rain falls, rivers rise, people drink. You see the result at once."},
	{"id": "report", "done": "report", "mark": "", "title": "The season report",
		"text": "The top story matters most. Read the report on the right, then close the note with Dismiss or Read the season report."},
	{"id": "why", "done": "why", "mark": "", "title": "Ask why",
		"text": "Press Why? under a story in the report. Then follow one of the lines. The map shows the place of every cause."},
	{"id": "research", "done": "research", "mark": "research", "title": "Knowledge comes first",
		"text": "Open Research and start Rain gauges or Stream gauges. Without stations the game tells you what it does not know."},
	{"id": "wells", "done": "wells", "mark": "build", "title": "Build wells",
		"text": "Open Build, choose Wells and click a town on the map. The panel below names the price."},
	{"id": "preview", "done": "preview", "mark": "preview", "title": "Look before you pay",
		"text": "Press Preview effect. Grey is the future without the wells, blue with them."},
	{"id": "order", "done": "order", "mark": "order", "title": "Give the order",
		"text": "Press Order. Construction starts when the season ends. The tab Projects shows the queue."},
	{"id": "law", "done": "law", "mark": "law", "title": "Laws change what people do",
		"text": "Open Law and look at one of them. A law costs political capital and works only after some seasons. Close the window when you have seen enough."},
	{"id": "wait", "done": "season", "mark": "next", "title": "Let it happen",
		"text": "Press Next season again. Your orders and your research begin."},
	{"id": "station", "done": "station", "mark": "build", "title": "Put up a station",
		"text": "When the research is done, choose Station under Build and order one near a town. From then on you know its river or its rain. Not ready yet? Play a season or skip this."},
	{"id": "balance", "done": "balance", "mark": "more", "title": "Where the water goes",
		"text": "Open More, then Water balance. Every stream is as wide as its water. Click a place on the map to see only its catchment."},
	{"id": "end", "done": "", "mark": "", "title": "It is your country now",
		"text": "Keep the taps running and the water clean. Ask Why? whenever something goes wrong, and ask your advisors when you want to hear five opinions."},
]

## The start screen asked for the tour (start_screen.gd); main.gd starts it once the map is there.
static var requested := false

signal finished

var main  # main.gd
var step := -1  # index in STEPS, -1 without a tour

var _panel: PanelContainer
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
	_fill()
	_panel.visible = true
	set_process(true)


func _fill() -> void:
	for child in _box.get_children():
		_box.remove_child(child)
		child.queue_free()
	var s: Dictionary = STEPS[step]
	Style.text(_box, TEXTS["kicker"] % [step + 1, STEPS.size()], "kicker")
	Style.text(_box, s["title"], "title", true)
	Style.text(_box, s["text"], "body", true)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	_box.add_child(row)
	var last := step + 1 == STEPS.size()
	if not last:
		_button(row, TEXTS["next"] if _met else TEXTS["skip"], skip_step)
	_button(row, TEXTS["finish"] if last else TEXTS["end"], stop)


func _button(parent: Control, text: String, callback: Callable) -> void:
	var b := Button.new()
	b.theme_type_variation = "LinkLikeButton"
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
			return panels._build_toggle if main.actions.tool == "" else null
		"preview", "order":
			for c in panels._tool_header.get_children():
				if c is Button and c.text.begins_with("Preview" if mark == "preview" else "Order"):
					return c
		"more":
			return panels._more_toggle
		"research", "law":
			return panels._window_buttons[mark] if panels._open_window == "" else null
	return null


## A pen frame around a control; it takes no clicks.
class PenFrame:
	extends Control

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

	func _draw() -> void:
		if target == null or not is_instance_valid(target) or not target.is_visible_in_tree():
			return
		var r := target.get_global_rect().grow(5.0)
		draw_style_box(Style.ink_box(Color(Style.FOCUS, 0.25), Style.INK, 2.2, Style.InkBox.Edge.ALL, 0), r)
