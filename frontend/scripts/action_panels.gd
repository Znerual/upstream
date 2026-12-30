extends CanvasLayer
## User interface of the player actions: action bar, build panel with the quote and the
## preview ghost, project queue, and the windows for research, law, supply (the "why" panel with
## the Day Zero countdown) and budget. The events of a season are shown by the season summary and
## report of hud.gd.
## Everything it shows comes from the Rust extension through `actions.gd`.

const Style := preload("res://scripts/style.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const Tickets := preload("res://scripts/tickets.gd")
const Audio := preload("res://scripts/audio.gd")
const Native := preload("res://scripts/native.gd")
const Chart := preload("res://scripts/chart.gd")
const Orders := preload("res://scripts/orders.gd")
const Enforcement := preload("res://scripts/enforcement.gd")
const Politics := preload("res://scripts/politics.gd")
const WorkPreview := preload("res://scripts/work_preview.gd")

const PANEL_BG := Style.PAPER_PANEL
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const GOOD := Style.INK
const BAD := Style.ALERT
const WARN := Style.CAUTION
const WITH_COLOR := Style.SERIES_MODEL
const WITHOUT_COLOR := Style.SERIES_COMPARE
const KIND_COLORS := {
	"shortage": Style.CAUTION, "day_zero": Style.ALERT,
	"finished": Style.INK, "research": Style.INK,
	"law": Style.INK, "politics": Style.INK,
	"rejected": Style.INK_3, "info": Style.INK_2,
	"wetland": Style.INK,
	"health": Style.ALERT,
	"flood": Style.CAUTION,
	"flash_flood": Style.CAUTION,
	"blackout": Style.CAUTION,
	"transport": Style.CAUTION,
	"diplomacy": Style.INK,
}
## Short state after the figures of the top line, by role (politics.gd).
const ROLE_TEXT := {"coalition": "In coalition", "minority": "No majority", "junior": "Junior partner", "opposition": "In opposition"}
const CAPITAL_TEXT := "Political capital: laws and treaties cost it, approval brings it back. Click: politics and government."
const NO_OFFICE_TEXT := "Your party does not run the water administration. You propose laws, and parliament votes on them party by party. A proposal costs half the political capital of a law, and the capital is spent whatever the vote. What passes is a compromise between the present law and yours."
const JUNIOR_TEXT := "You are junior partner in the government. You pass the laws on water supply and water rights yourself. For all other laws you table motions. What passes then is a compromise between the present law and yours."

var controller
var api
var build_mode
var layout  # layout.gd

var _bar_buttons := {}
var _window_buttons := {}
var _figures := {}  # figures of the top bar: money, approval, capital, stations
var world: HFlowContainer  # tray "World" of the top bar
var _tool_panel: PanelContainer
var _tool_box: VBoxContainer
var _quote_label: Label
## Opens the page on the price of the quoted work; shown when prices have moved since 2020.
var _price_button: Button
var _price_page := ""
var _hover_label: Label
var _order_button: Button
var _preview_box: VBoxContainer
var work_preview  # the comparison with and without the work (work_preview.gd)
var _flow_box: VBoxContainer
var _capacity_label: Label
var _queue_box: VBoxContainer
var hud  # hud.gd: its season summary gives way to the windows (set by main.gd)
var _window: PanelContainer
var _window_title: Label
var _window_subtitle: Label
var _window_body: VBoxContainer
var _open_window := ""
var _hover_unit := -1
var _economy_label: Label
var _law_preview_box: VBoxContainer
var health_panel  # health.gd (Health window and epidemic markers), set by main.gd
var energy_panel  # energy.gd (Energy window and plant symbols), set by main.gd
var food_panel  # food.gd (Food window), set by main.gd
var economy_panel  # economy.gd (Economy window), set by main.gd
var explain  # explain.gd (chain of causes), set by main.gd
var diplomacy_panel  # diplomacy.gd (Diplomacy window), set by main.gd
var politics_panel  # politics.gd (Politics window), set by main.gd
var orders_page := Orders.new(self)  # orders.gd (Projects page)
var _law_health_anchor: Control  # heading of the Public health section of the law window
var _law_land_anchor: Control  # heading of the Land, fields and roads section of the law window
var _law_energy_anchor: Control  # heading of the Energy and hydropower section of the law window
var _law_food_anchor: Control  # heading of the Food and trade section of the law window
var _law_transport_anchor: Control  # heading of the Public transport section of the law window
var _law_open := {}  # open sections of the law window (key -> bool); water open by default
var _law_buildings_anchor: Control  # heading of the Towns and buildings section of the law window
var _preview_col: VBoxContainer
var _tool_title: Label
var _tool_header: HBoxContainer
var _tool_body: HBoxContainer
var _collapse_button: Button
var _tool_collapsed := false
var _tool_hint := ""
var _research_filter := "all"


## Chart of one preview series (the shared chart, chart.gd): for every season ahead the spread
## without the action (grey, left) and with it (blue, right); thin line 5 to 95 percent, bar 25 to
## 75 percent, dot the median. `shared`: a chart in a stack whose seasons are named under the last.
static func preview_chart(s: Dictionary, seasons: Array, height: float, shared: bool) -> Control:
	var chart := Chart.new("Season ahead", s["label"], s["unit"], height)
	chart.x_categories = PackedStringArray(seasons)
	chart.x_axis_shared = shared
	chart.max_y_ticks = 3
	chart.show_legend = false  # the heading of the preview names grey and blue once
	chart.add_boxes(s["without"], WITHOUT_COLOR, "Without", -7.0)
	chart.add_boxes(s["with"], WITH_COLOR, "With the action", 7.0)
	return chart


func setup(p_controller, p_build_mode, p_layout) -> void:
	layout = p_layout
	controller = p_controller
	api = controller.api
	build_mode = p_build_mode
	_build_bar()
	_build_tool_panel()
	_build_queue()
	_build_window()
	controller.tool_changed.connect(_rebuild_tool)
	controller.selection_changed.connect(_update_quote)
	controller.orders_changed.connect(_refresh_queue)
	build_mode.hovered.connect(_on_hover)
	refresh()


# ---------------------------------------------------------------------------------------------
# Building blocks
# ---------------------------------------------------------------------------------------------

func _label(parent: Control, text: String, font_size := 13, color := TEXT, wrap := false) -> Label:
	# The type roles of the design system (style.gd): headings in the handwriting, text in the sans.
	return Style.label_sized(parent, text, font_size, color, wrap)


func _button(parent: Control, text: String, callback: Callable, toggle := false) -> Button:
	var b := Button.new()
	b.text = Style.units(text)
	b.toggle_mode = toggle
	b.add_theme_font_size_override("font_size", 13)
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


func _build_bar() -> void:
	# Figures of the country: each opens what stands behind it.
	_figures["money"] = layout.add_figure("Reserve", "Money of the water administration. Below zero it is debt. Click: the budget.", func(): _toggle_window("budget"))
	_figures["approval"] = layout.add_figure("Approval", "How content the people are, 0 to 100. Below 50 an election can be lost. Click: the approval over time.", _open_approval)
	_figures["capital"] = layout.add_figure("Influence", CAPITAL_TEXT, func(): _toggle_window("politics"))
	_figures["stations"] = layout.add_figure("Stations", "Stations that measure rain, rivers and groundwater. What nobody measures stays unknown. Click: build a station.", _open_stations)
	# Tools. Progressive disclosure: the build tools fold behind one "Build" button, so the screen is calm
	# until the player wants to build; the tray opens by itself while a tool is active.
	_tool_flow = layout.add_tray("build", "Build", "build", "Build: reservoirs, wells, pipelines, plants, stations, land and floodplains.")
	_fill_tray()
	controller.tool_changed.connect(func():
		if controller.tool != "":
			var cat := _category_of(controller.tool)
			if cat != _tool_category:
				_tool_category = cat
				_fill_tray()
			layout.open_tray("build"))
	for entry in [
			["research", "Research", "Buy knowledge: it unlocks stations, map views and tools."],
			["law", "Law", "Laws on water, buildings, health, fields, energy and food. They cost influence."],
			["supply", "Supply", "Who received water last season, and why others did not."],
			["budget", "Budget", "Income, costs, debt and the maintenance of your works."]]:
		var id: String = entry[0]
		_window_buttons[id] = layout.add_tool(entry[1], id, entry[2], func(): _toggle_window(id), true)
	# The windows of the wider world fold behind "World" (calm by default; docs/ui-design.md, section 9).
	world = layout.add_tray("world", "World", "world", "Climate, energy, food, health, neighbours and politics.")
	for entry in [["energy", "Energy"], ["food", "Food"], ["health", "Health"], ["diplomacy", "Diplomacy"], ["politics", "Politics"]]:
		var id: String = entry[0]
		_window_buttons[id] = _button(world, entry[1], func(): _toggle_window(id), true)
	# Only a game with the economic model has the entry; it opens with the quarterly accounts (`refresh`).
	_window_buttons["economy"] = _button(world, "Economy", func(): _toggle_window("economy"), true)
	_window_buttons["economy"].visible = false
	world.move_child(_window_buttons["economy"], 0)


## The approval over the seasons played; before there are two, the window that explains it.
func _open_approval() -> void:
	if hud != null and hud.history.size() >= 2:
		hud.open_figure("approval")
	else:
		_toggle_window("budget")


func _open_stations() -> void:
	_close_window()
	if controller.tool != "station":
		controller.select_tool("station")


## Adds a button for a window of another script to the tray "World" (main.gd: the water balance).
func add_world_button(text: String, callback: Callable) -> Button:
	return _button(world, text, func():
		_close_window()
		layout.open_tray("")
		callback.call())


## A link "Why?" to the page `id` of the chain of causes (explain.gd); none when there is no answer.
func _why_link(parent: Control, id: String) -> void:
	if explain == null or not explain.has_cause(id):
		return
	var b := _button(parent, "Why?", func():
		_close_window()
		explain.open(id))
	b.theme_type_variation = "LinkLikeButton"


## Build tools by theme (docs/ui-design.md, section 9): the tray shows one theme at a time, the
## water supply first, so a new player meets five tools, not twenty.
const TOOL_CATEGORIES := [
	["supply", "Water supply", ["reservoir", "wells", "pipeline", "treatment", "desalination", "emergency_power", "elevated_storage", "station"]],
	["rivers", "Floods and rivers", ["flood_protection", "floodplain", "storm_water", "wetland", "river_restoration", "fish_pass", "hazard_protection"]],
	["land", "Land and wastewater", ["landuse", "soil_care", "buffer_strip", "wastewater"]],
	["recharge", "Groundwater recharge", ["infiltration_basin", "injection_well", "bank_filtration"]],
	["energy", "Hydropower", ["hydropower", "hydropower_upgrade", "pumped_storage", "wind_park", "solar_park"]],
]
var _tool_flow: HFlowContainer
var _tool_category := "supply"


func _category_of(tool: String) -> String:
	for c in TOOL_CATEGORIES:
		if tool in c[2]:
			return c[0]
	return _tool_category


func _fill_tray() -> void:
	for child in _tool_flow.get_children():
		_tool_flow.remove_child(child)
		child.queue_free()
	_bar_buttons.clear()
	for c in TOOL_CATEGORIES:
		var ids: Array = c[2].filter(func(id): return controller.tool_available(id))
		if ids.is_empty():
			continue
		var key: String = c[0]
		var tab := Button.new()
		tab.theme_type_variation = "QuietButton"
		tab.focus_mode = Control.FOCUS_NONE
		tab.text = c[1]
		tab.add_theme_font_override("font", Style.font("hand_bold"))
		tab.add_theme_font_size_override("font_size", 16)
		tab.toggle_mode = true
		tab.button_pressed = key == _tool_category
		tab.tooltip_text = "Tools: " + ", ".join(ids.map(func(id): return controller.tool_def(id)["name"]))
		tab.pressed.connect(func():
			_tool_category = key
			_fill_tray())
		_tool_flow.add_child(tab)
	var sep := VSeparator.new()
	_tool_flow.add_child(sep)
	for c in TOOL_CATEGORIES:
		if c[0] != _tool_category:
			continue
		for id in c[2]:
			if not controller.tool_available(id):
				continue
			var t: Dictionary = controller.tool_def(id)
			var b := _button(_tool_flow, t["name"], func(): _on_tool_pressed(id), true)
			b.tooltip_text = "Build mode: %s. Click a unit on the map." % t["name"]
			_bar_buttons[id] = b
	_sync_bar()


func _build_tool_panel() -> void:
	# Bottom centre of the map area, in the place of the view legend: a header with the tool,
	# Preview, Order and a collapse button; below it the controls on the left and the compact
	# preview charts on the right. It scrolls beyond half the height of the map area, and the
	# collapsed panel is the header alone, so the map stays free.
	var made: Array = layout.add_region_panel(true, 0, 0.55)
	_tool_panel = made[0]
	_tool_panel.visible = false
	_tool_header = HBoxContainer.new()
	_tool_header.add_theme_constant_override("separation", 6)
	made[1].add_child(_tool_header)
	_tool_title = _label(_tool_header, "", 15)
	_tool_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_tool_body = HBoxContainer.new()
	_tool_body.add_theme_constant_override("separation", 12)
	made[1].add_child(_tool_body)
	_tool_box = VBoxContainer.new()
	_tool_box.custom_minimum_size = Vector2(250, 0)
	_tool_box.add_theme_constant_override("separation", 4)
	_tool_body.add_child(_tool_box)
	_preview_col = VBoxContainer.new()
	_preview_col.custom_minimum_size = Vector2(250, 0)
	_preview_col.add_theme_constant_override("separation", 2)
	_tool_body.add_child(_preview_col)


## Folds the build panel to its header (tool name, Preview, Order) or opens it again.
func _set_tool_collapsed(collapsed: bool) -> void:
	_tool_collapsed = collapsed
	_tool_body.visible = not collapsed
	if _collapse_button != null and is_instance_valid(_collapse_button):
		_collapse_button.text = "▸ Show" if collapsed else "▾ Hide"
		_collapse_button.tooltip_text = "Show the controls and the preview." if collapsed else "Fold the panel to keep the map free."


func _build_queue() -> void:
	# Second tab of the right dock.
	_queue_box = layout.add_page("Projects")
	layout.move_page("Projects", 1)


func _build_window() -> void:
	_window = layout.add_window(Vector2(820, 640), Style.PAPER)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", 5)
	_window.add_child(outer)
	var header := HBoxContainer.new()
	outer.add_child(header)
	var titles := VBoxContainer.new()
	titles.add_theme_constant_override("separation", 0)
	titles.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(titles)
	_window_title = _label(titles, "", 18)
	_window_subtitle = _label(titles, "", 12, DIM_TEXT)
	_button(header, "Close", func(): _toggle_window(_open_window))
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(scroll)
	var content := VBoxContainer.new()
	content.name = "Content"
	content.add_theme_constant_override("separation", 6)
	content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(content)
	_window_body = content
	_window.set_meta("scroll", scroll)


# ---------------------------------------------------------------------------------------------
# Refresh
# ---------------------------------------------------------------------------------------------

func refresh() -> void:
	var t: Dictionary = api.treasury()
	if not t.is_empty():
		var debt: float = t["debt_meur"]
		layout.set_figure(_figures["money"], controller.meur(absf(debt)), Style.Level.CAUTION if debt > 0.005 else Style.Level.NOTICE, "Debt" if debt > 0.005 else "Reserve")
		var approval: float = t["approval"]
		layout.set_figure(_figures["approval"], "%.0f" % approval, Style.Level.CRITICAL if approval < 30.0 else (Style.Level.CAUTION if approval < 45.0 else Style.Level.NOTICE))
		# A government without a majority of its own names its role in place of the word: laws are then motions.
		var role := str(ROLE_TEXT.get(t["role"], ROLE_TEXT["opposition"] if t["in_opposition"] else ""))
		var weak: bool = t["in_opposition"] or t["role"] in ["minority", "opposition"]
		layout.set_figure(_figures["capital"], "%.0f" % t["political_capital"], Style.Level.CAUTION if weak else Style.Level.NOTICE, role if weak and role != "" else "Influence")
		_figures["capital"].tooltip_text = CAPITAL_TEXT if role == "" else "%s\n%s." % [CAPITAL_TEXT, role]
		layout.set_figure(_figures["stations"], "%d" % t["stations"], Style.Level.CAUTION if int(t["stations"]) == 0 else Style.Level.NOTICE)
	economy_entry()
	_refresh_queue()
	_update_quote()
	if _open_window != "":
		_fill_window()
	if build_mode != null:
		build_mode.refresh()


func _refresh_queue() -> void:
	_clear(_queue_box)
	var n: int = orders_page.count()
	layout.set_page_title("Projects", "Projects (%d)" % n if n > 0 else "Projects")
	orders_page.fill(_queue_box)


# ---------------------------------------------------------------------------------------------
# Build panel
# ---------------------------------------------------------------------------------------------

func _on_tool_pressed(id: String) -> void:
	_close_window()
	controller.select_tool(id)


func _sync_bar() -> void:
	for id in _bar_buttons:
		_bar_buttons[id].set_pressed_no_signal(id == controller.tool)


func _rebuild_tool() -> void:
	_sync_bar()
	_clear(_tool_box)
	_clear(_preview_col)
	for child in _tool_header.get_children():
		if child != _tool_title:
			_tool_header.remove_child(child)
			child.queue_free()
	_preview_box = _preview_col
	if controller.tool == "":
		_tool_panel.visible = false
		return
	_tool_panel.visible = true
	var def: Dictionary = controller.tool_def(controller.tool)
	_tool_title.text = Style.units("Build: %s" % def["name"])
	_button(_tool_header, "Preview effect", _on_preview)
	_order_button = _button(_tool_header, "Order", _on_order)
	_collapse_button = _button(_tool_header, "", func(): _set_tool_collapsed(not _tool_collapsed))
	_collapse_button.flat = true
	_set_tool_collapsed(_tool_collapsed)
	var hint := {
		"reservoir": "Click the unit whose reach gets the dam. Choose the capacity.",
		"wells": "Click a unit. Wells raise its pumping capacity.",
		"pipeline": "Click the unit that gives water, then the unit that receives it.",
		"treatment": "Click a unit. The plant sets the treatment level of its supply.",
		"desalination": "Click a unit by the sea or above brackish groundwater. The plant makes drinking water in any weather, at a high running cost.",
		"station": "Click a unit for the station. Station types need research.",
		"flood_protection": "Click a unit. Levees and walls protect its people in the flood zone against a 100-year flood; floods above it still overtop them.",
		"landuse": "Click a unit, then set the shares of forest, wetland, farmland and town. The change takes years to carry out.",
		"wastewater": "Click a unit with a wastewater plant and choose the better treatment level.",
		"wetland": "Click a unit and set its wetland share: lower drains (new farmland), higher restores former wetland. It takes years.",
		"floodplain": "Click a unit on a river. Reconnect former floodplain (levees removed or set back) or dike a retention polder; both lower flood peaks downstream.",
		"storm_water": "Click a unit with a town. Retention basins, unsealing or separate sewers for part of its sealed area: less fast runoff, fewer sewer overflows.",
		"soil_care": "Click a unit with fields. Pay for fixed wheel lanes, lighter machines and cover crops: compacted fields loosen over years.",
		"buffer_strip": "Click a unit with streams beside fields. Pay for strips of trees and grass along the banks: they hold back soil and nutrients and shade the water.",
		"hydropower": "Click a unit on a river with enough water. A weir diverts it to a powerhouse; the reach below keeps the residual flow the law asks for.",
		"hydropower_upgrade": "Click a unit with a hydropower plant. New turbines raise its capacity and design flow.",
		"pumped_storage": "Click a unit in the mountains. An upper and a lower basin store night power for the peak hours; the river is not touched.",
		"wind_park": "Click a unit with open, windy land. The price line shows what the wind of this place gives in an average year; look for many full-load hours.",
		"solar_park": "Click a unit with open, sunny land. The price line shows what the sun of this place gives in an average year.",
		"infiltration_basin": "Click a unit with an aquifer. Basins beside the river let its high water seep into the ground; they silt up and are dried and cleaned every few weeks.",
		"injection_well": "Click a unit with a wastewater plant. Wells put its well-treated wastewater into the aquifer; they clog and are redeveloped every spring.",
		"bank_filtration": "Click a unit on a river with an aquifer. Wells beside the river pump water that seeps through the riverbed: cleaner than the river, gentler on the aquifer.",
		"hazard_protection": "Click a unit in the mountains. Check dams, retention basins and snow bridges protect its intakes, springs and mains: debris flows and avalanches damage them less often.",
		"emergency_power": "Click a unit. Generating sets and fuel for three days keep its waterworks running when the electricity fails.",
		"elevated_storage": "Click a unit. Water from tanks above the towns flows without pumps: some hours more when the electricity fails.",
		"river_restoration": "Click a unit with a straightened or built river. Widen the bed, take out bank protection and let the river shift; the animals follow over years.",
		"fish_pass": "Click a unit with a dam or weir. Fish passes let fish past every barrier of the unit without one: the continuity of its ecological status.",
	}
	# The hint shows until the mouse is over a unit (then the unit line takes its place) and
	# stays on the title as a tooltip.
	_tool_hint = hint[controller.tool]
	_tool_title.tooltip_text = _tool_hint
	_tool_title.mouse_filter = Control.MOUSE_FILTER_STOP
	_capacity_label = null
	if def.get("landscape", false):
		_label(_tool_box, _tool_hint, 12, DIM_TEXT, true)
		controller.landuse.build_controls(_tool_box, controller.tool)
	elif controller.tool != "station" and def["param"] == "":
		# Tools without a size (levees, fish passes, protection works): the hint only.
		_label(_tool_box, _tool_hint, 12, DIM_TEXT, true)
	elif def["param"] != "":
		# Capacity and its slider in one row.
		var line := HBoxContainer.new()
		line.add_theme_constant_override("separation", 8)
		_tool_box.add_child(line)
		_capacity_label = _label(line, "", 13)
		_capacity_label.custom_minimum_size = Vector2(120, 0)
		var slider := HSlider.new()
		slider.min_value = def["min"]
		slider.max_value = def["max"]
		slider.step = def["step"]
		slider.value = controller.capacity
		slider.custom_minimum_size = Vector2(0, 20)
		slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		slider.value_changed.connect(func(v: float): controller.set_capacity(v))
		line.add_child(slider)
		if controller.tool == "treatment":
			controller.landuse.build_controls(_tool_box, "treatment")
	else:
		var stations: Array = api.buildable_stations()
		if stations.is_empty():
			_label(_tool_box, "No station type is available yet. Research rain gauges or stream gauges first.", 12, WARN, true)
		else:
			var options := OptionButton.new()
			for s in stations:
				options.add_item("%s (%s)" % [s["name"], controller.meur(s["cost_meur"])])
			options.item_selected.connect(func(i: int): controller.set_station_type(stations[i]["id"]))
			_tool_box.add_child(options)
			controller.station_type = stations[0]["id"]
	_hover_label = _label(_tool_box, "", 12, DIM_TEXT, true)
	_quote_label = _label(_tool_box, "", 12, TEXT, true)
	_price_button = _button(_tool_box, "Why this price?", func():
		if explain != null and _price_page != "":
			explain.open(_price_page))
	_price_button.theme_type_variation = "LinkLikeButton"
	_price_button.visible = false
	# What the economy has to lose stands above the preview, which fills its own box (`_clear`).
	_economy_label = _label(_preview_col, "", 12, DIM_TEXT, true)
	_economy_label.visible = false
	_economy_label.tooltip_text = "What closes when water is missing, by the rules of the economy. Preview effect shows what this work changes in it."
	_economy_label.mouse_filter = Control.MOUSE_FILTER_STOP
	_preview_box = VBoxContainer.new()
	_preview_box.add_theme_constant_override("separation", 2)
	_preview_col.add_child(_preview_box)
	_label(_preview_box, "Preview effect plays the next seasons with and without the work and compares them.", 12, DIM_TEXT, true)
	_update_quote()


func _on_hover(unit: int) -> void:
	_hover_unit = unit
	if controller.tool in ["landuse", "wastewater", "wetland", "floodplain", "storm_water", "soil_care", "buffer_strip", "river_restoration"]:
		controller.landuse.on_unit(controller.tool, controller.picked["unit"] if controller.picked["unit"] >= 0 else unit)
	_update_quote()


func _unit_text(unit: int) -> String:
	var u: Dictionary = api.unit_info(unit)
	if u.is_empty():
		return ""
	if u.get("foreign", false):
		return "Unit %d belongs to %s: simulated, not governed (%.0f people, demand %.0f m3/d, flow %.2f m3/s)" % [
			unit, u["owner"], u["population"], u["demand_m3d"], u["mean_flow_m3s"]]
	# Plain words for the player: who lives there, what the river carries, how the supply does.
	return "Unit %d%s: %.0f people use %.0f m3 a day; the river carries %.1f m3/s; %.0f %% of the demand delivered, %s" % [
		unit, " (largest town)" if u["capital"] else "", u["population"], u["demand_m3d"],
		u["mean_flow_m3s"], 100.0 * u["reliability"], _treatment_text(u["treatment"])]


## Treatment level of a unit's supply ("none", "basic", "advanced") for a sentence.
func _treatment_text(level: String) -> String:
	return "untreated water" if level == "none" else "%s treatment" % level


func _update_quote() -> void:
	# A comparison for another place or size is out of date.
	if work_preview != null and is_instance_valid(work_preview) and work_preview.about != [controller.kind(), controller.params()]:
		_clear(_preview_box)
	if controller == null or controller.tool == "" or _quote_label == null or not is_instance_valid(_quote_label):
		return
	if _capacity_label != null and is_instance_valid(_capacity_label):
		var def: Dictionary = controller.tool_def(controller.tool)
		_capacity_label.text = Style.units("Capacity: %s %s" % [_fmt_capacity(controller.capacity), def["unit"]])
	_hover_label.text = Style.units(_unit_text(_hover_unit) if _hover_unit >= 0 else _tool_hint)
	var q: Dictionary = controller.quote(_hover_unit)
	var complete: Dictionary = api.quote(controller.kind(), controller.params())
	var exposed := ""  # what the economy there has to lose (economy.gd)
	if q["ok"]:
		var lines := PackedStringArray()
		var seasons := int(q["build_seasons"])
		lines.append("Cost %s, built in %d season%s, running cost %s a year." % [
			controller.meur(q["capex_meur"]), seasons, "" if seasons == 1 else "s", controller.meur(q["running_meur_year"])])
		if q.has("price"):
			lines.append(price_line(q["price"], controller))
		lines.append(q["effect"])
		for w in q["warnings"]:
			lines.append("Note: " + w)
		if economy_panel != null:
			var p: Dictionary = controller.params(_hover_unit)
			var at := int(p.get("to", p.get("unit", -1)))
			exposed = economy_panel.exposure_text(controller.tool, PackedInt32Array([at] if at >= 0 else []))
		_quote_label.text = Style.units("\n".join(lines))
		_quote_label.add_theme_color_override("font_color", GOOD)
		_price_page = q.get("price", {}).get("page", "")
	else:
		_price_page = ""
		_quote_label.text = Style.units("Cannot place: " + q["error"])
		_quote_label.add_theme_color_override("font_color", BAD)
	if _price_button != null and is_instance_valid(_price_button):
		_price_button.visible = _price_page != ""
	if _economy_label != null and is_instance_valid(_economy_label):
		_economy_label.text = Style.units(exposed)
		_economy_label.visible = exposed != ""
	_order_button.disabled = not complete["ok"]


func _fmt_capacity(v: float) -> String:
	return "%.1f" % v if v < 100.0 else "%.0f" % v


func _on_order() -> void:
	var err: String = controller.order()
	if err != "":
		_quote_label.text = Style.units(err)
		_quote_label.add_theme_color_override("font_color", BAD)
		return
	_clear(_preview_box)
	refresh()


## The entry of the Economy window: only with the economic model, fixed with the reason until the window opens.
func economy_entry() -> void:
	var economy: Button = _window_buttons["economy"]
	economy.visible = economy_panel != null and economy_panel.on()
	economy.disabled = economy.visible and not economy_panel.unlocked()
	economy.tooltip_text = economy_panel.entry_tip() if economy.visible else ""


## Runs the preview of the current tool and shows it in the build panel.
func show_preview() -> void:
	_on_preview()


## Opens one of the windows: research, law, supply, budget.
## Moves the open window to a place of its content.
func scroll_window(to: int) -> void:
	(_window.get_meta("scroll") as ScrollContainer).scroll_vertical = to


func open_window(id: String) -> void:
	if id == "economy" and not (economy_panel != null and economy_panel.unlocked()):
		return
	if _open_window != id:
		_toggle_window(id)


## Fills the open window again and keeps its place (a tab or a fold of it changed: economy.gd).
func refill(keep_place := true) -> void:
	var scroll: ScrollContainer = _window.get_meta("scroll")
	var at := scroll.scroll_vertical if keep_place else 0
	if _open_window != "":
		_fill_window()
		await get_tree().process_frame
		scroll.scroll_vertical = at


func _on_preview() -> void:
	if _tool_collapsed:
		_set_tool_collapsed(false)
	_clear(_preview_box)
	work_preview = WorkPreview.new(controller)
	if controller.tool != "station":
		work_preview.more = _on_flow_range
	_preview_box.add_child(work_preview)
	work_preview.start()


## The range of the river flow over many courses of the weather, below the comparison.
func _on_flow_range() -> void:
	if _flow_box != null and is_instance_valid(_flow_box):
		return
	_flow_box = VBoxContainer.new()
	_flow_box.add_theme_constant_override("separation", 2)
	_preview_box.add_child(_flow_box)
	var wait := _label(_flow_box, "Computing the range of the river flow …", 12, DIM_TEXT, true)
	await get_tree().process_frame
	await get_tree().process_frame
	if not is_instance_valid(wait):
		return
	wait.queue_free()
	var result: Dictionary = controller.preview()
	if not result["ok"]:
		_label(_flow_box, "Preview: " + result["error"], 12, BAD, true)
		return
	_draw_preview(_flow_box, result, true)


## Charts of a preview with the notes on the bands. `compact` (build panel): shorter charts and
## the notes folded behind a button.
func _draw_preview(box: VBoxContainer, result: Dictionary, compact := false) -> void:
	var head := HBoxContainer.new()
	box.add_child(head)
	var title := _label(head, "Expected effect (grey: without the action, blue: with it)", 13)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var notes := VBoxContainer.new()
	notes.add_theme_constant_override("separation", 1)
	if compact:
		notes.visible = false
		var toggle := Button.new()
		toggle.flat = true
		toggle.text = "▸ Notes"
		toggle.add_theme_font_size_override("font_size", 12)
		toggle.add_theme_color_override("font_color", DIM_TEXT)
		toggle.focus_mode = Control.FOCUS_NONE
		toggle.pressed.connect(func():
			notes.visible = not notes.visible
			toggle.text = "▾ Notes" if notes.visible else "▸ Notes")
		head.add_child(toggle)
	var series: Array = result["series"]
	for k in series.size():
		var s: Dictionary = series[k]
		# Compact charts name the seasons only under the last one.
		var last := k == series.size() - 1
		var height := (112.0 if last else 84.0) if compact else 132.0
		box.add_child(preview_chart(s, result["seasons"], height, compact and not last))
	box.add_child(notes)
	_label(notes, result["note"], 11, DIM_TEXT, true)
	# Climate of the preview weather as far as the knowledge allows (climate_api.rs).
	var climate = Native.make("UpstreamClimate")
	climate.bind(controller.sim)
	for line in climate.preview_lines():
		_label(notes, line, 11, DIM_TEXT, true)
	if result["width_factor"] < 0.999:
		_label(notes, "Bands are narrowed to %.0f %% by your monitoring and research." % (100.0 * result["width_factor"]), 11, DIM_TEXT, true)
	else:
		_label(notes, "Without research the bands are the full model spread.", 11, DIM_TEXT, true)


# ---------------------------------------------------------------------------------------------
# Windows
# ---------------------------------------------------------------------------------------------

func _toggle_window(id: String) -> void:
	if id == "":
		return
	if _open_window == id:
		_close_window()
		return
	if controller.tool != "":
		controller.select_tool(controller.tool)
	_open_window = id
	layout.open_tray("")
	if hud != null:
		hud.hide_summary()
	_window.visible = true
	_fill_window()
	for k in _window_buttons:
		_window_buttons[k].set_pressed_no_signal(k == id)


func _close_window() -> void:
	_open_window = ""
	_window.visible = false
	for k in _window_buttons:
		_window_buttons[k].set_pressed_no_signal(false)


func _fill_window() -> void:
	_clear(_window_body)
	# Window titles are the names of their top-bar buttons; the subtitle says what the window is for.
	match _open_window:
		"research":
			_set_title("Research", "Knowledge and monitoring technology: the knowledge tree")
			_fill_research()
		"law":
			_set_title("Law", "Water allocation, environmental rules, buildings, public health, fields and roads, energy, food")
			_fill_law()
		"supply":
			_set_title("Supply", "Who received water last season, and why not")
			_fill_supply()
		"budget":
			_set_title("Budget", "Money, approval and maintenance")
			_fill_budget()
		"health":
			_set_title("Health", "Waterborne disease and epidemics")
			if health_panel != null:
				health_panel.fill(self, _window_body)
		"diplomacy":
			_set_title("Diplomacy", "Neighbours, treaties about shared water, complaints and sanctions")
			if diplomacy_panel != null:
				diplomacy_panel.fill(self, _window_body)
		"politics":
			_set_title("Politics", "Seats, the government and its programme, promises")
			if politics_panel != null:
				politics_panel.fill(self, _window_body)
		"energy":
			_set_title("Energy", "Electricity mix, hydropower, emissions and the rivers")
			if energy_panel != null:
				energy_panel.fill(self, _window_body)
		"food":
			_set_title("Food", "Harvests, food trade and the water in it")
			if food_panel != null:
				food_panel.fill(self, _window_body)
		"economy":
			_set_title("Economy", "Output, states, industries and firms")
			if economy_panel != null:
				economy_panel.fill(self, _window_body)


## "+1.25", "-0.40", "0.00" (never "-0.00").
## The mandatory recurring costs of the water fund as rows [text, signed amount, tooltip]
## (upstream_game::mandatory; `t` is api.treasury() for the grant figures). Shared with the
## season report (hud.gd).
static func mandatory_lines(b: Dictionary, t: Dictionary) -> Array:
	var grants_tip := "The fund pays %.0f %% of what municipalities invest in water mains, sewers and the growth of their waterworks (statutory %.0f %%); the programme runs at %.2f times the historic pace. Commitments still to pay: %.0f million EUR." % [
		100.0 * t.get("grant_rate", 0.0), 100.0 * t.get("grant_statutory", 0.0), t.get("grant_pace", 1.0), t.get("grants_outstanding_meur", 0.0)]
	var works_tip := "The municipal waterworks (wells, springs and river intakes of the towns) grow with the demand, and so do their costs. Operation: the fund pays staff and maintenance of the %.1f million m3/day added since the start (%.0f EUR per m3/day and year; the works of 1950 are inside the network line). Investment: the same capacity counts as investment of the municipalities at %.0f EUR per m3/day, of which the fund pays the grant rate (%.0f %% now) over 25 years: that part sits in the line Grants to municipalities. Water from rivers and reservoirs also pays its treatment here; groundwater and springs do not." % [
		t.get("works_added_total_m3d", 0.0) / 1.0e6, t.get("works_opex_eur_per_m3d_year", 0.0),
		t.get("works_eur_per_m3d", 0.0), 100.0 * t.get("grant_rate", 0.0)]
	var network_tip := "Grows with the people connected (length of the mains, which stay when people leave) and the water delivered."
	var office_tip := "Water-rights authorities, staff of the laws in force and the hydrographic service of your station network."
	var research_tip := "Staff and operation of the researched nodes (see the research window)."
	# Only a game with the economic model has it, after the years of the record.
	var levels: Dictionary = t.get("economy", {}).get("water_costs", {})
	if not levels.is_empty():
		var running := "Costs per km and per m3 against the last year before the forecast, without inflation: %s %%, because wages changed by %s %%, building prices by %s %% and materials by %s %%. Electricity comes on top at its own price." % [
			_percent(levels["operation"]), _percent(levels["labour"]), _percent(levels["construction"]), _percent(levels["materials"])]
		network_tip += "\n" + running
		works_tip += "\n" + running
		grants_tip += "\n" + "New grants follow building prices (%s %% without inflation) and the age of the pipes: %.1f %% of the mains and %.1f %% of the sewers are renewed a year." % [
			_percent(levels["construction"]), levels["renewal_supply"], levels["renewal_sewers"]]
		var offices := "Costs against the last year before the forecast, without inflation: %s %%, because wages changed by %s %%." % [
			_percent(levels["offices"]), _percent(levels["labour"])]
		office_tip += "\n" + offices
		research_tip += "\n" + offices
	return [
		["Running cost of the network", -b.get("network_opex", 0.0), network_tip],
		["Municipal waterworks", -b.get("works_opex", 0.0), works_tip],
		["Grants to municipalities", -b.get("grants", 0.0), grants_tip],
		["Water administration and gauges", -b.get("administration", 0.0), office_tip],
		["Research staff", -b.get("research_staff", 0.0), research_tip],
		["Outbreak response", -b.get("outbreak_response", 0.0), "Sampling, boil-water notices, emergency chlorination and tankers when tap water fails or cholera spreads; health care is paid by the health ministry. Treatment, the public-health law, a laboratory and surveillance lower it."],
		["Flood repairs", -b.get("flood_repair", 0.0), "The water fund's share of the damage of floods above the protection. Reservoirs, levees, reconnected floodplains and polders lower it."],
		["Drought emergency supply", -b.get("drought_response", 0.0), "Tankers and emergency wells when sources run dry. Wells, pipelines and storage lower it."],
	]


## The price of a quoted work against the prices of 2020 (`quote()["price"]`).
static func price_line(p: Dictionary, controller) -> String:
	return "At the prices of 2020 it would cost %s. Building it costs %s %% against then, running it %s %%, without general inflation." % [
		controller.meur(p["base_meur"]), _percent(p["building"]), _percent(p["running"])]


## Tooltip of the player's own works in the budget, by `t["economy"]["water_costs"]`: empty without the economic model.
static func own_works_tip(t: Dictionary, building: bool) -> String:
	var levels: Dictionary = t.get("economy", {}).get("water_costs", {})
	if not levels.has("electricity"):
		return ""
	if building:
		return "Works under construction pay the prices of the season. Against the prices of 2020, without inflation: building work %s %%, because wages changed by %s %%; machines and materials %s %%." % [
			_percent(levels["construction"]), _percent(levels["labour"]), _percent(levels["materials"])]
	return "Against the prices of 2020, without inflation: staff, contractors and materials %s %%, because wages changed by %s %%; electricity %s %%." % [
		_percent(levels["operation"]), _percent(levels["labour"]), _percent(levels["electricity"])]


## "+12", "-3", "0": a change in percent.
static func _percent(v: float) -> String:
	var n := roundi(v)
	return "%+d" % n if n != 0 else "0"


func _budget_rows(rows: Array) -> void:
	for entry in rows:
		# Calm by default: a line without money this season is left out.
		if absf(entry[1]) < 0.005:
			continue
		var row := _row(_window_body)
		var name := _cell(row, entry[0], 280, TEXT if absf(entry[1]) >= 0.005 else DIM_TEXT)
		_cell(row, _signed(entry[1]), 80, (GOOD if entry[1] > 0.0 else TEXT) if absf(entry[1]) >= 0.005 else DIM_TEXT)
		if entry[2] != "":
			name.tooltip_text = entry[2]
			name.mouse_filter = Control.MOUSE_FILTER_STOP
		if entry[0] == "Flood repairs":
			ClassMark.add(row, "flood_damage")
		elif entry[0].begins_with("Repairs after ice jams"):
			ClassMark.add(row, "works_damage")


func _signed(v: float) -> String:
	if absf(v) < 0.005:
		return "0.00"
	return "%+.2f" % v


## A volume in m3 for the panels: "35,760 m3", "4.2 million m3".
func _volume(m3: float) -> String:
	if absf(m3) >= 1.0e6:
		return "%.1f million m3" % (m3 / 1.0e6)
	var digits := "%.0f" % m3
	var out := ""
	while digits.length() > 3:
		out = "," + digits.substr(digits.length() - 3) + out
		digits = digits.substr(0, digits.length() - 3)
	return digits + out + " m3"


## A duration in days for the panels: "40 days", "about 3 years".
func _duration(days: float) -> String:
	if days >= 730.0:
		return "%.0f years" % (days / 365.25)
	return "%.0f days" % days


## A thin bar of `value` out of `full`, coloured.
func _meter(value: float, full: float, color: Color, width: float) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.max_value = full
	bar.value = value
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(width, 10)
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	# An ink wash in a hand-drawn outline (style.gd).
	var fill := Style.ink_box(Color(color, 0.45), Color.TRANSPARENT, 0.0, Style.InkBox.Edge.NONE, 0, true)
	var back := Style.ink_box(Style.PAPER_SUNK, Style.INK_3, 0.8, Style.InkBox.Edge.ALL, 0)
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", back)
	return bar


func _set_title(title: String, subtitle: String) -> void:
	_window_title.text = Style.units(title)
	_window_subtitle.text = Style.units(subtitle)


func _row(parent: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	return row


func _cell(row: Control, text: String, width: float, color := TEXT, size := 12) -> Label:
	var l := _label(row, text, size, color)
	l.custom_minimum_size = Vector2(width, 0)
	l.clip_text = true
	return l


func _fill_research() -> void:
	_label(_window_body, "Each node is a real technology, available from the year it first existed. Buying it costs money over its build time and needs its prerequisites; once researched, its staff and operation cost money every year (shown as running). Finished nodes unlock stations and map views and narrow the uncertainty of previews.", 12, DIM_TEXT, true)
	# Filter: all nodes, the ones that can be bought now, the researched ones.
	var filters := _row(_window_body)
	_label(filters, "Show", 12, DIM_TEXT)
	var group := ButtonGroup.new()
	for f in [["all", "All"], ["available", "Can be bought now"], ["owned", "Researched"]]:
		var id: String = f[0]
		var pick := func():
			_research_filter = id
			_fill_window()
		var b := _button(filters, f[1], pick, true)
		b.button_group = group
		b.set_pressed_no_signal(_research_filter == id)
	var list: Array = api.research_list()
	var info: Dictionary = controller.sim.research_info()
	var names := {}
	var owned := {}
	for e in list:
		names[e["id"]] = e["name"]
		owned[e["id"]] = e["owned"]
	var tiers := {}
	for e in list:
		if not tiers.has(e["tier"]):
			tiers[e["tier"]] = []
		tiers[e["tier"]].append(e)
	var keys := tiers.keys()
	keys.sort()
	var shown := 0
	for tier in keys:
		var nodes: Array = tiers[tier].filter(func(e): return _research_shown(e))
		if nodes.is_empty():
			continue
		var done: int = tiers[tier].filter(func(e): return e["owned"]).size()
		var node_info: Dictionary = info.get(nodes[0]["id"], {})
		var head := _row(_window_body)
		var title := _label(head, "Tier %d: %s" % [tier, node_info.get("tier_name", "")], 15)
		title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_label(head, "%d of %d researched" % [done, tiers[tier].size()], 12, DIM_TEXT)
		for e in nodes:
			_research_card(e, info.get(e["id"], {}), names, owned)
			shown += 1
	if shown == 0:
		_label(_window_body, "No node matches this filter.", 12, DIM_TEXT)


## Whether a node passes the filter of the research window.
func _research_shown(e: Dictionary) -> bool:
	match _research_filter:
		"available":
			return not e["owned"] and not e["in_progress"] and (e["blocked"] == "" or e["planned"])
		"owned":
			return e["owned"]
	return true


## One node of the research window: name, year, cost and the Buy button; its prerequisites with
## their state; what it unlocks (research_info.rs).
func _research_card(e: Dictionary, info: Dictionary, names: Dictionary, owned: Dictionary) -> void:
	var available: bool = e["blocked"] == "" and not e["owned"] and not e["in_progress"] and not e["planned"]
	var card := PanelContainer.new()
	# A card: a pale wash with a pen line on the left; ink for what is owned, the model blue for
	# what can be bought or is under way, a faint line for the rest.
	var line_color: Color = Style.INK if e["owned"] else (WITH_COLOR if (available or e["in_progress"] or e["planned"]) else Style.RULE)
	var style := Style.ink_box(Style.PAPER_SUNK if available else Color(Style.PAPER_SUNK, 0.5), line_color, 2.2, Style.InkBox.Edge.LEFT, 7, true)
	card.add_theme_stylebox_override("panel", style)
	_window_body.add_child(card)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 2)
	card.add_child(box)
	var top := _row(box)
	var title := _label(top, e["name"], 14, TEXT if (available or e["owned"]) else Style.INK_2)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	title.custom_minimum_size = Vector2(160, 0)
	var running: float = e.get("running_meur_year", 0.0)
	var running_text := "no running cost" if running < 0.005 else "running %s a year" % controller.meur(running)
	if not e["owned"]:
		_label(top, "from %d  |  %s  |  %d season%s  |  %s" % [e["earliest_year"], controller.meur(e["cost_meur"]), e["build_seasons"], "" if e["build_seasons"] == 1 else "s", running_text], 12, DIM_TEXT)
	else:
		_label(top, running_text, 12, DIM_TEXT)
	var id: String = e["id"]
	if e["owned"]:
		_label(top, "Researched", 13, GOOD)
	elif e["in_progress"]:
		_label(top, "In progress, %d season%s left" % [e["seasons_left"], "" if e["seasons_left"] == 1 else "s"], 13, WITH_COLOR)
	elif e["planned"]:
		_button(top, "Queued (cancel)", func():
			api.unplan_research(id)
			_fill_window())
	elif e["blocked"] != "":
		var why := "Not before %d" % e["earliest_year"] if String(e["blocked"]).begins_with("does not exist") else "Locked"
		var l := _label(top, why, 12, WARN if why.begins_with("Not") else DIM_TEXT)
		l.tooltip_text = e["blocked"]
		l.mouse_filter = Control.MOUSE_FILTER_STOP
	else:
		var buy := _button(top, "Buy", func():
			var err: String = api.plan_research(id)
			if err != "":
				push_warning(err)
			_fill_window())
		buy.custom_minimum_size = Vector2(64, 0)
		buy.tooltip_text = "Queue the research; it starts when the season ends."
	# Prerequisites: done in green, missing in amber.
	var prereq: PackedStringArray = info.get("prereq", PackedStringArray())
	var any: PackedStringArray = info.get("prereq_any", PackedStringArray())
	if not e["owned"] and (not prereq.is_empty() or not any.is_empty()):
		var needs := HFlowContainer.new()
		needs.add_theme_constant_override("h_separation", 10)
		box.add_child(needs)
		_label(needs, "Needs", 12, DIM_TEXT)
		for p in prereq:
			_label(needs, ("✓ " if owned.get(p, false) else "○ ") + names.get(p, p), 12, GOOD if owned.get(p, false) else WARN)
		if not any.is_empty():
			var met := false
			for p in any:
				met = met or owned.get(p, false)
			var alternatives := PackedStringArray()
			for p in any:
				alternatives.append(names.get(p, p))
			_label(needs, ("✓ " if met else "○ ") + "one of: " + ", ".join(alternatives), 12, GOOD if met else WARN)
	# What it unlocks, compact: stations, map views with their levels, features, preview bands; the
	# full lines (with what else a view level needs) are the tooltip.
	var unlocks: Array = info.get("unlocks", [])
	if unlocks.is_empty():
		return
	var stations := PackedStringArray()
	var views := {}  # view name -> levels
	var features := PackedStringArray()
	var bands := PackedStringArray()
	var full := PackedStringArray()
	for u in unlocks:
		full.append("•  " + u["text"])
		match u["kind"]:
			"station":
				stations.append(u["subject"])
			"view":
				if not views.has(u["subject"]):
					views[u["subject"]] = []
				views[u["subject"]].append(u["level"])
			"feature":
				features.append(u["subject"])
			"band":
				bands.append(u["subject"])
	var lines := []
	if not stations.is_empty():
		lines.append(["Stations", ", ".join(stations)])
	if not views.is_empty():
		var parts := PackedStringArray()
		for v in views:
			var levels: Array = views[v]
			var numbers := PackedStringArray(levels.map(func(l): return str(l)))
			parts.append("%s (level%s %s)" % [v, "s" if numbers.size() > 1 else "", ", ".join(numbers)])
		lines.append(["Map views", ", ".join(parts)])
	for f in features:
		lines.append(["Unlocks", f])
	if not bands.is_empty():
		lines.append(["Previews", "narrower bands: " + ", ".join(bands)])
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 10)
	grid.add_theme_constant_override("v_separation", 1)
	grid.tooltip_text = "\n".join(full)
	grid.mouse_filter = Control.MOUSE_FILTER_STOP
	box.add_child(grid)
	for line in lines:
		var k := _label(grid, line[0], 12, DIM_TEXT)
		k.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		k.mouse_filter = Control.MOUSE_FILTER_PASS
		var v := _label(grid, line[1], 12, Style.INK, true)
		v.mouse_filter = Control.MOUSE_FILTER_PASS


