extends RefCounted
## Controls of the landscape tools of the build panel: land use (sliders for the share of
## forest, wetland, farmland and town of a unit), wastewater plant upgrade and the treatment
## train of a drinking-water plant. It holds no rules: the shares, costs, delays and effects
## are checked and priced in Rust (`sim/upstream-godot/src/landscape_actions.rs`); this script
## fills the controls from `UpstreamActions.land_use_groups`, `wastewater_info` and
## `treatment_trains` and adds the chosen values to the parameters of the order.

const Style := preload("res://scripts/style.gd")
const GROUPS := ["forest", "wetland", "crop", "built"]
const WetlandTool := preload("res://scripts/wetland_tool.gd")
const FloodTool := preload("res://scripts/flood_tool.gd")
const LEVEL_TEXT := {"primary": "Primary (mechanical)", "secondary": "Secondary (biological)", "advanced": "Advanced (nutrient removal)"}

## The controller (actions.gd) owns this object; it is held weakly, because a strong reference
## back would form a cycle of two RefCounted objects that is never freed ("resources still in use
## at exit").
var controller:
	get:
		return _controller.get_ref() if _controller != null else null
var _controller: WeakRef
var api
var targets := {}  # group -> share 0..1 of the unit's land
var level := ""
var train := ""
var _unit := -2
var _sliders := {}
var _labels := {}
var _rest_label: Label
var _tool_box: VBoxContainer
var wetland  # wetland_tool.gd: drain and restore
var flood  # flood_tool.gd: floodplain, storm water, soil care


func setup(p_controller) -> void:
	_controller = weakref(p_controller)
	api = p_controller.api
	wetland = WetlandTool.new()
	wetland.setup(p_controller)
	flood = FloodTool.new()
	flood.setup(p_controller)


## Whether the landscape layers of the package are available.
func available() -> bool:
	return not api.landscape_info().is_empty()


## Parameters the tool adds to the order (`unit` is set by the controller).
func extra_params(tool: String) -> Dictionary:
	match tool:
		"landuse":
			var p := {}
			for g in GROUPS:
				if targets.has(g):
					p[g] = targets[g]
			return p
		"wastewater":
			return {"level": level}
		"treatment":
			return {"train": train}
		"wetland":
			return wetland.extra_params()
		"floodplain", "storm_water", "soil_care", "buffer_strip", "river_restoration":
			return flood.extra_params(tool)
	return {}


## Resets the sliders from the unit under the pointer or picked; returns true if they changed.
func follow_unit(unit: int) -> bool:
	if unit == _unit or unit < 0:
		return false
	_unit = unit
	targets.clear()
	for e in api.land_use_groups(unit):
		if e["tool"]:
			targets[e["group"]] = e["share"]
	_refresh_sliders()
	return true


func reset() -> void:
	_unit = -2
	targets.clear()
	level = ""
	train = ""
	wetland.reset()
	flood.reset()


## Adds the controls of `tool` to `box`.
func build_controls(box: VBoxContainer, tool: String) -> void:
	_tool_box = box
	_sliders.clear()
	_labels.clear()
	match tool:
		"landuse":
			_build_land_use(box)
		"wastewater":
			_build_wastewater(box)
		"treatment":
			_build_trains(box)
		"wetland":
			wetland.build_controls(box)
		"floodplain", "storm_water", "soil_care", "buffer_strip", "river_restoration":
			flood.build_controls(box, tool)


func _build_land_use(box: VBoxContainer) -> void:
	# With a wetland layer the wetland has its own tool (drain, restore).
	var own_wetland: bool = wetland.available()
	for e in [["forest", "Forest"], ["wetland", "Wetland"], ["crop", "Farmland"], ["built", "Town"]]:
		var g: String = e[0]
		if g == "wetland" and own_wetland:
			continue
		# The share and its slider in one row, so the panel stays low over the map.
		var line := HBoxContainer.new()
		line.add_theme_constant_override("separation", 8)
		box.add_child(line)
		var label := Label.new()
		label.add_theme_font_size_override("font_size", 12)
		label.custom_minimum_size = Vector2(160, 0)
		line.add_child(label)
		var slider := HSlider.new()
		slider.min_value = 0.0
		slider.max_value = 100.0
		slider.step = 1.0
		slider.custom_minimum_size = Vector2(0, 18)
		slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		slider.value_changed.connect(func(v: float):
			targets[g] = v / 100.0
			_update_labels()
			controller.selection_changed.emit())
		line.add_child(slider)
		_sliders[g] = slider
		_labels[g] = [label, e[1]]
	_rest_label = Label.new()
	_rest_label.add_theme_font_size_override("font_size", 12)
	_rest_label.add_theme_color_override("font_color", Style.INK_2)
	box.add_child(_rest_label)
	_refresh_sliders()


