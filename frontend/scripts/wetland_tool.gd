extends RefCounted
## Controls of the wetland tool of the build panel: drain or restore the wetland of a unit with
## a slider for the wetland share of the unit area after the order. It holds no rules: the
## limits (change per order, restoration potential), the cost, the delay and the effect come
## from Rust (`UpstreamActions.wetland_info`, `quote`, `preview`; rules in
## `sim/upstream-godot/src/landscape_actions.rs` and `regions/common/landscape.toml`).
##
## Environment for automated runs: UPSTREAM_WETLAND_SHARE=P sets the target to P percent of the
## unit (clamped to what one order can reach).

const Style := preload("res://scripts/style.gd")
const SHARE_ENV := "UPSTREAM_WETLAND_SHARE"
const DIM := Style.INK_2

## Held weakly like in landuse.gd: the controller owns this object (through landuse.gd).
var controller:
	get:
		return _controller.get_ref() if _controller != null else null
var _controller: WeakRef
var api
var target := -1.0  # wetland share of the unit area after the order, 0..1 (-1: none)
var _unit := -2
var _info := {}
var _state_label: Label
var _target_label: Label
var _slider: HSlider


func setup(p_controller) -> void:
	_controller = weakref(p_controller)
	api = p_controller.api


## Whether the package has a wetland layer.
func available() -> bool:
	var info: Dictionary = api.landscape_info()
	return not info.is_empty() and "wetlands" in info.get("components", PackedStringArray())


func reset() -> void:
	_unit = -2
	_info = {}
	target = -1.0


func extra_params() -> Dictionary:
	return {"share": target} if target >= 0.0 else {}


## Follows the unit under the pointer or picked; returns true if it changed.
func follow_unit(unit: int) -> bool:
	if unit == _unit or unit < 0:
		return false
	_unit = unit
	_info = api.wetland_info(unit)
	if _info.is_empty():
		target = -1.0
	else:
		# Default: restore as far as one order goes where there is potential, else drain.
		var now: float = _info["share"]
		target = _info["max_share"] if _info["max_share"] > now + 1e-6 else _info["min_share"]
		var wanted := OS.get_environment(SHARE_ENV)
		if wanted != "":
			target = clampf(float(wanted) / 100.0, _info["min_share"], _info["max_share"])
	_refresh()
	return true


func build_controls(box: VBoxContainer) -> void:
	_state_label = _small(box, DIM)
	_target_label = _small(box, Style.INK)
	_slider = HSlider.new()
	_slider.custom_minimum_size = Vector2(0, 18)
	_slider.step = 0.0001
	_slider.value_changed.connect(func(v: float):
		target = v
		_update_labels()
		controller.selection_changed.emit())
	box.add_child(_slider)
	_refresh()


func _small(box: VBoxContainer, color: Color) -> Label:
	var label := Label.new()
	label.add_theme_font_size_override("font_size", 12)
	label.add_theme_color_override("font_color", color)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.custom_minimum_size = Vector2(300, 0)
	box.add_child(label)
	return label


func _refresh() -> void:
	if _slider == null or not is_instance_valid(_slider):
		return
	if _info.is_empty():
		_slider.editable = false
		_state_label.text = "Move over a unit to see its wetland." if _unit < 0 else "Unit %d has no wetland data." % _unit
		_target_label.text = ""
		return
	_slider.editable = true
	_slider.min_value = _info["min_share"]
	_slider.max_value = maxf(_info["max_share"], _info["min_share"] + 0.0001)
	_slider.set_value_no_signal(target)
	_update_labels()


func _update_labels() -> void:
	if _info.is_empty() or _state_label == null or not is_instance_valid(_state_label):
		return
	var area: float = _info["area_ha"]
	var now: float = _info["share"]
	var text := "Unit %d: wetland %.0f ha (%.2f %% of the unit), %.0f ha at the start." % [
		_unit, now * area, 100.0 * now, _info["start"] * area]
	if _info["max_share"] <= now + 1e-6:
		text += " No more former wetland to restore here."
	else:
		text += " One order can restore up to %.2f %%." % (100.0 * _info["max_share"])
	_state_label.text = text
	var delta := target - now
	var verb := "Restore" if delta > 0.0 else ("Drain" if delta < 0.0 else "Keep")
	_target_label.text = "%s: %.2f %% of the unit after the order (%+.0f ha)" % [verb, 100.0 * target, delta * area]
