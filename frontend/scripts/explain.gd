extends Node
## The chain of causes (docs/modules/explain.md): the page "Why" of the right dock. From a dry tap,
## sick people, a flood or a fallen approval the player follows the causes back, one page per click;
## every page moves the map to its place. The pages come from `UpstreamActions.explain_cause`
## (explain/causes.rs); this script keeps the trail and draws.
##
## It is also the place that knows how to open what an explanation or an advisor points to
## (`open_target`): an order of the build tray, a window, a map view, another page, the water balance.

const Style := preload("res://scripts/style.gd")
const Words := preload("res://scripts/explain_words.gd")

const PAGE := "Why"
const TEXTS := {
	"back": "Back",
	"close": "Close",
	"questions": "What do you want to know?",
	"none": "Nothing to explain yet. Press Next season.",
	"gone": "This question has no answer this season.",
	"evidence": "What the rules rest on",
	"rest": "What remains",
	"needs": "What would tell more",
	"act": "What you can do",
	"parts": "What is behind it",
	"hint": "Choose a line to follow it. The map shows the place.",
	"end": "The chain ends here.",
	"show": "Show on the map",
}

signal focus_requested(units: PackedInt32Array, kicker: String, line: String)
## A page was opened (the tutorial counts them).
signal page_opened(id: String)

var api
var sites  # sites.gd or null
var layout
var controller  # actions.gd
var action_panels
var climate_panel
var views
var balance  # water_balance.gd
var transport  # transport_map.gd
var danger  # danger_map.gd
var trail := PackedStringArray()  # ids of the pages from the question to the one shown

var _page: VBoxContainer


func setup(p_controller, p_layout, p_sites) -> void:
	controller = p_controller
	api = controller.api
	layout = p_layout
	sites = p_sites
	_page = layout.add_page(PAGE)
	_show_tab(false)


## Whether a question has an answer this season (a "Why?" link is drawn only then).
func has_cause(id: String) -> bool:
	return not api.explain_cause(id).is_empty()


## Opens the page `id`: a question starts a new trail, a cause goes on with the present one.
func open(id: String, follow := false) -> void:
	if not follow:
		trail.clear()
	if trail.is_empty() or trail[trail.size() - 1] != id:
		# A page that is already in the trail goes back to it.
		var at := trail.find(id)
		if at >= 0:
			trail.resize(at + 1)
		else:
			trail.append(id)
	_show_tab(true)
	layout.set_collapsed(false, false)
	layout.show_page(PAGE)
	_fill(true)
	page_opened.emit(id)


## The list of questions of the season.
func open_questions() -> void:
	trail.clear()
	_show_tab(true)
	layout.set_collapsed(false, false)
	layout.show_page(PAGE)
	_fill(false)


func close() -> void:
	trail.clear()
	_show_tab(false)
	layout.show_page("Season")
	focus_requested.emit(PackedInt32Array(), "", "")


func is_open() -> bool:
	var scroll: Control = layout._tab_pages[PAGE]
	return not layout.right_tabs.is_tab_hidden(layout.right_tabs.get_tab_idx_from_control(scroll))


func back() -> void:
	if trail.size() <= 1:
		open_questions()
		return
	trail.resize(trail.size() - 1)
	_fill(true)


## A new season: the questions change; a page that no longer has an answer gives way to the list.
func refresh() -> void:
	if not is_open():
		return
	while not trail.is_empty() and not has_cause(trail[trail.size() - 1]):
		trail.resize(trail.size() - 1)
	_fill(false)


func save_state() -> Dictionary:
	return {"open": is_open(), "trail": trail}


func restore_state(state: Dictionary) -> void:
	trail = state.get("trail", PackedStringArray())
	_show_tab(state.get("open", false))
	refresh()


func _show_tab(shown: bool) -> void:
	var tabs: TabContainer = layout.right_tabs
	tabs.set_tab_hidden(tabs.get_tab_idx_from_control(layout._tab_pages[PAGE]), not shown)


func _clear() -> void:
	for child in _page.get_children():
		_page.remove_child(child)
		child.queue_free()


func _words(text: String) -> String:
	return Words.places(text, sites)


# ---------------------------------------------------------------------------------------------
# The page
# ---------------------------------------------------------------------------------------------

