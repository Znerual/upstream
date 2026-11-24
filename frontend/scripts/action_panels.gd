extends CanvasLayer
## User interface of the player actions: action bar, build panel with the quote and the
## preview ghost, project queue, event messages after each season, and the windows for
## research, law, supply (the "why" panel with the Day Zero countdown) and budget.
## Everything it shows comes from the Rust extension through `actions.gd`.

const Native := preload("res://scripts/native.gd")

const PANEL_BG := Color(0.10, 0.13, 0.18, 0.88)
const TEXT := Color(0.92, 0.94, 0.97)
const DIM_TEXT := Color(0.66, 0.72, 0.80)
const GOOD := Color(0.45, 0.85, 0.55)
const BAD := Color(0.95, 0.42, 0.38)
const WARN := Color(0.98, 0.76, 0.35)
const WITH_COLOR := Color(0.36, 0.67, 1.0)
const WITHOUT_COLOR := Color(0.70, 0.72, 0.76)
const KIND_COLORS := {
	"shortage": Color(0.98, 0.62, 0.35), "day_zero": Color(1.0, 0.40, 0.38),
	"finished": Color(0.45, 0.85, 0.55), "research": Color(0.55, 0.75, 1.0),
	"law": Color(0.78, 0.62, 0.98), "politics": Color(0.98, 0.85, 0.40),
	"rejected": Color(0.75, 0.75, 0.75), "info": Color(0.92, 0.94, 0.97),
	"wetland": Color(0.40, 0.80, 0.78),
	"health": Color(1.0, 0.56, 0.60),
}

var controller
var api
var build_mode
var layout  # layout.gd

var _bar_buttons := {}
var _window_buttons := {}
var _readout: Label
var _tool_panel: PanelContainer
var _tool_box: VBoxContainer
var _quote_label: Label
var _hover_label: Label
var _order_button: Button
var _preview_box: VBoxContainer
var _capacity_label: Label
var _queue_box: VBoxContainer
var _messages_panel: PanelContainer
var _messages_box: VBoxContainer
var _window: PanelContainer
var _window_title: Label
var _window_body: VBoxContainer
var _open_window := ""
var _hover_unit := -1
var _law_preview_box: VBoxContainer
var health_panel  # health.gd (Health window and epidemic markers), set by main.gd
var _law_health_anchor: Control  # heading of the Public health section of the law window
var _preview_col: VBoxContainer
var _tool_title: Label
var _tool_header: HBoxContainer
var _tool_body: HBoxContainer
var _collapse_button: Button
var _tool_collapsed := false
var _tool_hint := ""