func _fill_law() -> void:
	var t: Dictionary = api.treasury()
	_label(_window_body, "In force: " + t["law"], 13, GOOD, true)
	if not t["administers"]:
		_label(_window_body, NO_OFFICE_TEXT, 13, WARN, true)
	elif t["in_opposition"]:
		var until: int = t["next_election_year"]
		_label(_window_body, "You are in opposition%s. You still build, research, pay and enforce, but the government passes the laws. Table a motion: it costs less political capital than a law, the capital is spent whatever the vote, and it passes more often when your approval is high and the groups want the change. What passes is a compromise between the present law and yours." % (
			" until the election before spring %d at least" % until if until > 0 else ""), 13, WARN, true)
	elif t["role"] == "junior":
		_label(_window_body, JUNIOR_TEXT, 13, WARN, true)
	_label(_window_body, "Laws are decided at the end of the turn and come into force after their delay (longer when approval is low). Figures are at full compliance; enforcement raises compliance. Political capital: %.0f." % t["political_capital"], 12, DIM_TEXT, true)
	_law_preview_box = VBoxContainer.new()
	# Sections, folded except the water rules (calm by default; docs/ui-design.md, section 5): a
	# click opens one, the Law button of another window opens its own (show_law_*).
	var all: Array = api.policies()
	var sections := [
		["water", "Water allocation and rivers", all.filter(func(p): return p["water"])],
		["buildings", "Towns and buildings", all.filter(func(p): return p.get("buildings", false))],
		["health", "Public health", all.filter(func(p): return p.get("health", false))],
		["land", "Land, fields and roads", all.filter(func(p): return p.get("land", false))],
		["energy", "Energy and hydropower", all.filter(func(p): return p.get("energy", false))],
		["food", "Food and trade", all.filter(func(p): return p.get("food", false))],
		["transport", "Public transport", all.filter(func(p): return p.get("transport", false))],
	]
	_law_buildings_anchor = null
	_law_health_anchor = null
	_law_land_anchor = null
	_law_energy_anchor = null
	_law_food_anchor = null
	_law_transport_anchor = null
	for sec in sections:
		var laws: Array = sec[2]
		if laws.is_empty():
			continue
		var key: String = sec[0]
		var open: bool = _law_open.get(key, key == "water")
		Style.gap(_window_body, Style.SPACE_1)
		var toggle := Button.new()
		toggle.theme_type_variation = "QuietButton"
		toggle.alignment = HORIZONTAL_ALIGNMENT_LEFT
		toggle.text = "%s  %s (%d law%s)" % ["▾" if open else "▸", sec[1], laws.size(), "" if laws.size() == 1 else "s"]
		toggle.add_theme_font_override("font", Style.font("hand_bold"))
		toggle.add_theme_font_size_override("font_size", 17)
		toggle.pressed.connect(func():
			_law_open[key] = not open
			_fill_window())
		_window_body.add_child(toggle)
		Style.rule(_window_body)
		match key:
			"buildings": _law_buildings_anchor = toggle
			"health": _law_health_anchor = toggle
			"land": _law_land_anchor = toggle
			"energy": _law_energy_anchor = toggle
			"food": _law_food_anchor = toggle
			"transport": _law_transport_anchor = toggle
		if not open:
			continue
		for p in laws:
			_law_row(p)
	_window_body.add_child(_law_preview_box)


