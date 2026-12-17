extends Node
## Layout shell of the interface. It owns the regions of the screen and nothing else; the
## other scripts fill them:
##
##   top bar     one row in three zones: the season and Next season (`top_time`), the figures of the
##               country as tiles that open their window (`top_figures`, `add_figure`), the tools as
##               outlined buttons with an icon (`top_tools`, `add_tool`). A tool with ▾ unfolds a tray
##               under the bar (`add_tray`); one tray is open at a time
##   left dock   collapsible, scrollable: tabs for the map views (views.gd) and the search for regions
##               (analysis.gd); below it the first goals (`left_foot`, goals.gd)
##   right dock  tabs Season, Projects, Inspector (hud.gd, action_panels.gd, views.gd)
##   centre      free map area; the legend or the build panel at its bottom, event messages
##               at its top (added by their scripts)
##   status      one line along the bottom edge: what the player looks at (catchment, hovered
##               unit) on the left, the navigation hint and the About button on the right
##   overlay     windows (research, law, supply, budget, climate), below the top bar
##
## The regions are Godot containers: the docks sit left and right of the map area in one
## row, so they never cover each other, the top bar or the status line. Dock widths follow
## the viewport width (`_fit`). Panels that can grow taller than their region scroll
## (`FitScroll`).

const Style := preload("res://scripts/style.gd")
const PANEL_BG := Style.PAPER_PANEL
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const MARGIN := Style.SPACE_2

var top_bar: HFlowContainer  # the three zones of the top bar
var top_time: HBoxContainer
var top_figures: HBoxContainer
var top_tools: HBoxContainer
var left_body: VBoxContainer  # the map views, first tab of the left dock
var left_tabs: TabContainer
var left_foot: VBoxContainer  # below the left dock
var right_tabs: TabContainer
var region: Control  # free map area between the docks
var top_slot: VBoxContainer  # top centre of the region
var bottom_slot: VBoxContainer  # bottom centre of the region
var overlay: Control  # windows
var status_label: Label
var hint_label: Label  # navigation hint, right of the status line
var about_button: Button  # opens the About window (technical details of the map), hud.gd connects it

var _built := false
var _ui: CanvasLayer
var _overlay_layer: CanvasLayer
var _top_panel: PanelContainer
var _left_dock: PanelContainer
var _left_toggle: Button
var _left_column: VBoxContainer
var _trays := {}  # id -> [panel, button, word on the button]
var _right_dock: PanelContainer
var _right_toggle: Button
var _status_panel: PanelContainer
var _tab_pages := {}
var _fit_scrolls: Array = []
var _windows: Array = []  # [panel, preferred size]
var _scrim: ColorRect  # fades the map and the docks while a window is open


## Scroll container that is as tall as its content up to `max_height`, then scrolls.
class FitScroll:
	extends ScrollContainer

	var max_height := 400.0:
		set(value):
			max_height = value
			_refit()
	var _content: Control

	func _init() -> void:
		horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED

	## Adds the content and follows its minimum size.
	func hold(content: Control) -> void:
		_content = content
		add_child(content)
		content.minimum_size_changed.connect(_refit)
		_refit()

	func _refit() -> void:
		if _content != null:
			custom_minimum_size.y = minf(_content.get_combined_minimum_size().y, max_height)


## Panel style of the design system (paper, hairline border, shadow). `bg` is kept for the
## callers that pass their own colour; a dark colour of the old palette gets the paper.
static func style(bg: Color, margin := 8) -> StyleBox:
	return Style.panel_box(bg if bg.get_luminance() > 0.5 else Style.PAPER_PANEL, margin)


func _ignore(c: Control) -> Control:
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return c