## Band chart of one preview series: for every season the spread without the action (grey,
## left) and with it (blue, right); thin line 5 to 95 percent, bar 25 to 75 percent, dot the
## median.
class BandChart:
	extends Control

	var heading := ""
	var unit := ""
	var seasons: Array = []
	var without: Array = []
	var with_action: Array = []
	var show_seasons := true

	func _init(height := 78.0) -> void:
		custom_minimum_size = Vector2(240, height)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func _draw() -> void:
		var font := ThemeDB.fallback_font
		var low := INF
		var high := -INF
		for b in without + with_action:
			low = minf(low, b["p05"])
			high = maxf(high, b["p95"])
		if low > high:
			return
		if high - low < 1e-9:
			high = low + 1.0
		var pad := 0.05 * (high - low)
		low = maxf(low - pad, 0.0) if low >= 0.0 else low - pad
		high += pad
		draw_string(font, Vector2(2, 12), "%s (%s)" % [heading, unit], HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Color(0.80, 0.85, 0.92))
		var area := Rect2(Vector2(46, 18), size - Vector2(52, 36 if show_seasons else 22))
		draw_rect(area, Color(1, 1, 1, 0.05))
		draw_string(font, Vector2(2, area.position.y + 10), _fmt(high), HORIZONTAL_ALIGNMENT_LEFT, 42, 10, Color(0.66, 0.72, 0.80))
		draw_string(font, Vector2(2, area.end.y), _fmt(low), HORIZONTAL_ALIGNMENT_LEFT, 42, 10, Color(0.66, 0.72, 0.80))
		var n := without.size()
		for i in n:
			var cx := area.position.x + area.size.x * (i + 0.5) / n
			_draw_band(without[i], cx - 7.0, area, low, high, Color(0.70, 0.72, 0.76))
			_draw_band(with_action[i], cx + 7.0, area, low, high, Color(0.36, 0.67, 1.0))
			if show_seasons and i < seasons.size():
				draw_string(font, Vector2(cx - 22, size.y - 3), seasons[i], HORIZONTAL_ALIGNMENT_LEFT, 60, 10, Color(0.66, 0.72, 0.80))

	func _fmt(v: float) -> String:
		if absf(v) >= 100.0:
			return "%.0f" % v
		if absf(v) >= 10.0:
			return "%.1f" % v
		return "%.2f" % v

	func _y(v: float, area: Rect2, low: float, high: float) -> float:
		return area.end.y - area.size.y * (v - low) / (high - low)

	func _draw_band(b: Dictionary, x: float, area: Rect2, low: float, high: float, color: Color) -> void:
		draw_line(Vector2(x, _y(b["p05"], area, low, high)), Vector2(x, _y(b["p95"], area, low, high)), Color(color, 0.7), 1.5)
		var top := _y(b["p75"], area, low, high)
		var bottom := _y(b["p25"], area, low, high)
		draw_rect(Rect2(x - 4.0, top, 8.0, maxf(bottom - top, 1.0)), Color(color, 0.55))
		draw_circle(Vector2(x, _y(b["p50"], area, low, high)), 2.5, color)


func setup(p_controller, p_build_mode, p_layout) -> void:
	layout = p_layout
	controller = p_controller
	api = controller.api
	build_mode = p_build_mode
	_build_bar()
	_build_tool_panel()
	_build_queue()
	_build_messages()
	_build_window()
	controller.tool_changed.connect(_rebuild_tool)
	controller.selection_changed.connect(_update_quote)
	build_mode.hovered.connect(_on_hover)
	refresh()


# ---------------------------------------------------------------------------------------------
# Building blocks
# ---------------------------------------------------------------------------------------------

func _label(parent: Control, text: String, font_size := 13, color := TEXT, wrap := false) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(100, 0)
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


func _button(parent: Control, text: String, callback: Callable, toggle := false) -> Button:
	var b := Button.new()
	b.text = text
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
	# Top bar groups: resources, build tools, windows (the climate window follows from
	# climate_panel.gd).
	var resources: HBoxContainer = layout.add_top_group()
	_readout = _label(resources, "", 13)
	_readout.tooltip_text = "Debt (or reserve), political capital, approval and number of stations."
	_readout.mouse_filter = Control.MOUSE_FILTER_STOP
	var tools: HBoxContainer = layout.add_top_group(4)
	_label(tools, "Build", 12, DIM_TEXT)
	for t in controller.TOOLS:
		var id: String = t["id"]
		if not controller.tool_available(id):
			continue
		var b := _button(tools, t["name"], func(): _on_tool_pressed(id), true)
		b.tooltip_text = "Build mode: %s. Click a unit on the map." % t["name"]
		_bar_buttons[id] = b
	var windows: HBoxContainer = layout.add_top_group(4)
	for entry in [["research", "Research"], ["law", "Law"], ["supply", "Supply"], ["budget", "Budget"], ["health", "Health"]]:
		var id: String = entry[0]
		_window_buttons[id] = _button(windows, entry[1], func(): _toggle_window(id), true)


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


func _build_messages() -> void:
	# Top centre of the map area.
	var made: Array = layout.add_region_panel(false, 440, 0.6)
	_messages_panel = made[0]
	_messages_box = made[1]
	_messages_panel.visible = false