## One law: name and state, what it does, the setting in force, the slider or the choice with
## the text of the chosen setting, the cost of a change and the buttons. All texts come from
## `[policy.display]` of the policy table.
func _law_row(p: Dictionary) -> void:
	_window_body.add_child(HSeparator.new())
	var id: String = p["id"]
	var allocation: bool = p["kind"] == "Allocation"
	var head := _row(_window_body)
	var title := _label(head, p["name"], 14)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var state := PackedStringArray()
	if p["pending"]:
		state.append("changes in %d season%s" % [p["pending_seasons"], "" if p["pending_seasons"] == 1 else "s"])
	if p["planned"]:
		state.append("change queued")
	if not state.is_empty():
		_label(head, ", ".join(state), 12, WARN if p["planned"] else DIM_TEXT)
	_label(_window_body, p["explain"], 12, DIM_TEXT, true)
	var now: String = p["level_text"]
	if allocation:
		for c in p["choices"]:
			if c["id"] == p["choice"]:
				now = "%s. %s" % [c["name"], c["explain"]]
	# What is in force; shown while the slider or the choice differs from it (the label next to
	# the slider says it otherwise).
	var in_force := _label(_window_body, "In force: " + now, 12, TEXT, true)
	if p["pending"] and p["pending_text"] != "":
		_label(_window_body, "Coming: " + p["pending_text"], 12, WARN, true)
	var row := _row(_window_body)
	var choice_box: OptionButton = null
	var slider: HSlider = null
	if allocation:
		choice_box = OptionButton.new()
		var selected := 0
		var i := 0
		for c in p["choices"]:
			choice_box.add_item(c["name"])
			if c["id"] == p["choice"]:
				selected = i
			i += 1
		choice_box.select(selected)
		row.add_child(choice_box)
	else:
		slider = HSlider.new()
		slider.min_value = p["min"]
		slider.max_value = p["max"]
		slider.step = p["step"]
		slider.value = p["level"]
		# Screenshots: UPSTREAM_LAW_SLIDER=id=level moves the slider of one law (the quote shows).
		var wanted := OS.get_environment("UPSTREAM_LAW_SLIDER").split("=")
		if wanted.size() == 2 and wanted[0] == id:
			slider.value = float(wanted[1])
		slider.custom_minimum_size = Vector2(220, 20)
		slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(slider)
	var setting := _label(row, "", 13, WITH_COLOR, true)
	var read := func() -> Array:
		if choice_box != null:
			var picked: Dictionary = p["choices"][choice_box.selected]
			return [0.0, picked["id"]]
		# The slider snaps to its steps; within half a step of the level in force it means that level.
		return [p["level"] if absf(slider.value - p["level"]) < 0.5 * slider.step else slider.value, ""]
	var info := _label(_window_body, "", 12, DIM_TEXT, true)
	var update_info := func():
		var v: Array = read.call()
		var same: bool = v[1] == p["choice"] if choice_box != null else v[0] == p["level"]
		if choice_box != null:
			setting.text = Style.units(p["choices"][choice_box.selected]["explain"])
		else:
			setting.text = Style.units(api.policy_level_text(id, v[0]))
		if same:
			setting.text += " (in force)"
		in_force.visible = not same
		var q: Dictionary = api.quote_policy(id, v[0], v[1])
		if q["ok"]:
			info.text = law_cost(q, controller, "" if allocation else api.policy_level_text(id, q["level"]))
			if q["enforcement_meur_year"] > 0.0:
				info.text += " Enforcement up to %s a year." % controller.meur(q["enforcement_meur_year"])
			var groups := PackedStringArray()
			for a in q["approval"]:
				groups.append("%s %+.0f" % [a["group"], a["points"]])
			if not groups.is_empty():
				info.text += " Target approval: " + ", ".join(groups) + "."
			info.text += Politics.law_tail(q)
			info.add_theme_color_override("font_color", WARN if q.get("breaks", "") != "" else DIM_TEXT)
		else:
			var err: String = q["error"]
			info.text = Style.units("This is the law in force; choose another setting." if err == "no change" else err.substr(0, 1).to_upper() + err.substr(1) + ".")
			info.add_theme_color_override("font_color", BAD if err != "no change" else DIM_TEXT)
	if choice_box != null:
		choice_box.item_selected.connect(func(_i: int): update_info.call())
	else:
		slider.value_changed.connect(func(_v: float): update_info.call())
	update_info.call()
	var buttons := _row(_window_body)
	_button(buttons, "Preview effect", func():
		var v: Array = read.call()
		_clear(_law_preview_box)
		# Under the button: a section may have ten laws, and its end is far away.
		_window_body.move_child(_law_preview_box, buttons.get_index() + (1 if _law_preview_box.get_index() > buttons.get_index() else 0))
		var show_economy := func(level: float, choice: String):
			if api.economy_on():
				var economy := WorkPreview.new(controller)
				economy.law = [id, level, choice]
				_law_preview_box.add_child(economy)
				economy.start()
		if p["kind"] in ["NationalTicket", "StateTicket"]:
			# It acts on the travel and not on the water. In opposition the compromise that would pass.
			var q: Dictionary = api.quote_policy(id, v[0], "")
			var level: float = q["level"] if q["ok"] else v[0]
			Tickets.preview(_law_preview_box, api, id, level, api.policy_level_text(id, level))
			if api.economy_on():
				Style.gap(_law_preview_box, Style.SPACE_1)
				Style.text(_law_preview_box, "What else would change", "title")
			show_economy.call(level, "")
			return
		var result: Dictionary = api.preview_policy(id, v[0], v[1])
		if result["ok"]:
			_draw_preview(_law_preview_box, result)
			show_economy.call(v[0], v[1])
		else:
			_label(_law_preview_box, "Preview: " + result["error"], 12, BAD, true))
	var opposition: bool = p["by_motion"]
	_button(buttons, "Table a motion" if opposition else "Enact at end of turn", func():
		var v: Array = read.call()
		var err: String = api.plan_policy(id, v[0], v[1])
		if err != "":
			info.text = Style.units(err)
			info.add_theme_color_override("font_color", BAD)
			Audio.cue("warn")
		else:
			Audio.cue("stamp")
			refresh())
	if p["planned"]:
		_button(buttons, "Cancel queued change", func():
			api.unplan_policy(id)
			refresh())
	if not allocation and absf(p["level"] - p["default"]) > 1e-9:
		_button(buttons, "Move to repeal" if opposition else "Repeal", func():
			api.plan_repeal(id)
			refresh())
	Enforcement.add(self, _window_body, id)