func build() -> void:
	_ui = CanvasLayer.new()
	_ui.layer = Style.LAYER_UI
	add_child(_ui)
	var root := VBoxContainer.new()
	root.set_anchors_preset(Control.PRESET_FULL_RECT)
	root.add_theme_constant_override("separation", MARGIN)
	_ignore(root)
	_ui.add_child(root)

	# Top bar.
	var top_margin := _margin_box(root, true)
	_top_panel = PanelContainer.new()
	# The top bar is the masthead strip of the page: paper with a heavy ink rule below.
	var masthead := Style.ink_box(Style.PAPER, Style.INK, 2.2, Style.InkBox.Edge.BOTTOM, 8, false, true)
	_top_panel.add_theme_stylebox_override("panel", masthead)
	top_margin.add_child(_top_panel)
	top_bar = HFlowContainer.new()
	top_bar.add_theme_constant_override("h_separation", 10)
	top_bar.add_theme_constant_override("v_separation", 6)
	_top_panel.add_child(top_bar)
	top_time = _zone(12)
	top_figures = _zone(5)
	# The figures take the free width, so the tools stand at the right edge.
	top_figures.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top_tools = _zone(5)
	get_tree().node_added.connect(_on_node_added)

	# Middle row: left dock, free region, right dock.
	var middle := HBoxContainer.new()
	middle.add_theme_constant_override("separation", MARGIN)
	_ignore(middle)
	var mid_margin := MarginContainer.new()
	mid_margin.size_flags_vertical = Control.SIZE_EXPAND_FILL
	mid_margin.add_theme_constant_override("margin_left", MARGIN)
	mid_margin.add_theme_constant_override("margin_right", MARGIN)
	_ignore(mid_margin)
	root.add_child(mid_margin)
	mid_margin.add_child(middle)

	_left_column = VBoxContainer.new()
	_left_column.add_theme_constant_override("separation", MARGIN)
	_ignore(_left_column)
	middle.add_child(_left_column)
	_left_dock = _make_dock(_left_column, true)
	left_foot = VBoxContainer.new()
	_ignore(left_foot)
	left_foot.minimum_size_changed.connect(func(): _fit.call_deferred())
	_left_column.add_child(left_foot)
	region = Control.new()
	region.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	region.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_ignore(region)
	middle.add_child(region)
	_right_dock = _make_dock(middle, false)

	top_slot = VBoxContainer.new()
	top_slot.set_anchors_preset(Control.PRESET_TOP_WIDE)
	_ignore(top_slot)
	region.add_child(top_slot)
	bottom_slot = VBoxContainer.new()
	bottom_slot.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	bottom_slot.grow_vertical = Control.GROW_DIRECTION_BEGIN
	bottom_slot.alignment = BoxContainer.ALIGNMENT_END
	_ignore(bottom_slot)
	region.add_child(bottom_slot)

	# Status line.
	var status_margin := _margin_box(root, false)
	_status_panel = PanelContainer.new()
	_status_panel.add_theme_stylebox_override("panel", Style.panel_box(Style.PAPER, 5, false))
	status_margin.add_child(_status_panel)
	var status_row := HBoxContainer.new()
	status_row.add_theme_constant_override("separation", 12)
	_status_panel.add_child(status_row)
	status_label = Label.new()
	status_label.add_theme_font_size_override("font_size", 12)
	status_label.add_theme_color_override("font_color", TEXT)
	status_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	status_label.clip_text = true
	status_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	status_label.mouse_filter = Control.MOUSE_FILTER_STOP
	status_row.add_child(status_label)
	hint_label = Label.new()
	hint_label.add_theme_font_size_override("font_size", 12)
	hint_label.add_theme_color_override("font_color", DIM_TEXT)
	hint_label.text = "Drag to pan, wheel to zoom, click to inspect"
	status_row.add_child(hint_label)
	about_button = Button.new()
	about_button.text = "About this map"
	about_button.flat = true
	about_button.focus_mode = Control.FOCUS_NONE
	about_button.add_theme_font_size_override("font_size", 12)
	about_button.add_theme_color_override("font_color", DIM_TEXT)
	about_button.add_theme_constant_override("v_separation", 0)
	about_button.custom_minimum_size = Vector2(0, 16)
	status_row.add_child(about_button)

	# Windows lie in their own layer, under the top bar.
	_overlay_layer = CanvasLayer.new()
	_overlay_layer.layer = Style.LAYER_WINDOWS
	add_child(_overlay_layer)
	# A window takes the attention: the paper scrim fades what lies behind it.
	_scrim = ColorRect.new()
	_scrim.color = Color(Style.MAP_PAPER, 0.72)
	_scrim.set_anchors_preset(Control.PRESET_FULL_RECT)
	_scrim.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_scrim.visible = false
	_overlay_layer.add_child(_scrim)
	overlay = Control.new()
	overlay.set_anchors_preset(Control.PRESET_FULL_RECT)
	_ignore(overlay)
	_overlay_layer.add_child(overlay)

	_built = true
	get_viewport().size_changed.connect(_fit)
	_top_panel.resized.connect(_fit)
	_fit.call_deferred()