func _build_window() -> void:
	_window = layout.add_window(Vector2(820, 640), Color(0.09, 0.115, 0.16, 0.985))
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", 5)
	_window.add_child(outer)
	var header := HBoxContainer.new()
	outer.add_child(header)
	_window_title = _label(header, "", 18)
	_window_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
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
		var money := "Debt %s" % controller.meur(t["debt_meur"])
		if t["debt_meur"] < 0.0:
			money = "Reserve %s" % controller.meur(-t["debt_meur"])
		_readout.text = "%s  |  Political capital %.0f  |  Approval %.0f  |  Stations %d  %s" % [
			money, t["political_capital"], t["approval"], t["stations"],
			"" if api.status() == "running" else api.status()]
	_refresh_queue()
	_update_quote()
	if _open_window != "":
		_fill_window()
	if build_mode != null:
		build_mode.refresh()


## Shows the messages of the season that just ended.
func show_messages() -> void:
	_clear(_messages_box)
	var outcome: Dictionary = api.outcome()
	var messages: Array = outcome.get("messages", [])
	if messages.is_empty():
		_messages_panel.visible = false
		return
	_messages_panel.visible = true
	var head := HBoxContainer.new()
	_messages_box.add_child(head)
	var title := _label(head, "%s %d: events" % [outcome["season"], outcome["year"]], 14)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_button(head, "Dismiss", func(): _messages_panel.visible = false)
	var shown := 0
	for m in messages:
		if shown >= 7:
			_label(_messages_box, "... %d more (see Supply and Budget)" % (messages.size() - shown), 12, DIM_TEXT)
			break
		_label(_messages_box, m["text"], 12, KIND_COLORS.get(m["kind"], TEXT), true)
		shown += 1


func _refresh_queue() -> void:
	_clear(_queue_box)
	var list: Array = api.projects()
	layout.set_page_title("Projects", "Projects (%d)" % list.size() if not list.is_empty() else "Projects")
	_label(_queue_box, "Projects", 14)
	if list.is_empty():
		_label(_queue_box, "Nothing ordered. Pick a tool in the action bar and click a unit.", 12, DIM_TEXT)
	var shown := 0
	for p in list:
		if shown >= 4:
			_label(_queue_box, "... %d more" % (list.size() - shown), 12, DIM_TEXT)
			break
		shown += 1
		var row := HBoxContainer.new()
		_queue_box.add_child(row)
		var status := ""
		var color := TEXT
		if p["planned"]:
			status = "queued, starts when the season ends (%d seasons to build)" % p["seasons_left"]
			color = WARN
		elif p["building"]:
			status = "building, %d seasons left" % p["seasons_left"]
			color = WITH_COLOR
		else:
			status = "working, condition %.0f %%" % (100.0 * p["condition"])
			color = GOOD
		var l := _label(row, "%s: %s" % [p["label"], status], 12, color)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.custom_minimum_size = Vector2(100, 0)
		if p["planned"]:
			var index: int = p["index"]
			_button(row, "x", func():
				api.unplan(index)
				refresh())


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
	_tool_title.text = "Build: %s" % def["name"]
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
		"station": "Click a unit for the station. Station types need research.",
		"landuse": "Click a unit, then set the shares of forest, wetland, farmland and town. The change takes years to carry out.",
		"wastewater": "Click a unit with a wastewater plant and choose the better treatment level.",
		"wetland": "Click a unit and set its wetland share: lower drains (new farmland), higher restores former wetland. It takes years.",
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
	_label(_preview_col, "Preview effect shows the expected effect with and without the action.", 12, DIM_TEXT, true)
	_update_quote()


func _on_hover(unit: int) -> void:
	_hover_unit = unit
	if controller.tool in ["landuse", "wastewater", "wetland"]:
		controller.landuse.on_unit(controller.tool, controller.picked["unit"] if controller.picked["unit"] >= 0 else unit)
	_update_quote()


func _unit_text(unit: int) -> String:
	var u: Dictionary = api.unit_info(unit)
	if u.is_empty():
		return ""
	return "Unit %d%s: %.0f people, demand %.0f m3/d, flow %.2f m3/s, wells +%.0f m3/d, treatment %s, supplied %.0f %%" % [
		unit, " (largest town)" if u["capital"] else "", u["population"], u["demand_m3d"],
		u["mean_flow_m3s"], u["wells_m3d"], u["treatment"], 100.0 * u["reliability"]]


