## Projects page of the right dock: the works of the player with their removal, and the other orders
## of the open plan (laws, enforcement, research, diplomacy, removals, the climate pledge), each with
## a button that takes it back. All texts and figures come from the Rust extension
## (`UpstreamActions.projects`, `quote_removal`, `other_orders`, `sim/upstream-godot/src/levers_api.rs`).
extends RefCounted

const Style := preload("res://scripts/style.gd")
const Audio := preload("res://scripts/audio.gd")
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const BAD := Style.ALERT

## Works listed before the list folds.
const MAX_WORKS := 4

var panels  # action_panels.gd
var _all := false
var _asked := -1  # uid of the work whose removal is being confirmed


func _init(p_panels) -> void:
	panels = p_panels


## Number of entries of the page (works and other orders).
func count() -> int:
	return panels.api.projects().size() + panels.api.other_orders().size()


func fill(box: VBoxContainer) -> void:
	var api = panels.api
	var works: Array = api.projects()
	var orders: Array = api.other_orders()
	panels._label(box, "Projects", 15)
	if works.is_empty():
		panels._label(box, "Nothing ordered. Pick a tool in the action bar and click a unit.", 12, DIM_TEXT)
	var shown := 0
	for p in works:
		if shown >= MAX_WORKS and not _all and p["uid"] != _asked:
			continue
		shown += 1
		_work(box, p)
	if works.size() > MAX_WORKS:
		var fold := Button.new()
		fold.theme_type_variation = "QuietButton"
		fold.text = "Show fewer" if _all else "Show all %d" % works.size()
		fold.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		fold.pressed.connect(func():
			_all = not _all
			panels.refresh())
		box.add_child(fold)
	if orders.is_empty():
		return
	panels._label(box, "Other orders of this season", 15)
	for o in orders:
		var row: HBoxContainer = panels._row(box)
		_text(row, o["text"], TEXT)
		_small(row, "x", "Take this order back.", func():
			api.cancel_order(o["kind"], o["key"])
			panels.refresh())


func _text(row: HBoxContainer, text: String, color: Color) -> void:
	var l: Label = panels._label(row, text, 12, color)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.custom_minimum_size = Vector2(100, 0)


func _small(row: Control, text: String, tip: String, pressed: Callable) -> Button:
	var b: Button = panels._button(row, text, pressed)
	b.tooltip_text = tip
	b.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return b


func _work(box: VBoxContainer, p: Dictionary) -> void:
	var api = panels.api
	var row: HBoxContainer = panels._row(box)
	var status := "working, condition %.0f %%" % (100.0 * p["condition"])
	if p["leaving"]:
		status = "given up when the season ends" if not p["building"] else "stopped when the season ends"
	elif p["planned"]:
		status = "queued, starts when the season ends (%d seasons to build)" % p["seasons_left"]
	elif p["building"]:
		status = "building, %d seasons left" % p["seasons_left"]
		if p.has("builder"):
			status = "building, %d seasons left, by %s (simulated)" % [p["seasons_left"], p["builder"]]
	_text(row, "%s: %s" % [p["label"], status], Style.CAUTION if p["planned"] else (panels.WITH_COLOR if p["building"] else TEXT))
	var uid: int = p["uid"]
	if p["planned"]:
		var index: int = p["index"]
		_small(row, "x", "Take this order back.", func():
			api.unplan(index)
			panels.refresh())
	elif p["leaving"]:
		_small(row, "Keep", "Take the order back and keep the work.", func():
			api.unplan_removal(uid)
			panels.refresh())
	else:
		var b := _small(row, "Stop" if p["building"] else "Remove", "What giving it up would mean, before you decide.", func():
			_asked = -1 if _asked == uid else uid
			panels.refresh())
		b.theme_type_variation = "QuietButton"
		if _asked == uid:
			_confirm(box, uid)


## The consequences of giving up a work, with the order itself.
func _confirm(box: VBoxContainer, uid: int) -> void:
	var api = panels.api
	var q: Dictionary = api.quote_removal(uid)
	var frame := PanelContainer.new()
	frame.add_theme_stylebox_override("panel", Style.panel_box(Style.PAPER_SUNK, Style.SPACE_2, false))
	box.add_child(frame)
	var body := VBoxContainer.new()
	frame.add_child(body)
	if q.has("error"):
		panels._label(body, "It cannot be removed: %s." % q["error"], 12, DIM_TEXT, true)
		panels._button(body, "Close", func():
			_asked = -1
			panels.refresh())
		return
	for line in q["consequences"]:
		panels._label(body, line, 12, TEXT, true)
	var money := "%s spent on it are lost." % _cap(panels.controller.meur(q["spent_meur"]))
	if q["building"]:
		money += " %s need not be spent any more." % _cap(panels.controller.meur(q["saved_meur"]))
	elif q["running_meur_year"] > 0.0:
		money += " You save %s a year for running it." % panels.controller.meur(q["running_meur_year"])
	panels._label(body, money, 12, DIM_TEXT, true)
	var row: HBoxContainer = panels._row(body)
	panels._button(row, "Stop at season end" if q["building"] else "Remove at season end", func():
		_asked = -1
		var err: String = api.plan_removal(uid)
		Audio.cue("stamp" if err == "" else "warn")
		panels.refresh())
	panels._button(row, "Keep it", func():
		_asked = -1
		panels.refresh())


func _cap(t: String) -> String:
	return t.substr(0, 1).to_upper() + t.substr(1)


## Opens the question about the removal of the first work (screenshots: UPSTREAM_PANEL=removal).
func ask_first() -> void:
	for p in panels.api.projects():
		if not p["planned"]:
			_asked = p["uid"]
			break
	panels.refresh()