func _margin_box(parent: Control, top: bool) -> MarginContainer:
	var m := MarginContainer.new()
	m.add_theme_constant_override("margin_left", MARGIN)
	m.add_theme_constant_override("margin_right", MARGIN)
	m.add_theme_constant_override("margin_top", MARGIN if top else 0)
	m.add_theme_constant_override("margin_bottom", 0 if top else MARGIN)
	_ignore(m)
	parent.add_child(m)
	return m


## A dock: header with a collapse button, then the body. The left dock holds a scrolling
## VBox, the right dock a TabContainer.
func _make_dock(parent: Control, left: bool) -> PanelContainer:
	var dock := PanelContainer.new()
	dock.add_theme_stylebox_override("panel", style(PANEL_BG, 8))
	dock.size_flags_vertical = Control.SIZE_SHRINK_BEGIN  # as tall as its content, then it scrolls
	parent.add_child(dock)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 6)
	dock.add_child(box)
	var toggle := Button.new()
	toggle.flat = true
	toggle.alignment = HORIZONTAL_ALIGNMENT_LEFT
	toggle.add_theme_font_size_override("font_size", 13)
	toggle.add_theme_color_override("font_color", DIM_TEXT)
	toggle.focus_mode = Control.FOCUS_NONE
	box.add_child(toggle)
	if left:
		_left_dock = dock
		_left_toggle = toggle
		left_tabs = _make_tabs(box)
		left_body = _tab_page(left_tabs, "Map views", 3)
		toggle.pressed.connect(func(): set_collapsed(true, left_tabs.visible))
	else:
		_right_dock = dock
		_right_toggle = toggle
		right_tabs = _make_tabs(box)
		toggle.pressed.connect(func(): set_collapsed(false, right_tabs.visible))
	set_collapsed(left, false)
	return dock


func _make_tabs(parent: Control) -> TabContainer:
	var tabs := TabContainer.new()
	tabs.add_theme_font_size_override("font_size", 13)
	tabs.add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	parent.add_child(tabs)
	return tabs


## Collapses or expands a dock (the left one holds the map views, the right one the report).
func set_collapsed(left: bool, collapsed: bool) -> void:
	if left:
		left_tabs.visible = not collapsed
		_left_toggle.text = "▸ Map" if collapsed else ("▾ Map views, find regions" if left_tabs.get_tab_count() > 1 else "▾ Map views")
		_left_dock.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	else:
		right_tabs.visible = not collapsed
		_right_toggle.text = "◂ Report" if collapsed else "▾ Report, projects, inspector"
		_right_dock.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_fit()


## A scroll container that is as tall as its content up to the free height minus `reserve`.
func _fit_scroll(parent: Control, reserve: float) -> FitScroll:
	var scroll := FitScroll.new()
	scroll.set_meta("share", 1.0)
	scroll.set_meta("reserve", reserve)
	parent.add_child(scroll)
	_fit_scrolls.append(scroll)
	return scroll


## Moves a page of the right dock to a tab position.
func move_page(title: String, index: int) -> void:
	right_tabs.move_child(_tab_pages[title], index)


## A page (tab) of the right dock; the content scrolls. Returns the VBox to fill.
func add_page(title: String) -> VBoxContainer:
	return _tab_page(right_tabs, title, 6)


## A page of the left dock, beside the map views.
func add_left_page(title: String) -> VBoxContainer:
	var box := _tab_page(left_tabs, title, 6)
	set_collapsed(true, not left_tabs.visible)  # the head names the second tab
	return box


func _tab_page(tabs: TabContainer, title: String, separation: int) -> VBoxContainer:
	var scroll := _fit_scroll(tabs, 96.0)
	scroll.name = title
	if tabs == left_tabs:
		scroll.set_meta("left", true)
	var box := VBoxContainer.new()
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	box.add_theme_constant_override("separation", separation)
	scroll.hold(box)
	_tab_pages[title] = scroll
	return box