func _update_quote() -> void:
	if controller == null or controller.tool == "" or _quote_label == null or not is_instance_valid(_quote_label):
		return
	if _capacity_label != null and is_instance_valid(_capacity_label):
		var def: Dictionary = controller.tool_def(controller.tool)
		_capacity_label.text = "Capacity: %s %s" % [_fmt_capacity(controller.capacity), def["unit"]]
	_hover_label.text = _unit_text(_hover_unit) if _hover_unit >= 0 else _tool_hint
	var q: Dictionary = controller.quote(_hover_unit)
	var complete: Dictionary = api.quote(controller.kind(), controller.params())
	if q["ok"]:
		var lines := PackedStringArray()
		lines.append("Cost %s, build time %d seasons, running cost %s per year." % [
			controller.meur(q["capex_meur"]), q["build_seasons"], controller.meur(q["running_meur_year"])])
		lines.append(q["effect"])
		for w in q["warnings"]:
			lines.append("Note: " + w)
		_quote_label.text = "\n".join(lines)
		_quote_label.add_theme_color_override("font_color", GOOD)
	else:
		_quote_label.text = "Cannot place: " + q["error"]
		_quote_label.add_theme_color_override("font_color", BAD)
	_order_button.disabled = not complete["ok"]


func _fmt_capacity(v: float) -> String:
	return "%.1f" % v if v < 100.0 else "%.0f" % v


func _on_order() -> void:
	var err: String = controller.order()
	if err != "":
		_quote_label.text = err
		_quote_label.add_theme_color_override("font_color", BAD)
		return
	_clear(_preview_box)
	refresh()


## Runs the preview of the current tool and shows it in the build panel.
func show_preview() -> void:
	_on_preview()


## Opens one of the windows: research, law, supply, budget.
func open_window(id: String) -> void:
	if _open_window != id:
		_toggle_window(id)


func _on_preview() -> void:
	if _tool_collapsed:
		_set_tool_collapsed(false)
	_clear(_preview_box)
	var result: Dictionary = controller.preview()
	if not result["ok"]:
		_label(_preview_box, "Preview: " + result["error"], 12, BAD, true)
		return
	_draw_preview(_preview_box, result, true)


## Charts of a preview with the notes on the bands. `compact` (build panel): shorter charts and
## the notes folded behind a button.
func _draw_preview(box: VBoxContainer, result: Dictionary, compact := false) -> void:
	var head := HBoxContainer.new()
	box.add_child(head)
	var title := _label(head, "Expected effect (grey: without, blue: with)", 13)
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
		var chart := BandChart.new((60.0 if last else 46.0) if compact else 78.0)
		chart.show_seasons = last or not compact
		chart.heading = s["label"]
		chart.unit = s["unit"]
		chart.seasons = result["seasons"]
		chart.without = s["without"]
		chart.with_action = s["with"]
		box.add_child(chart)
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
	_messages_panel.visible = false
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
	match _open_window:
		"research":
			_window_title.text = "Research: the knowledge tree"
			_fill_research()
		"law":
			_window_title.text = "Water law"
			_fill_law()
		"supply":
			_window_title.text = "Supply reliability and why"
			_fill_supply()
		"budget":
			_window_title.text = "Budget and approval"
			_fill_budget()
		"health":
			_window_title.text = "Public health"
			if health_panel != null:
				health_panel.fill(self, _window_body)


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
	var t: Dictionary = api.treasury()
	_label(_window_body, "Each node is a real technology with the year it first existed. Buying takes money over its build time; prerequisites must be finished. Finished nodes narrow the preview bands and unlock stations.", 12, DIM_TEXT, true)
	var head := _row(_window_body)
	_cell(head, "Node", 240, DIM_TEXT)
	_cell(head, "Tier", 30, DIM_TEXT)
	_cell(head, "From", 40, DIM_TEXT)
	_cell(head, "Cost", 72, DIM_TEXT)
	_cell(head, "Seasons", 52, DIM_TEXT)
	_cell(head, "Status", 280, DIM_TEXT)
	var list: Array = api.research_list()
	for e in list:
		var row := _row(_window_body)
		_cell(row, e["name"], 240, TEXT if (e["blocked"] == "" or e["owned"]) else DIM_TEXT)
		_cell(row, "%d" % e["tier"], 30, DIM_TEXT)
		_cell(row, "%d" % e["earliest_year"], 40, DIM_TEXT)
		_cell(row, controller.meur(e["cost_meur"]), 72, DIM_TEXT)
		_cell(row, "%d" % e["build_seasons"], 52, DIM_TEXT)
		var id: String = e["id"]
		if e["owned"]:
			_cell(row, "researched", 280, GOOD)
		elif e["in_progress"]:
			_cell(row, "in progress, %d seasons left" % e["seasons_left"], 280, WITH_COLOR)
		elif e["planned"]:
			_button(row, "Queued (cancel)", func():
				api.unplan_research(id)
				_fill_window())
		elif e["blocked"] != "":
			var l := _cell(row, e["blocked"], 280, DIM_TEXT, 11)
			l.tooltip_text = e["blocked"]
		else:
			_button(row, "Buy", func():
				var err: String = api.plan_research(id)
				if err != "":
					push_warning(err)
				_fill_window())