## What a quoted law costs (`quote_policy`), or in opposition the motion for it: its chance and the
## compromise `level_text`. Also used by the climate window.
static func law_cost(q: Dictionary, controller, level_text: String) -> String:
	if not q["motion"]:
		return Style.units("Enacting costs %.1f political capital (you have %.0f), takes effect %d seasons after the next one, costs %s." % [q["capital"], q["have_capital"], q["delay_seasons"], controller.meur(q["money_meur"])])
	var text := "A motion costs %.1f political capital (you have %.0f); the government adopts it with a chance of %.0f %%." % [q["capital"], q["have_capital"], 100.0 * q["chance"]]
	if q.has("blocks"):
		text = "The proposal costs %.1f political capital (you have %.0f); parliament adopts it with a chance of %.0f %%." % [q["capital"], q["have_capital"], 100.0 * q["chance"]]
	if level_text != "":
		text += " It would pass: %s." % level_text.trim_suffix(".")
	return Style.units(text + " In force %d seasons after the next one, costs %s." % [q["delay_seasons"], controller.meur(q["money_meur"])])


## Industry and power stations that take their own water: how much of it came, from where, and how far it follows power generation
## (used by the game) or output (a figure to read only, docs/modules/water-use.md, Works).
func _fill_works(works: Array) -> void:
	if works.is_empty():
		return
	_label(_window_body, "Industry and power stations with their own water", 15)
	ClassMark.add(_window_body, "works_water")
	for w in works:
		var share: float = w["delivered_m3"] / w["requested_m3"]
		var taken: float = maxf(w["river_m3"] + w["wells_m3"], 1.0)
		var row := _row(_window_body)
		_cell(row, w["name"], 170)
		row.add_child(_meter(share, 1.0, GOOD if share > 0.99 else WARN, 150))
		_cell(row, "%.1f %%  (%s of %s)" % [100.0 * share, _volume(w["delivered_m3"]), _volume(w["requested_m3"])], 280, GOOD if share > 0.99 else WARN)
		_label(_window_body, "   %.0f %% from rivers, %.0f %% from their own wells" % [100.0 * w["river_m3"] / taken, 100.0 * w["wells_m3"] / taken], 11, DIM_TEXT, true)
	_label(_window_body, "They pay no water tariff, and nearly all of the water returns to the river. The volumes follow the national record.", 11, DIM_TEXT, true)
	for w in works:
		if w["link"] <= 0.0 or absf(w["link"] - 1.0) < 0.005:
			continue
		var change := "%+.0f %%" % (100.0 * (w["link"] - 1.0))
		if w["linked"]:
			_label(_window_body, "%s: the water follows the generation from coal, oil and gas, %s against the last year of the record." % [w["name"], change], 11, DIM_TEXT, true)
		else:
			_label(_window_body, "%s: if the water followed output, it would differ by %s. The record does not bear this link out, so the game does not use it." % [w["name"], change], 11, DIM_TEXT, true)