func _refresh_sliders() -> void:
	for g in _sliders:
		var s: HSlider = _sliders[g]
		if is_instance_valid(s):
			s.set_value_no_signal(100.0 * targets.get(g, 0.0))
	_update_labels()


func _update_labels() -> void:
	var sum := 0.0
	for g in _labels:
		var pair: Array = _labels[g]
		if is_instance_valid(pair[0]):
			pair[0].text = "%s: %.0f %% of the land" % [pair[1], 100.0 * targets.get(g, 0.0)]
		sum += targets.get(g, 0.0)
	if _rest_label != null and is_instance_valid(_rest_label):
		_rest_label.text = "Grass, shrub and bare rock take the remaining %.0f %%." % (100.0 * maxf(1.0 - sum, 0.0))


func _build_wastewater(box: VBoxContainer) -> void:
	var info: Dictionary = api.wastewater_info(maxi(_unit, 0))
	_ww_label = Style.text(box, "", "small", true)
	_ww_label.custom_minimum_size = Vector2(300, 0)
	_ww_options = OptionButton.new()
	box.add_child(_ww_options)
	# A bound method, not a lambda kept in a member: a lambda that captures this object and is
	# stored in it would keep it alive (it leaked at exit after the Sewage tool).
	_ww_options.item_selected.connect(_on_wastewater_selected)
	_fill_wastewater(maxi(_unit, 0))
	if info.is_empty():
		_ww_label.text = "No water-quality data in this package."


func _on_wastewater_selected(i: int) -> void:
	level = _ww_options.get_item_metadata(i)
	controller.selection_changed.emit()


## Plants and upgrade choices of `unit` in the wastewater controls.
func _fill_wastewater(unit: int) -> void:
	if not is_instance_valid(_ww_options):
		return
	var i: Dictionary = api.wastewater_info(unit)
	_ww_options.clear()
	if i.is_empty() or i.get("plants", 0) == 0:
		_ww_label.text = "Move over a unit with a wastewater plant (marked in the Nitrate view), then click it."
		level = ""
		return
	_ww_label.text = "%d plant(s), %.0f people served, now %s treatment." % [i["plants"], i["persons"], i["level"]]
	for l in i["upgrades"]:
		_ww_options.add_item(LEVEL_TEXT.get(l, l))
		_ww_options.set_item_metadata(_ww_options.item_count - 1, l)
	if _ww_options.item_count > 0:
		_ww_options.select(_ww_options.item_count - 1)
		level = _ww_options.get_item_metadata(_ww_options.item_count - 1)
	else:
		level = ""


var _ww_label: Label
var _ww_options: OptionButton


func _build_trains(box: VBoxContainer) -> void:
	var trains: Array = api.treatment_trains()
	var note := Label.new()
	note.add_theme_font_size_override("font_size", 11)
	note.add_theme_color_override("font_color", Style.INK_2)
	note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	note.custom_minimum_size = Vector2(300, 0)
	var options := OptionButton.new()
	for t in trains:
		options.add_item("%s (cost x%.1f)" % [t["name"], t["cost_factor"]])
		options.set_item_metadata(options.item_count - 1, t["id"])
	options.item_selected.connect(func(i: int):
		train = options.get_item_metadata(i)
		note.text = trains[i]["note"]
		controller.selection_changed.emit())
	box.add_child(options)
	box.add_child(note)
	if trains.size() > 0:
		var start := mini(2, trains.size() - 1)
		options.select(start)
		train = trains[start]["id"]
		note.text = trains[start]["note"]


## Called when the unit under the pointer changes while the wastewater tool is active.
func on_unit(tool: String, unit: int) -> void:
	if tool == "landuse":
		follow_unit(unit)
	elif tool == "wetland":
		wetland.follow_unit(unit)
	elif tool in ["floodplain", "storm_water", "soil_care", "buffer_strip", "river_restoration"]:
		flood.follow_unit(unit)
	elif tool == "wastewater" and is_instance_valid(_ww_options) and unit >= 0 and unit != _unit:
		_unit = unit
		_fill_wastewater(unit)