func _fill_law() -> void:
	var t: Dictionary = api.treasury()
	_label(_window_body, "In force: " + t["law"], 13, GOOD, true)
	_label(_window_body, "Laws are decided at the end of the turn and come into force after their delay (longer when approval is low). Political capital: %.0f." % t["political_capital"], 12, DIM_TEXT, true)
	_law_preview_box = VBoxContainer.new()
	for p in api.policies():
		if not p["water"]:
			continue
		_law_row(p)
	# Public health: boil-water notices and hygiene against waterborne epidemics.
	var health_laws: Array = api.policies().filter(func(p): return p.get("health", false))
	_law_health_anchor = null
	if not health_laws.is_empty():
		_window_body.add_child(HSeparator.new())
		_law_health_anchor = _label(_window_body, "Public health", 15)
		_label(_window_body, "Boil-water notices and hygiene promotion cut the exposure to waterborne pathogens (cholera: the dose from the tap and the spread between people). Strictness 1 cuts it by 80 % at full compliance.", 12, DIM_TEXT, true)
		for p in health_laws:
			_law_row(p)
	_window_body.add_child(_law_preview_box)


func _law_row(p: Dictionary) -> void:
	_window_body.add_child(HSeparator.new())
	var id: String = p["id"]
	var head := _row(_window_body)
	_cell(head, p["name"], 260, TEXT, 14)
	var state := ""
	if p["kind"] == "Allocation":
		state = "now: " + p["choice"]
	else:
		state = "now: %.2f" % p["level"]
	if p["pending"]:
		state += ", changes in %d seasons" % p["pending_seasons"]
	if p["planned"]:
		state += ", change queued"
	_cell(head, state, 400, WARN if p["planned"] else DIM_TEXT)
	var row := _row(_window_body)
	var choice_box: OptionButton = null
	var slider: HSlider = null
	var level_label: Label = null
	if p["kind"] == "Allocation":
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
		slider.step = (p["max"] - p["min"]) / 40.0
		slider.value = p["level"]
		slider.custom_minimum_size = Vector2(240, 20)
		row.add_child(slider)
		level_label = _label(row, "%.2f" % p["level"], 13)
		slider.value_changed.connect(func(v: float): level_label.text = "%.2f" % v)
	var read := func() -> Array:
		if choice_box != null:
			var picked: Dictionary = p["choices"][choice_box.selected]
			return [0.0, picked["id"]]
		return [slider.value, ""]
	var info := _label(_window_body, "", 12, DIM_TEXT, true)
	var update_info := func():
		var v: Array = read.call()
		var q: Dictionary = api.quote_policy(id, v[0], v[1])
		if q["ok"]:
			info.text = "Enacting costs %.1f political capital (you have %.0f), takes effect %d seasons after the next one, costs %s." % [q["capital"], q["have_capital"], q["delay_seasons"], controller.meur(q["money_meur"])]
			info.add_theme_color_override("font_color", DIM_TEXT)
		else:
			info.text = q["error"] if q["error"] != "no change" else "This is the law in force; choose another setting."
			info.add_theme_color_override("font_color", BAD if q["error"] != "no change" else DIM_TEXT)
	if choice_box != null:
		choice_box.item_selected.connect(func(_i: int): update_info.call())
	else:
		slider.value_changed.connect(func(_v: float): update_info.call())
	update_info.call()
	var buttons := _row(_window_body)
	_button(buttons, "Preview effect", func():
		var v: Array = read.call()
		_clear(_law_preview_box)
		var result: Dictionary = api.preview_policy(id, v[0], v[1])
		if result["ok"]:
			_draw_preview(_law_preview_box, result)
		else:
			_label(_law_preview_box, "Preview: " + result["error"], 12, BAD, true))
	_button(buttons, "Enact at end of turn", func():
		var v: Array = read.call()
		var err: String = api.plan_policy(id, v[0], v[1])
		if err != "":
			info.text = err
			info.add_theme_color_override("font_color", BAD)
		else:
			refresh())
	if p["planned"]:
		_button(buttons, "Cancel queued change", func():
			api.unplan_policy(id)
			refresh())
	if p["kind"] != "Allocation" and absf(p["level"] - p["min"]) > 1e-9 and id != "tariff":
		_button(buttons, "Repeal", func():
			api.plan_repeal(id)
			refresh())


