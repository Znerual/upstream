extends RefCounted
## Controls of the floodplain, river, storm-water and soil-care tools of the build panel. It holds no
## rules: the limits (restorable floodplain, caps per measure), costs, delays, effects and the
## note where the soil does not respond come from Rust (`UpstreamActions.unit_info`, `quote`,
## `preview`; rules in `sim/upstream-godot/src/actions/flood_land.rs` and
## `regions/common/landscape.toml`).
##
## Environment for automated runs: UPSTREAM_FLOOD_MODE=polder picks the polder,
## UPSTREAM_FLOOD_HA=H the hectares, UPSTREAM_STORM_MEASURE=retention|unsealing|separation the
## storm-water measure and UPSTREAM_STORM_SHARE=P its share in percent. UPSTREAM_RESTORE_KM=K sets the
## length of river to restore.

const Style := preload("res://scripts/style.gd")
const DIM := Style.INK_2
const TEXT := Style.INK
const MODES := [["floodplain", "Reconnect floodplain"], ["polder", "Retention polder"]]
const MEASURES := [
	["retention", "Retention basins", "Basins catch the runoff of roofs and streets, release it slowly and let part of it soak away."],
	["unsealing", "Unsealing and roof disconnection", "Roofs and yards drain to soakaways, swales and green roofs instead of the sewer."],
	["separation", "Separate sewers", "Storm water gets its own sewer; the combined sewer no longer overflows into the river."],
]

## Held weakly like in landuse.gd: the controller owns this object (through landuse.gd).
var controller:
	get:
		return _controller.get_ref() if _controller != null else null
var _controller: WeakRef
var api
var mode := "floodplain"
var hectares := 0.0
var river_km := 0.0
var measure := "retention"
var share := 0.1
var _unit := -2
var _info := {}
var _state_label: Label
var _value_label: Label
var _slider: HSlider
var _note: Label
var _tool := ""


func setup(p_controller) -> void:
	_controller = weakref(p_controller)
	api = p_controller.api
	if OS.get_environment("UPSTREAM_FLOOD_MODE") == "polder":
		mode = "polder"
	var m := OS.get_environment("UPSTREAM_STORM_MEASURE")
	if m in ["retention", "unsealing", "separation"]:
		measure = m
	if OS.get_environment("UPSTREAM_STORM_SHARE") != "":
		share = clampf(float(OS.get_environment("UPSTREAM_STORM_SHARE")) / 100.0, 0.01, 0.25)


func reset() -> void:
	_unit = -2
	_info = {}
	hectares = 0.0
	river_km = 0.0


## Kind string of the Rust API for the floodplain tool: reconnection or polder.
func kind() -> String:
	return mode


func extra_params(tool: String) -> Dictionary:
	match tool:
		"floodplain":
			return {"hectares": hectares}
		"river_restoration":
			return {"km": river_km}
		"storm_water":
			return {"measure": measure, "share": share}
	return {}


## Follows the unit under the pointer or picked; returns true if it changed.
func follow_unit(unit: int) -> bool:
	if unit == _unit or unit < 0:
		return false
	_unit = unit
	_info = api.unit_info(unit)
	if _tool == "floodplain" and not _info.is_empty():
		var wanted := OS.get_environment("UPSTREAM_FLOOD_HA")
		hectares = float(wanted) if wanted != "" else floorf(_free_ha() * 0.5)
	elif _tool == "river_restoration" and not _info.is_empty():
		var wanted := OS.get_environment("UPSTREAM_RESTORE_KM")
		river_km = float(wanted) if wanted != "" else _free_km()
	_refresh()
	return true


func _free_ha() -> float:
	if _info.is_empty():
		return 0.0
	return maxf(0.0, _info["floodplain_potential_ha"] - _info["floodplain_ha"] - _info["polder_ha"])


## Length left to restore, rounded down to the step of the slider.
func _free_km() -> float:
	if _info.is_empty():
		return 0.0
	return floorf(10.0 * maxf(0.0, _info["restorable_km"] - _info["restored_km"])) / 10.0