func _fill_supply() -> void:
	var o: Dictionary = api.outcome()
	if o.is_empty():
		_label(_window_body, "No season has been simulated yet. Press Next season.", 13, DIM_TEXT, true)
		return
	var rel: float = o["reliability"]
	var season: String = layout.season_name(o["season"], o["year"], controller.sim.last_season().get("start", ""))
	_label(_window_body, "%s: %.1f %% of the water demand was delivered. Safe drinking water for %.0f %% of the people." % [
		season, 100.0 * rel, 100.0 * o["safe_share"]], 14, GOOD if rel > 0.99 else WARN, true)
	# Day Zero.
	var cap: Dictionary = o["capital"]
	var box := VBoxContainer.new()
	_window_body.add_child(box)
	_label(box, "Largest town (unit %d, %.0f people)" % [cap["unit"], cap["population"]], 15)
	_label(box, "Stored water it can fall back on: %s (reservoirs above it and usable groundwater)." % _volume(cap["reserve_m3"]), 12, DIM_TEXT, true)
	if cap["countdown_days"] >= 0.0:
		_label(box, "Day Zero countdown: about %s until that store is empty at the present rate of decline." % _duration(cap["countdown_days"]), 14, BAD, true)
	elif cap["trend_days"] >= 0.0:
		_label(box, "The store is falling; at this rate it would last about %s (no warning yet)." % _duration(cap["trend_days"]), 12, WARN, true)
	else:
		_label(box, "The store is stable or growing: no Day Zero risk now.", 12, GOOD, true)
	_window_body.add_child(HSeparator.new())
	_label(_window_body, "By sector: what was delivered, and why not", 15)
	var idle := PackedStringArray()
	for s in o["sectors"]:
		if s["requested_m3"] <= 0.0:
			idle.append(str(s["name"]))
			continue
		var row := _row(_window_body)
		_cell(row, s["name"], 170)
		row.add_child(_meter(s["reliability"], 1.0, GOOD if s["reliability"] > 0.99 else WARN, 150))
		_cell(row, "%.1f %%  (%s of %s)" % [100.0 * s["reliability"], _volume(s["delivered_m3"]), _volume(s["requested_m3"])], 280, GOOD if s["reliability"] > 0.99 else WARN)
		if not s["reasons"].is_empty():
			var reasons := PackedStringArray()
			for r in s["reasons"].slice(0, 2):
				reasons.append("%s (%.0f m3)" % [r["text"], r["m3"]])
			_label(_window_body, "   because: " + "; ".join(reasons), 11, DIM_TEXT, true)
	if not idle.is_empty():
		_label(_window_body, "No demand this season: %s." % ", ".join(idle), 11, DIM_TEXT, true)
	_fill_works(o.get("works", []))
	if economy_panel != null:
		economy_panel.add_supply_line(_window_body, self)
	_fill_abroad()
	_window_body.add_child(HSeparator.new())
	_label(_window_body, "By unit (worst first)", 15)
	var units: Array = o["units"].duplicate()
	units.sort_custom(func(a, b): return a["reliability"] < b["reliability"])
	if units.filter(func(u): return u["requested_m3"] > 0.0 and u["reliability"] < 0.9995).is_empty():
		_label(_window_body, "Every unit received all the water it asked for.", 12, GOOD)
		return
	var shown := 0
	for u in units:
		if u["requested_m3"] <= 0.0 or shown >= 8:
			continue
		shown += 1
		var row := _row(_window_body)
		_cell(row, "Unit %d" % u["unit"], 86)
		_cell(row, "%.1f %%" % (100.0 * u["reliability"]), 60, GOOD if u["reliability"] > 0.99 else WARN)
		_cell(row, _treatment_text(u["treatment"]), 130, DIM_TEXT)
		if u["why"] != "":
			_cell(row, u["why"], 430, DIM_TEXT, 11)
			_why_link(row, "shortage:%d" % u["unit"])