func _fill_supply() -> void:
	var o: Dictionary = api.outcome()
	if o.is_empty():
		_label(_window_body, "No season has been simulated yet. Press Next season.", 13, DIM_TEXT, true)
		return
	var rel: float = o["reliability"]
	_label(_window_body, "%s %d: %.1f %% of the water demand was delivered. Safe drinking water for %.0f %% of the people." % [
		o["season"], o["year"], 100.0 * rel, 100.0 * o["safe_share"]], 14, GOOD if rel > 0.99 else WARN, true)
	# Day Zero.
	var cap: Dictionary = o["capital"]
	var box := VBoxContainer.new()
	_window_body.add_child(box)
	_label(box, "Largest town (unit %d, %.0f people)" % [cap["unit"], cap["population"]], 14)
	_label(box, "Stored water it can fall back on: %.0f m3 (reservoirs above it and usable groundwater)." % cap["reserve_m3"], 12, DIM_TEXT, true)
	if cap["countdown_days"] >= 0.0:
		_label(box, "Day Zero countdown: about %.0f days until that store is empty at the present rate of decline." % cap["countdown_days"], 14, BAD, true)
	elif cap["trend_days"] >= 0.0:
		_label(box, "The store is falling; at this rate it would last about %.0f days (no warning yet)." % cap["trend_days"], 12, WARN, true)
	else:
		_label(box, "The store is stable or growing: no Day Zero risk now.", 12, GOOD, true)
	_window_body.add_child(HSeparator.new())
	_label(_window_body, "By sector: why the demand was not met", 14)
	for s in o["sectors"]:
		var row := _row(_window_body)
		_cell(row, s["name"], 170)
		var bar := ProgressBar.new()
		bar.max_value = 1.0
		bar.value = s["reliability"]
		bar.show_percentage = false
		bar.custom_minimum_size = Vector2(150, 12)
		bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(bar)
		_cell(row, "%.1f %%  (%.0f of %.0f m3)" % [100.0 * s["reliability"], s["delivered_m3"], s["requested_m3"]], 250, GOOD if s["reliability"] > 0.99 else WARN)
		if not s["reasons"].is_empty():
			var reasons := PackedStringArray()
			for r in s["reasons"].slice(0, 2):
				reasons.append("%s (%.0f m3)" % [r["text"], r["m3"]])
			_label(_window_body, "   because: " + "; ".join(reasons), 11, DIM_TEXT, true)
	_window_body.add_child(HSeparator.new())
	_label(_window_body, "By unit (worst first)", 14)
	var units: Array = o["units"].duplicate()
	units.sort_custom(func(a, b): return a["reliability"] < b["reliability"])
	var shown := 0
	for u in units:
		if u["requested_m3"] <= 0.0 or shown >= 8:
			continue
		shown += 1
		var row := _row(_window_body)
		_cell(row, "Unit %d" % u["unit"], 60)
		_cell(row, "%.1f %%" % (100.0 * u["reliability"]), 60, GOOD if u["reliability"] > 0.99 else WARN)
		_cell(row, "treatment %s" % u["treatment"], 120, DIM_TEXT)
		if u["why"] != "":
			_cell(row, u["why"], 480, DIM_TEXT, 11)