func _fill(focus: bool) -> void:
	_clear()
	var page: Dictionary = api.explain_cause(trail[trail.size() - 1]) if not trail.is_empty() else {}
	_head(page)
	if page.is_empty():
		_questions()
		return
	var units: PackedInt32Array = page["units"]
	Style.text(_page, _words(page["title"]), "headline", true)
	if page["text"] != "":
		Style.text(_page, _words(page["text"]), "body", true)
	for f in page["figures"]:
		_figure(f)
	if not page["links"].is_empty():
		Style.gap(_page, Style.SPACE_1)
		Style.text(_page, TEXTS["parts"], "kicker")
		Style.rule(_page, Style.HAIRLINE, Style.INK)
		for l in page["links"]:
			_link(l)
	if not page["evidence"].is_empty():
		Style.gap(_page, Style.SPACE_1)
		Style.text(_page, TEXTS["evidence"], "kicker")
		Style.rule(_page, Style.HAIRLINE, Style.INK)
		for e in page["evidence"]:
			var row := HBoxContainer.new()
			row.add_theme_constant_override("separation", Style.SPACE_2)
			_page.add_child(row)
			Style.text(row, e["label"], "small", true).size_flags_stretch_ratio = 1.6
			var kind := Style.text(row, _words(e["value"]), "small", true)
			kind.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	if page["rest"] != "":
		var box := PanelContainer.new()
		box.add_theme_stylebox_override("panel", Style.story_box(Style.Level.NOTE))
		_page.add_child(box)
		var rest := VBoxContainer.new()
		rest.add_theme_constant_override("separation", 0)
		box.add_child(rest)
		Style.text(rest, TEXTS["rest"], "kicker")
		Style.text(rest, _words(page["rest"]), "small", true)
	_targets(TEXTS["needs"], page["needs"], units)
	_targets(TEXTS["act"], page["act"], units)
	if focus:
		_focus(units, page["kicker"], page["title"])


## Back, the trail and Close.
func _head(page: Dictionary) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_2)
	_page.add_child(row)
	if not trail.is_empty():
		_link_button(row, TEXTS["back"], back)
	var kicker := Style.text(row, page.get("kicker", ""), "kicker")
	kicker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	kicker.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_link_button(row, TEXTS["close"], close)
	if trail.size() > 1:
		# The way here; each step goes back to its page.
		var flow := HFlowContainer.new()
		flow.add_theme_constant_override("h_separation", 2)
		flow.add_theme_constant_override("v_separation", 0)
		_page.add_child(flow)
		for i in trail.size() - 1:
			var id := trail[i]
			var step: Dictionary = api.explain_cause(id)
			if step.is_empty():
				continue
			_link_button(flow, "%s ›" % step["kicker"], func(): open(id, true)).tooltip_text = Style.units(_words(step["title"]))


func _questions() -> void:
	var roots: Array = api.explain_roots()
	if roots.is_empty():
		Style.text(_page, TEXTS["none"], "body", true)
		return
	Style.text(_page, TEXTS["questions"], "title", true)
	for r in roots:
		var id: String = r["id"]
		var row := _row_panel(_page, func(): open(id))
		var words := VBoxContainer.new()
		words.add_theme_constant_override("separation", 0)
		words.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(words)
		_quiet(Style.text(words, r["kicker"], "kicker"))
		_quiet(Style.text(words, _words(r["title"]), "data", true))


## A number: name, value, and where it comes from.
func _figure(f: Dictionary) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_2)
	_page.add_child(row)
	Style.text(row, f["label"], "label", true).size_flags_stretch_ratio = 1.1
	var right := VBoxContainer.new()
	right.add_theme_constant_override("separation", -2)
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(right)
	var value := Style.text(right, _words(f["value"]), "data", true, Style.INK if f["known"] else Style.INK_2)
	value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	if f["known"]:
		var source := Style.text(right, f["source"], "caption")
		source.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT


