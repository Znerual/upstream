## How strictly a law is enforced: a folded line under each law in force of the Law window that opens
## to a slider with the people who keep the law, what it then achieves and what it costs a year. The
## water administration does this, so it stays with the player in opposition. Figures from
## `UpstreamActions.quote_enforcement`.
extends RefCounted

const Style := preload("res://scripts/style.gd")
const Audio := preload("res://scripts/audio.gd")
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2

## Laws whose control is open (id -> true).
static var _open := {}


## Adds the control for the law `id`; nothing for a law that needs no enforcement or is not in force.
static func add(panels, body: VBoxContainer, id: String) -> void:
	var api = panels.api
	var q: Dictionary = api.quote_enforcement(id, 0.0)
	if q.has("error"):
		return
	var now: Dictionary = q["now"]
	var planned: float = q["planned"]
	var open: bool = _open.get(id, false) or planned >= 0.0 or OS.get_environment("UPSTREAM_LAW_ENFORCEMENT") == id
	var head := Button.new()
	head.theme_type_variation = "QuietButton"
	head.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	head.text = "Enforcement %.0f %%: %.0f %% keep the law %s" % [100.0 * now["level"], 100.0 * now["compliance"], "▾" if open else "▸"]
	head.tooltip_text = "Inspectors, permits and fines. Without them only those who agree keep the law."
	head.pressed.connect(func():
		_open[id] = not open
		panels.refresh())
	body.add_child(head)
	if not open:
		return
	var row: HBoxContainer = panels._row(body)
	var slider := HSlider.new()
	slider.name = "Enforcement_" + id
	slider.min_value = 0.0
	slider.max_value = 1.0
	slider.step = 0.05
	slider.value = planned if planned >= 0.0 else now["level"]
	slider.custom_minimum_size = Vector2(220, 20)
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(slider)
	var setting: Label = panels._label(row, "", 13, panels.WITH_COLOR, true)
	var effect: Label = panels._label(body, "", 12, TEXT, true)
	var update := func():
		var then: Dictionary = api.quote_enforcement(id, slider.value)["then"]
		setting.text = Style.units("Enforcement %.0f %%: %.0f %% keep the law, %s a year" % [100.0 * then["level"], 100.0 * then["compliance"], panels.controller.meur(then["cost_meur_year"])])
		var text := "In effect now: %s" % now["effect"]
		if then["effect"] != now["effect"]:
			text += "\nThen: %s" % then["effect"]
		effect.text = Style.units(text)
	if OS.get_environment("UPSTREAM_LAW_ENFORCEMENT") == id:
		_show.call_deferred(body, slider)
	slider.value_changed.connect(func(_v: float): update.call())
	update.call()
	var buttons: HBoxContainer = panels._row(body)
	panels._button(buttons, "Enforce from next season", func():
		var err: String = api.plan_enforcement(id, slider.value)
		Audio.cue("stamp" if err == "" else "warn")
		panels.refresh())
	if planned >= 0.0:
		panels._button(buttons, "Cancel the order", func():
			api.unplan_enforcement(id)
			panels.refresh())


## Scrolls the window to the control (screenshots: UPSTREAM_LAW_ENFORCEMENT).
static func _show(body: Control, slider: Control) -> void:
	for i in 3:
		await body.get_tree().process_frame
	if is_instance_valid(slider):
		(body.get_parent() as ScrollContainer).scroll_vertical = int(slider.position.y + slider.get_parent().position.y) - 260