## Units of the map that belong to neighbours: simulated, not governed, not in the figures above.
func _fill_abroad() -> void:
	var shares: Array = api.neighbour_shares()
	if shares.is_empty():
		return
	_window_body.add_child(HSeparator.new())
	_label(_window_body, "Abroad on the map (simulated, not governed; not in your figures)", 15)
	for n in shares:
		var row := _row(_window_body)
		_cell(row, n["name"], 120)
		_cell(row, "%d units, %.0f km2" % [n["units"], n["area_km2"]], 160, DIM_TEXT)
		_cell(row, "%.0f people, demand %.0f m3/day" % [n["population"], n["demand_m3d"]], 320, DIM_TEXT)


func _fill_budget() -> void:
	var o: Dictionary = api.outcome()
	var t: Dictionary = api.treasury()
	var treasury := "no debt"
	if t["debt_meur"] >= 0.005:
		treasury = "debt " + controller.meur(t["debt_meur"])
	elif t["debt_meur"] <= -0.005:
		treasury = "reserve " + controller.meur(-t["debt_meur"])
	_label(_window_body, "Treasury: %s. Political capital %.0f, approval %.0f, credibility %.0f. Amounts in million EUR." % [
		treasury, t["political_capital"], t["approval"], t["credibility"]], 12, DIM_TEXT, true)
	_window_body.get_child(_window_body.get_child_count() - 1).tooltip_text = "The catchment stands for the whole country: its water volumes are scaled by %.0f for the society model (budget, approval)." % t["scale"]
	_window_body.get_child(_window_body.get_child_count() - 1).mouse_filter = Control.MOUSE_FILTER_STOP
	if o.is_empty():
		return
	var b: Dictionary = o["budget"]
	_label(_window_body, "Last season's budget", 15)
	_budget_rows([["Water levy", b["tax"], ""], ["Tariffs", b["tariff"], ""],
		["Electricity sales", b.get("electricity_sales", 0.0), "The fund's half of the sales of the hydropower plants you built (the other half goes to the operating utility)."],
		["Disaster fund", b.get("disaster_fund", 0.0), "The national disaster fund (Katastrophenfonds, financed by its own share of the income and corporate tax) pays the repair of flood and natural-hazard damage that the water fund books."]])
	_label(_window_body, "Mandatory costs (paid every season)", 13, DIM_TEXT)
	_budget_rows(mandatory_lines(b, t))
	_label(_window_body, "Your decisions", 13, DIM_TEXT)
	_budget_rows([
		["Operation of new projects", -b["project_opex"], own_works_tip(t, false)],
		["Maintenance", -b["maintenance"], own_works_tip(t, false)],
		["Construction", -b["construction"], own_works_tip(t, true)], ["Law enforcement", -b["enforcement"], ""],
		["Research", -b["research"], ""], ["New laws", -b["admin"], ""], ["Interest", -b["interest"], ""],
		["Wind and solar programme", -b.get("renewables_programme", 0.0), "The fund's share of the market premium for the generation the programme added."],
		["Food laws", -b.get("food_programmes", 0.0), "Crop-choice premiums, the irrigation programme, domestic sourcing and the food reserve (Food window)."],
		["Repairs after ice jams, debris flows, avalanches", -b.get("hazard_repair", 0.0), "Supply works damaged by natural hazards this season; protection works (build tool Protection) lower the risk."],
	])
	_label(_window_body, "Lines without money this season are left out.", 11, DIM_TEXT, true)
	if own_works_tip(t, true) != "":
		_label(_window_body, "Prices have moved since 2020: what works cost, and why.", 11, DIM_TEXT, true)
		_why_link(_window_body, "prices")
	var total: float = b["debt_before"] - b["debt_after"]
	var total_row := _row(_window_body)
	_cell(total_row, "Balance of the season", 280)
	_cell(total_row, _signed(total), 80, GOOD if total >= 0.0 else WARN)
	_label(_window_body, "Grants to municipalities: the fund pays %.0f %% of their investment in mains, sewers and the growth of their waterworks (statutory %.0f %%, change it in the law window); %s of earlier commitments are still to be paid over the coming years." % [
		100.0 * t["grant_rate"], 100.0 * t["grant_statutory"], controller.meur(t["grants_outstanding_meur"])], 11, DIM_TEXT, true)
	_window_body.add_child(HSeparator.new())
	var w: Dictionary = o["why"]
	_label(_window_body, "Why approval moved from %.1f to %.1f" % [w["before"], w["after"]], 15)
	var causes: Array = w["causes"].filter(func(c): return absf(c["points"]) >= 0.005)
	causes.sort_custom(func(a, b): return absf(a["points"]) > absf(b["points"]))
	for c in causes:
		var row := _row(_window_body)
		_cell(row, String(c["cause"]).substr(0, 1).to_upper() + String(c["cause"]).substr(1), 300)
		_cell(row, "%+.2f points" % c["points"], 120, GOOD if c["points"] >= 0.0 else BAD)
		if c.get("event", false):
			ClassMark.add(row, "event_effects")
	if causes.is_empty():
		_label(_window_body, "Nothing moved the approval this season.", 12, DIM_TEXT)
	else:
		_why_link(_window_body, "approval")
	_window_body.add_child(HSeparator.new())
	_label(_window_body, "Approval by group", 15)
	for g in t["groups"]:
		var row := _row(_window_body)
		_cell(row, g["name"], 220)
		row.add_child(_meter(g["approval"], 100.0, GOOD if g["approval"] >= 50.0 else WARN, 240))
		_cell(row, "%.0f" % g["approval"], 50, DIM_TEXT)
	_window_body.add_child(HSeparator.new())
	var m := _row(_window_body)
	_cell(m, "Maintenance level of the infrastructure", 300)
	var slider := HSlider.new()
	slider.min_value = 0.0
	slider.max_value = 1.0
	slider.step = 0.05
	slider.value = t["maintenance_level"]
	slider.custom_minimum_size = Vector2(200, 20)
	slider.value_changed.connect(func(v: float):
		api.plan_maintenance(v)
		_refresh_queue())
	m.add_child(slider)
	_label(_window_body, "Full maintenance holds the condition of projects, at a cost; it is set when the season ends.", 11, DIM_TEXT, true)