## A cause: a row that opens its page (or shows its place), its value, and a bar for its share.
func _link(l: Dictionary) -> void:
	var id: String = l["id"]
	var units: PackedInt32Array = l["units"]
	var target: String = l["open"]
	var action := Callable()
	if id != "":
		action = func(): open(id, true)
	elif target != "":
		action = func(): open_target(target, units)
	elif not units.is_empty():
		action = func(): _focus(units, "", l["text"])
	var panel := _row_panel(_page, action)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 1)
	box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_child(box)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_2)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(row)
	var text := _words(l["text"]) + (" ›" if id != "" else "")
	_quiet(Style.text(row, text, "data" if id != "" else "label", true)).size_flags_stretch_ratio = 1.6
	var value := _quiet(Style.text(row, _words(l["value"]), "data", true, Style.INK if l["known"] else Style.INK_2))
	value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	var share: float = l["share"]
	if not is_nan(share):
		var bar := ShareBar.new()
		bar.share = share
		box.add_child(bar)
	if id != "" and target.begins_with("transport:"):
		_link_button(box, "Show on the map", func(): open_target(target, units))
	if l["known"]:
		panel.tooltip_text = Style.units("%s: %s" % [l["source"], l["value"]])


func _targets(title: String, list: Array, units: PackedInt32Array) -> void:
	if list.is_empty():
		return
	Style.gap(_page, Style.SPACE_1)
	Style.text(_page, title, "kicker")
	for t in list:
		var target: String = t["open"]
		var b := _link_button(_page, t["text"], func(): open_target(target, units))
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT


func _link_button(parent: Control, text: String, callback: Callable) -> Button:
	var b := Button.new()
	b.theme_type_variation = "LinkLikeButton"
	b.text = Style.units(text)
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _quiet(label: Label) -> Label:
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return label


## A row that lights up under the mouse and answers a click.
func _row_panel(parent: Control, action: Callable) -> PanelContainer:
	var panel := PanelContainer.new()
	panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var calm := Style.ink_box(Color.TRANSPARENT, Style.RULE, 1.0, Style.InkBox.Edge.BOTTOM, 4)
	panel.add_theme_stylebox_override("panel", calm)
	parent.add_child(panel)
	if not action.is_valid():
		return panel
	var lit := Style.ink_box(Style.PAPER_SUNK, Style.INK, 1.2, Style.InkBox.Edge.BOTTOM, 4, true)
	panel.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	panel.mouse_entered.connect(func(): panel.add_theme_stylebox_override("panel", lit))
	panel.mouse_exited.connect(func(): panel.add_theme_stylebox_override("panel", calm))
	panel.gui_input.connect(func(e: InputEvent):
		if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
			# After the event: the page is rebuilt and this row with it.
			action.call_deferred())
	return panel


func _focus(units: PackedInt32Array, kicker: String, line: String) -> void:
	focus_requested.emit(units, kicker, Style.units(_words(line)) if not units.is_empty() else "")


## Opens what an explanation or an advisor points to, for the place in `units`.
func open_target(target: String, units := PackedInt32Array()) -> void:
	var kind := target.get_slice(":", 0)
	var id := target.substr(kind.length() + 1)
	match kind:
		"window":
			action_panels.open_window(id)
		"law":
			action_panels.call("show_law_" + id)
		"tool":
			action_panels._close_window()
			if not controller.tool_available(id):
				return
			if controller.tool != id:
				controller.select_tool(id)
			# One place: the tool starts there.
			if units.size() == 1 and id != "pipeline":
				controller.pick(units[0])
				action_panels._on_hover(units[0])
		"climate":
			if climate_panel.available():
				climate_panel.open()
		"view":
			action_panels._close_window()
			views.select_view(id)
		"cause":
			action_panels._close_window()
			open(id if has_cause(id) else id.get_slice(":", 0))
		"transport":
			# The rest of the target is the id of a link, which holds a ":" itself.
			action_panels._close_window()
			transport.show_link(id)
		"travel":
			action_panels._close_window()
			transport.show_travel(id)
		"danger":
			action_panels._close_window()
			danger.show_target(id)
		"diagram":
			balance.open("above:" + id)


## A thin bar of the share a cause explains: to the right in ink for more, in rust for less.
class ShareBar:
	extends Control

	var share := 0.0

	func _init() -> void:
		custom_minimum_size = Vector2(0, 5)
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		draw_rect(Rect2(0, 1, size.x, 3), Style.PAPER_DEEP)
		draw_rect(Rect2(0, 1, size.x * clampf(absf(share), 0.0, 1.0), 3), Style.SERIES_WARM if share < 0.0 else Style.SERIES_MODEL)