func set_page_title(title: String, text: String) -> void:
	var scroll: Control = _tab_pages.get(title)
	if scroll != null:
		right_tabs.set_tab_title(right_tabs.get_tab_idx_from_control(scroll), text)


func show_page(title: String) -> void:
	var scroll: Control = _tab_pages.get(title)
	if scroll == null:
		return
	var left := scroll.get_parent() == left_tabs
	var tabs := left_tabs if left else right_tabs
	if left and not tabs.visible:
		set_collapsed(true, false)
	tabs.current_tab = tabs.get_tab_idx_from_control(scroll)


func shown_page(left: bool) -> String:
	var tabs := left_tabs if left else right_tabs
	return str(tabs.get_current_tab_control().name) if tabs.visible and tabs.get_current_tab_control() != null else ""


func _zone(spacing: int) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", spacing)
	row.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	top_bar.add_child(row)
	return row


## Everything that takes a click shows the hand of the mouse.
func _on_node_added(node: Node) -> void:
	if node is BaseButton and (node as BaseButton).mouse_default_cursor_shape == Control.CURSOR_ARROW:
		(node as BaseButton).mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND


## A tool of the top bar: an outlined button with the icon `icon` (assets/icons) over its word.
func add_tool(text: String, icon: String, tooltip: String, callback: Callable, toggle := false) -> Button:
	var b := Button.new()
	b.theme_type_variation = "ToolbarButton"
	b.text = text
	b.icon = Style.icon(icon)
	b.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	b.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
	b.focus_mode = Control.FOCUS_NONE
	b.toggle_mode = toggle
	b.tooltip_text = tooltip
	b.custom_minimum_size = Vector2(60, 0)
	b.pressed.connect(callback)
	top_tools.add_child(b)
	return b


## A figure of the top bar: its name in small capitals over the value, as a button that opens what stands
## behind it. Returns the button; `set_figure` changes the value.
func add_figure(name: String, tooltip: String, callback: Callable) -> Button:
	var b := Button.new()
	b.theme_type_variation = "FigureButton"
	b.focus_mode = Control.FOCUS_NONE
	b.tooltip_text = tooltip
	b.pressed.connect(callback)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", -2)
	box.set_anchors_preset(Control.PRESET_FULL_RECT)
	box.offset_left = 8
	box.offset_right = -8
	box.offset_top = 3
	_ignore(box)
	b.add_child(box)
	var kicker := Style.text(box, name, "kicker")
	var value := Style.text(box, "", "data")
	value.add_theme_font_size_override("font_size", 17)
	for l in [kicker, value]:
		_ignore(l)
	b.set_meta("labels", [kicker, value])
	box.minimum_size_changed.connect(func(): b.custom_minimum_size = box.get_combined_minimum_size() + Vector2(16, 7))
	top_figures.add_child(b)
	return b


## Value of a figure, coloured by an alert level (Style.Level).
func set_figure(b: Button, value: String, level := Style.Level.NOTICE, name := "") -> void:
	var labels: Array = b.get_meta("labels")
	labels[1].text = Style.units(value)
	labels[1].add_theme_color_override("font_color", Style.level_color(level))
	if name != "":
		labels[0].text = name.to_upper()


## A tool of the top bar that unfolds a tray under it. Returns the HFlowContainer to fill.
func add_tray(id: String, text: String, icon: String, tooltip: String) -> HFlowContainer:
	var b := add_tool(text + " ▾", icon, tooltip, func(): open_tray("" if tray_open(id) else id), true)
	var made := add_top_tray()
	made[0].visible = false
	_trays[id] = [made[0], b]
	return made[1]


## Opens one tray and folds the others; "" folds all.
func open_tray(id: String) -> void:
	for key in _trays:
		_trays[key][0].visible = key == id
		_trays[key][1].set_pressed_no_signal(key == id)


func tray_open(id: String) -> bool:
	return _trays[id][0].visible


func tray_button(id: String) -> Button:
	return _trays[id][1]


## A tray at the top of the free region, under the top bar (the build tools when they are
## unfolded), so that the top bar keeps one row. Returns [panel, HFlowContainer content].
func add_top_tray() -> Array:
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", Style.panel_box(Style.PAPER_PANEL, Style.SPACE_2))
	panel.set_anchors_preset(Control.PRESET_TOP_WIDE)
	panel.offset_left = 0.0
	panel.offset_right = 0.0
	panel.offset_top = 0.0
	panel.z_index = 1
	region.add_child(panel)
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", 4)
	flow.add_theme_constant_override("v_separation", 4)
	panel.add_child(flow)
	return [panel, flow]