## Opens the law window scrolled to its Public health section (screenshots: UPSTREAM_PANEL=law_health).
func show_law_health() -> void:
	await _show_law_section("health")


## Opens the law window scrolled to its Land, fields and roads section (screenshots: UPSTREAM_PANEL=law_land).
func show_law_land() -> void:
	await _show_law_section("land")


## Opens the law window scrolled to its Energy and hydropower section (UPSTREAM_PANEL=law_energy).
func show_law_energy() -> void:
	await _show_law_section("energy")


## Opens the law window scrolled to its Food and trade section (UPSTREAM_PANEL=law_food).
func show_law_food() -> void:
	await _show_law_section("food")


## Opens the law window scrolled to its Towns and buildings section (UPSTREAM_PANEL=law_buildings).
func show_law_buildings() -> void:
	await _show_law_section("buildings")


## Opens the law window scrolled to its Public transport section (UPSTREAM_PANEL=law_transport).
func show_law_transport() -> void:
	await _show_law_section("transport")


func _show_law_section(section: String) -> void:
	_law_open[section] = true
	open_window("law")
	await get_tree().process_frame
	await get_tree().process_frame
	var anchors := {"health": _law_health_anchor, "land": _law_land_anchor, "buildings": _law_buildings_anchor, "energy": _law_energy_anchor, "food": _law_food_anchor, "transport": _law_transport_anchor}
	# Untyped: another window may have opened in the two frames, and the heading is gone with the old one.
	var anchor = anchors.get(section)
	if is_instance_valid(anchor):
		var scroll: ScrollContainer = _window.get_meta("scroll")
		scroll.scroll_vertical = int(anchor.position.y) - 8