func build_controls(box: VBoxContainer, tool: String) -> void:
	_tool = tool
	match tool:
		"floodplain":
			var options := OptionButton.new()
			for i in MODES.size():
				options.add_item(MODES[i][1])
				if MODES[i][0] == mode:
					options.select(i)
			options.item_selected.connect(func(i: int):
				mode = MODES[i][0]
				controller.selection_changed.emit())
			box.add_child(options)
		"storm_water":
			var options := OptionButton.new()
			for i in MEASURES.size():
				options.add_item(MEASURES[i][1])
				if MEASURES[i][0] == measure:
					options.select(i)
			options.item_selected.connect(func(i: int):
				measure = MEASURES[i][0]
				_update_labels()
				controller.selection_changed.emit())
			box.add_child(options)
	_state_label = _small(box, DIM)
	if tool not in ["soil_care", "buffer_strip"]:
		var line := HBoxContainer.new()
		line.add_theme_constant_override("separation", 8)
		box.add_child(line)
		_value_label = Label.new()
		_value_label.add_theme_font_size_override("font_size", 13)
		_value_label.custom_minimum_size = Vector2(150, 0)
		line.add_child(_value_label)
		_slider = HSlider.new()
		_slider.custom_minimum_size = Vector2(0, 18)
		_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_slider.value_changed.connect(func(v: float):
			if _tool == "floodplain":
				hectares = v
			elif _tool == "river_restoration":
				river_km = v
			else:
				share = v
			_update_labels()
			controller.selection_changed.emit())
		line.add_child(_slider)
	_note = _small(box, DIM)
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
	if _state_label == null or not is_instance_valid(_state_label):
		return
	if _slider != null and is_instance_valid(_slider):
		# A new range clamps the slider value and emits value_changed: keep the chosen values.
		var keep_ha := hectares
		var keep_share := share
		var keep_km := river_km
		if _tool == "floodplain":
			_slider.min_value = 0.0
			_slider.max_value = maxf(_free_ha(), 1.0)
			_slider.step = 1.0
		elif _tool == "river_restoration":
			_slider.min_value = 0.0
			_slider.max_value = maxf(_free_km(), 0.1)
			_slider.step = 0.1
		else:
			_slider.min_value = 0.01
			_slider.max_value = 0.25
			_slider.step = 0.01
		hectares = keep_ha
		share = keep_share
		river_km = keep_km
		_slider.set_value_no_signal({"floodplain": hectares, "river_restoration": river_km}.get(_tool, share))
	_update_labels()


func _update_labels() -> void:
	if _state_label == null or not is_instance_valid(_state_label):
		return
	if _info.is_empty():
		_state_label.text = "Move over a unit to see its river, towns and fields."
		if _value_label != null and is_instance_valid(_value_label):
			_value_label.text = ""
		_note.text = ""
		return
	match _tool:
		"floodplain":
			_state_label.text = "Unit %d: %.0f ha of restorable floodplain along its river; %.0f ha reconnected, %.0f ha polder." % [
				_unit, _info["floodplain_potential_ha"], _info["floodplain_ha"], _info["polder_ha"]]
			_value_label.text = "Area: %.0f ha" % hectares
			_note.text = "A reconnected floodplain floods every year or two and becomes habitat; a polder is diked farmland that is flooded only when the river passes the 10-year flood."
		"storm_water":
			var have := {"retention": _info["storm_retention"], "unsealing": _info["storm_unsealing"], "separation": _info["storm_separation"]}
			_state_label.text = "Unit %d: %.0f ha sealed (roofs, streets, yards); retention %.0f %%, disconnected %.0f %%, separate sewers %.0f %% of it." % [
				_unit, _info["sealed_ha"], 100.0 * have["retention"], 100.0 * have["unsealing"], 100.0 * have["separation"]]
			_value_label.text = "Adds %.0f %% of the sealed area" % (100.0 * share)
			for m in MEASURES:
				if m[0] == measure:
					_note.text = m[2]
		"river_restoration":
			_state_label.text = "Unit %d: %.1f km of straightened or built river with room to restore; %.1f km restored." % [
				_unit, _info["restorable_km"], _info["restored_km"]]
			_value_label.text = "Length: %.1f km" % river_km
			_note.text = "The price includes the land. Weirs, the still water above them and pipes stay as they are; a town keeps its walls and gets a better bed."
		"buffer_strip":
			_state_label.text = "Unit %d: %.0f ha of strip along the streams beside its fields%s." % [
				_unit, _info["strip_ha"], ", already planted" if _info["buffer_strip"] > 0.0 else ""]
			_note.text = "Trees and grass on the banks hold back soil and nutrients from the fields and shade the water; farmers give up the strip for a yearly payment."
			_note.add_theme_color_override("font_color", DIM)
		"soil_care":
			var c: float = _info["compaction"]
			var text := "Unit %d: %.0f ha of farmland" % [_unit, _info["farmland_ha"]]
			if c >= 0.0:
				text += ", fields %.0f %% compacted" % (100.0 * c)
			_state_label.text = text + "."
			if not _info["layered_soil"]:
				_note.text = "No effect on the water here: this package simulates the soil as one store, which does not respond to compaction."
				_note.add_theme_color_override("font_color", Style.CAUTION)
			else:
				_note.text = "Fixed wheel lanes, lighter machines and cover crops: the fields loosen over years and take up more of a heavy rain."
				_note.add_theme_color_override("font_color", DIM)