## A panel in the free region (messages at the top, legend or build panel at the bottom),
## centred in its slot; it scrolls beyond `max_share` of the region height. Returns
## [panel, VBox content].
func add_region_panel(bottom: bool, min_width: float, max_share := 0.8) -> Array:
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", style(PANEL_BG, 10))
	panel.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	panel.custom_minimum_size = Vector2(min_width, 0)
	(bottom_slot if bottom else top_slot).add_child(panel)
	var scroll := _fit_scroll(panel, 0.0)
	scroll.set_meta("share", max_share)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 5)
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.hold(box)
	return [panel, box]


## A window: centred in the overlay, as large as `preferred` but never larger than the
## screen below the top bar. Returns the panel; the caller fills it.
func add_window(preferred: Vector2, bg: Color) -> PanelContainer:
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", Style.panel_box(Style.PAPER, Style.SPACE_4, true, Style.INK_3) if bg.get_luminance() < 0.5 else style(bg, 10))
	panel.visible = false
	panel.visibility_changed.connect(_update_scrim)
	overlay.add_child(panel)
	_windows.append([panel, preferred])
	_fit.call_deferred()
	return panel


func _update_scrim() -> void:
	var any := false
	for w in _windows:
		any = any or (w[0] as Control).visible
	_scrim.visible = any


## The free map area between the docks in viewport pixels (the map is centred in it).
func free_rect() -> Rect2:
	return region.get_global_rect()


## Screen rectangles of the visible panels inside the free map area (legend, build panel,
## messages): map labels keep clear of them.
func covered_rects() -> Array:
	var out := []
	for slot in [top_slot, bottom_slot]:
		for child in slot.get_children():
			if child is Control and child.visible:
				out.append(child.get_global_rect())
	return out


## "Summer 1950"; a season that starts in the year before the one it counts to (a winter from
## December) is "Winter 1950/51". Shared by the panels that name seasons.
static func season_name(season: String, year: int, start_date: String) -> String:
	var start_year := int(start_date.substr(0, 4))
	if start_year > 0 and start_year != year:
		return "%s %d/%02d" % [season, start_year, year % 100]
	return "%s %d" % [season, year]


func set_status(text: String) -> void:
	status_label.text = Style.units(text)
	status_label.tooltip_text = text


## Adapts the dock widths, the heights of the scrolling panels and the windows to the viewport.
func _fit() -> void:
	if not _built or not is_inside_tree():
		return
	var vp := get_viewport().get_visible_rect().size
	_left_column.custom_minimum_size.x = clampf(vp.x * 0.19, 250.0, 330.0) if left_tabs.visible else 0.0
	_right_dock.custom_minimum_size.x = clampf(vp.x * 0.25, 310.0, 460.0) if right_tabs.visible else 0.0
	var region_height := maxf(vp.y - _top_panel.size.y - 70.0, 200.0)
	for s in _fit_scrolls:
		var foot := left_foot.get_combined_minimum_size().y if s.has_meta("left") else 0.0
		s.max_height = maxf(region_height * float(s.get_meta("share")) - float(s.get_meta("reserve")) - foot, 80.0)
	var top := _top_panel.get_global_rect().end.y + MARGIN
	overlay.offset_top = top
	var bottom := _status_panel.size.y + 2.0 * MARGIN
	overlay.offset_bottom = -bottom
	var avail := Vector2(vp.x, vp.y - top - bottom)
	for w in _windows:
		var panel: PanelContainer = w[0]
		var wanted: Vector2 = w[1]
		var fitted := Vector2(minf(wanted.x, avail.x - 24.0), minf(wanted.y, avail.y - 24.0))
		panel.set_anchors_preset(Control.PRESET_CENTER)
		panel.grow_horizontal = Control.GROW_DIRECTION_BOTH
		panel.grow_vertical = Control.GROW_DIRECTION_BOTH
		panel.offset_left = -fitted.x / 2.0
		panel.offset_right = fitted.x / 2.0
		panel.offset_top = -fitted.y / 2.0
		panel.offset_bottom = fitted.y / 2.0