func _fill_budget() -> void:
	var o: Dictionary = api.outcome()
	var t: Dictionary = api.treasury()
	_label(_window_body, "Money is in million EUR. The catchment stands for the country: volumes are scaled by %.0f for the society model. Debt %s, political capital %.0f, approval %.0f, credibility %.0f." % [
		t["scale"], controller.meur(t["debt_meur"]), t["political_capital"], t["approval"], t["credibility"]], 12, DIM_TEXT, true)
	if o.is_empty():
		return
	var b: Dictionary = o["budget"]
	_label(_window_body, "Last season's budget", 14)
	for entry in [
		["Water levy and tariffs", b["tax"] + b["tariff"]], ["Running cost of the network", -b["fixed_opex"]],
		["Operation of new projects", -b["project_opex"]], ["Maintenance", -b["maintenance"]],
		["Construction", -b["construction"]], ["Law enforcement", -b["enforcement"]],
		["Research", -b["research"]], ["New laws", -b["admin"]], ["Interest", -b["interest"]],
	]:
		var row := _row(_window_body)
		_cell(row, entry[0], 280)
		_cell(row, "%+.2f" % entry[1], 80, GOOD if entry[1] >= 0.0 else TEXT)
	_label(_window_body, "Debt: %.1f to %.1f" % [b["debt_before"], b["debt_after"]], 12, DIM_TEXT)
	_window_body.add_child(HSeparator.new())
	var w: Dictionary = o["why"]
	_label(_window_body, "Why approval moved from %.1f to %.1f" % [w["before"], w["after"]], 14)
	for c in w["causes"]:
		var row := _row(_window_body)
		_cell(row, c["cause"], 300)
		_cell(row, "%+.2f points" % c["points"], 120, GOOD if c["points"] >= 0.0 else BAD)
	_window_body.add_child(HSeparator.new())
	_label(_window_body, "Approval by group", 14)
	for g in t["groups"]:
		var row := _row(_window_body)
		_cell(row, g["id"], 180)
		var bar := ProgressBar.new()
		bar.max_value = 100.0
		bar.value = g["approval"]
		bar.show_percentage = false
		bar.custom_minimum_size = Vector2(240, 10)
		bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(bar)
		_cell(row, "%.0f" % g["approval"], 50, DIM_TEXT)
	_window_body.add_child(HSeparator.new())
	var m := _row(_window_body)
	_cell(m, "Maintenance level of the infrastructure", 300)
	var slider := HSlider.new()
	slider.min_value = 0.0
	slider.max_value = 1.0
	slider.step = 0.05
	slider.value = 0.5
	slider.custom_minimum_size = Vector2(200, 20)
	slider.value_changed.connect(func(v: float): api.plan_maintenance(v))
	m.add_child(slider)
	_label(_window_body, "Full maintenance holds the condition of projects, at a cost; it is set when the season ends.", 11, DIM_TEXT, true)


## Opens the law window scrolled to its Public health section (screenshots: UPSTREAM_PANEL=law_health).
func show_law_health() -> void:
	open_window("law")
	await get_tree().process_frame
	await get_tree().process_frame
	if _law_health_anchor != null and is_instance_valid(_law_health_anchor):
		var scroll: ScrollContainer = _window.get_meta("scroll")
		scroll.scroll_vertical = int(_law_health_anchor.position.y) - 8
