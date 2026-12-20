extends Node
## Find regions (docs/modules/analysis.md): the state of the country at a glance and a search for regions
## with a problem, without a click on every one of them. Second tab of the left dock.
##
## The player picks measures (`UpstreamActions.region_measures`), sets a limit for each and combines them
## with all or any. The matching regions stay in colour on the map, darker the farther they are beyond
## the limit, all others fade (terrain shader `find_units`, views.gd `set_find`); a list ranks them and a
## click flies there. Regions whose value nobody knows are hatched and counted apart: the search shows
## nothing that the map views hide. Ready searches stand at the top with the number of regions they find
## now; the player's own ones are kept in `user://settings.cfg` (section `searches`).
##
## UPSTREAM_FIND=<ready search>|<measure>:<limit>[,<measure>:<limit>...] starts a search in automated runs;
## UPSTREAM_FIND_PICK=1 also flies to the first region after each season.

const Style := preload("res://scripts/style.gd")
const MapDetail := preload("res://scripts/map_detail.gd")

const PAGE := "Find regions"
const ENV_VAR := "UPSTREAM_FIND"
const SETTINGS := "user://settings.cfg"
const SECTION := "searches"
## Rows of the list before "Show more", and of the search by name.
const ROWS := 12
const NAME_ROWS := 10

## Ready searches: the conditions of the state of the country, worst news first.
const READY := [
	{"id": "thirst", "name": "Too little water", "conditions": [["delivered", 95.0]]},
	{"id": "untreated", "name": "Untreated tap water", "conditions": [["untreated", 500.0]]},
	{"id": "flood", "name": "Towns without levees", "conditions": [["flood_zone", 500.0]]},
	{"id": "ecology", "name": "Rivers in poor health", "conditions": [["ecology", 4.0]]},
	{"id": "stress", "name": "Too much water taken", "conditions": [["stress", 20.0]]},
	{"id": "low_flow", "name": "Rivers running low", "conditions": [["flow", 40.0]]},
	{"id": "nitrate", "name": "Nitrate in rivers", "conditions": [["nitrate", 25.0]]},
	{"id": "hazards", "name": "Hit by avalanches or debris", "conditions": [["hazards", 1.0]]},
]
## What helps against a problem: targets of explain.gd `open_target` with the word on the button.
const HELP := {
	"delivered": [["tool:wells", "Wells"], ["tool:reservoir", "Reservoir"], ["tool:pipeline", "Pipeline"]],
	"missing": [["tool:wells", "Wells"], ["tool:reservoir", "Reservoir"], ["tool:pipeline", "Pipeline"]],
	"untreated": [["tool:treatment", "Plant"]],
	"own_wells": [["window:budget", "Budget"]],
	"stress": [["window:law", "Law"], ["tool:reservoir", "Reservoir"]],
	"flow": [["window:law", "Law"], ["tool:reservoir", "Reservoir"]],
	"ecology": [["tool:river_restoration", "River restoration"], ["tool:fish_pass", "Fish pass"]],
	"nitrate": [["tool:buffer_strip", "Buffer strips"], ["window:law", "Law"]],
	"bacteria": [["tool:wastewater", "Sewage"]],
	"sediment": [["tool:soil_care", "Soil care"], ["tool:buffer_strip", "Buffer strips"]],
	"soil": [["tool:soil_care", "Soil care"]],
	"groundwater": [["tool:infiltration_basin", "Recharge basin"]],
	"built": [["window:law", "Law"]],
	"flood_zone": [["tool:flood_protection", "Levees"], ["window:law", "Law"]],
	"hazards": [["tool:hazard_protection", "Protection"]],
	"floodplain": [["tool:floodplain", "Floodplain"]],
	"river_km": [["tool:river_restoration", "River restoration"]],
}
const CLASS_NAMES := ["high", "good", "moderate", "poor", "bad"]
const SORTS := ["Worst first", "Most people"]
## Kinds of a value (analysis_api.rs).
const NOT_APPLICABLE := 0
const UNKNOWN := 1
## Colours of a match, from just beyond the limit to far beyond it.
const RAMP := [Style.FOCUS, Style.SERIES_WARM, Style.ALERT]

## A region of the list was chosen: the map goes there (main.gd `fly_to`).
signal region_chosen(unit: int)

var api  # UpstreamActions
var layout  # layout.gd
var views  # views.gd
var sites  # sites.gd or null
var explain  # explain.gd, for the links to what helps

var conditions: Array[Dictionary] = []  # {id, limit, low}: `low` finds values below the limit
var match_all := true
var chosen := 0  # regions chosen from the list so far (the tour and the goals watch it)

var _measures := {}  # id -> entry of region_measures
var _order := PackedStringArray()
var _values := {}  # id -> {values, kinds}
var _dirty := true
var _severity := PackedFloat32Array()  # of the last search: 0 no match
var _found := PackedInt32Array()  # matching units, sorted
var _unknown := 0
var _before := -1  # matches of the same search one season ago, -1 without one
var _sort := 0
var _all_rows := false
var _title := ""  # name of the ready search in use
var _own: Array = []  # searches of the player: [name, [[id, limit, low], ...], match_all]
var _page: VBoxContainer
var _name_field: LineEdit
var _name_rows: VBoxContainer
var _body: VBoxContainer
var _result: VBoxContainer
var _chip: PanelContainer
var _chip_label: Label
var _wait := 0.0  # seconds until the list follows a moving slider
var _tool: Button
var _towns: Array = []  # [name in small letters, name, unit, people, x, z], built once
var _places := {}  # unit -> name in the list


func setup(p_api, p_layout, p_views, p_sites) -> void:
	api = p_api
	layout = p_layout
	views = p_views
	sites = p_sites
	_page = layout.add_left_page(PAGE)
	_name_field = LineEdit.new()
	_name_field.placeholder_text = "Go to a town or region"
	_name_field.clear_button_enabled = true
	_name_field.add_theme_font_size_override("font_size", 13)
	_name_field.text_changed.connect(_fill_names)
	_name_field.text_submitted.connect(func(_t): _choose_first_name())
	_page.add_child(_name_field)
	_name_rows = VBoxContainer.new()
	_name_rows.add_theme_constant_override("separation", 0)
	_page.add_child(_name_rows)
	_body = VBoxContainer.new()
	_body.add_theme_constant_override("separation", Style.SPACE_1)
	_page.add_child(_body)
	_tool = layout.add_tool("Find", "find", "Find regions: which ones lack water, have untreated tap water or sick rivers? Set your own limits.", toggle)
	layout.top_tools.move_child(_tool, 0)
	layout.left_tabs.tab_changed.connect(func(_i): _when_shown())
	_build_chip()
	_load_own()
	set_process(false)
	views.glance = _add_glance
	refresh()
	if OS.get_environment(ENV_VAR) != "":
		_from_env.call_deferred(OS.get_environment(ENV_VAR))


## Opens the tab; a second press on the button goes back to the map views.
func toggle() -> void:
	if is_open():
		layout.show_page("Map views")
	else:
		open()


func open() -> void:
	layout.show_page(PAGE)
	_when_shown()


func is_open() -> bool:
	return layout.shown_page(true) == PAGE


## The regions of the search in use, in the order of the list.
func found() -> PackedInt32Array:
	return _found


## Measures with values now.
func _order_open() -> Array:
	return Array(_order).filter(func(id): return _measures[id]["needs"] == "")


func active() -> bool:
	return not conditions.is_empty()


## New figures (a season was played, research finished): the search in use is run again.
func refresh() -> void:
	_values.clear()
	_measures.clear()
	_order.clear()
	for m in api.region_measures():
		_measures[m["id"]] = m
		_order.append(m["id"])
	conditions = conditions.filter(func(c): return _measures.has(c["id"]))
	_dirty = true
	if active():
		# Against last season only when the figure was known then.
		_before = _found.size() if _found.size() > 0 or _unknown == 0 else -1
		_search()
		if OS.get_environment(ENV_VAR + "_PICK") == "1" and not _found.is_empty():
			choose.call_deferred(_found[0])
	_when_shown()
	if views.selected_unit >= 0:
		views._refresh_inspector()


func _when_shown() -> void:
	if _dirty and is_open():
		_dirty = false
		_fill()


# ---------------------------------------------------------------------------------------------
# The search
# ---------------------------------------------------------------------------------------------

## Starts a ready search by its id.
func start_ready(id: String) -> void:
	for r in READY:
		if r["id"] == id:
			_start(r["name"], r["conditions"], true)


func _start(title: String, list: Array, all: bool) -> void:
	conditions.clear()
	for c in list:
		if _measures.has(c[0]):
			conditions.append({"id": c[0], "limit": float(c[1]), "low": c[2] if c.size() > 2 else _measures[c[0]]["low_is_bad"]})
	match_all = all
	_title = title
	_before = -1
	_all_rows = false
	_search()
	_fill()


func clear() -> void:
	conditions.clear()
	_title = ""
	_before = -1
	_search()
	_fill()


func _values_of(id: String) -> Dictionary:
	if not _values.has(id):
		_values[id] = api.region_values(id)
	return _values[id]


## Place of a value on the slider of its measure, 0 to 1.
static func scale_of(m: Dictionary, v: float) -> float:
	var low: float = m["low"]
	var high: float = m["high"]
	if m["log"]:
		return clampf(log(maxf(v, low) / low) / log(high / low), 0.0, 1.0)
	return clampf((v - low) / (high - low), 0.0, 1.0)


## The value at a place of the slider, rounded to what a person would write.
static func value_at(m: Dictionary, x: float) -> float:
	var low: float = m["low"]
	var high: float = m["high"]
	if m["log"]:
		var v := low * pow(high / low, x)
		var step := pow(10.0, floorf(log(v) / log(10.0)) - 1.0)
		return snappedf(v, maxf(step, 1.0))
	var span := high - low
	return snappedf(lerpf(low, high, x), 1.0 if span <= 200.0 else 10.0)


## How far a value lies beyond the limit: 0 for no match, else 0.1 (just beyond) to 1 (the end of the scale).
static func severity(m: Dictionary, c: Dictionary, v: float) -> float:
	var limit: float = c["limit"]
	if c["low"]:
		if v >= limit - 0.005 * absf(limit):
			return 0.0
		var at := scale_of(m, limit)
		return 0.1 + 0.9 * clampf((at - scale_of(m, v)) / maxf(at, 0.001), 0.0, 1.0)
	if v < limit:
		return 0.0
	var from := scale_of(m, limit)
	return 0.1 + 0.9 * clampf((scale_of(m, v) - from) / maxf(1.0 - from, 0.001), 0.0, 1.0)


## Severity of every unit and the number of units nobody can judge: [severity, unknown per unit]. Units
## abroad are left out: the player does not govern them.
func evaluate(list: Array, all: bool) -> Array:
	var n: int = views.sim.unit_count()
	var out := PackedFloat32Array()
	var gaps := PackedByteArray()
	out.resize(n)
	gaps.resize(n)
	var columns := []
	for c in list:
		var d := _values_of(c["id"])
		columns.append([_measures[c["id"]], c, d.get("values", PackedFloat32Array()), d.get("kinds", PackedInt32Array())])
	for u in n:
		if list.is_empty() or views.owner_of(u) != "":
			continue
		var sum := 0.0
		var top := 0.0
		var missed := false
		var gap := false
		for col in columns:
			if u >= col[3].size() or col[3][u] == UNKNOWN:
				gap = true
				continue
			var s := 0.0 if col[3][u] == NOT_APPLICABLE else severity(col[0], col[1], col[2][u])
			missed = missed or s <= 0.0
			sum += s
			top = maxf(top, s)
		if all:
			if missed:
				continue
			if gap:
				gaps[u] = 1
			else:
				out[u] = sum / columns.size()
		elif top > 0.0:
			out[u] = top
		elif gap:
			gaps[u] = 1
	return [out, gaps]


func _search() -> void:
	var made := evaluate(conditions, match_all)
	_severity = made[0]
	_unknown = made[1].count(1)
	_found = PackedInt32Array()
	for u in _severity.size():
		if _severity[u] > 0.0:
			_found.append(u)
	_sort_found()
	views.set_find(_severity, made[1], active())
	_chip.visible = active()
	if active():
		_chip_label.text = "Map shows: %s" % _name_of_search()


func _sort_found() -> void:
	var list := Array(_found)
	if list.is_empty():
		return
	# Beyond the end of the scale the severity is the same: the value of the first measure decides.
	var values: PackedFloat32Array = _values_of(conditions[0]["id"])["values"]
	var sign := -1.0 if conditions[0]["low"] else 1.0
	var weight: PackedFloat32Array = _values_of("people").get("values", PackedFloat32Array()) if _sort == 1 else _severity
	var second := func(a: int, b: int) -> bool:
		var va := values[a] * sign if is_finite(values[a]) else -INF
		var vb := values[b] * sign if is_finite(values[b]) else -INF
		return va > vb or (va == vb and a < b)
	list.sort_custom(func(a, b): return weight[a] > weight[b] or (weight[a] == weight[b] and second.call(a, b)))
	_found = PackedInt32Array(list)


## "Too little water" or, for a search of the player, its conditions in words.
func _name_of_search() -> String:
	if _title != "":
		return _title
	if conditions.size() > 2:
		return "your own search, %d measures" % conditions.size()
	var parts := PackedStringArray()
	for c in conditions:
		parts.append(_words(c))
	return (" and " if match_all else " or ").join(parts)


func _words(c: Dictionary) -> String:
	var m: Dictionary = _measures[c["id"]]
	if m["unit"] == "class":
		return "%s: %s or worse" % [m["name"], CLASS_NAMES[clampi(int(c["limit"]) - 1, 0, 4)]] if not c["low"] else "%s better than %s" % [m["name"], CLASS_NAMES[clampi(int(c["limit"]) - 1, 0, 4)]]
	return ("%s below %s" if c["low"] else "%s at least %s") % [m["name"], amount(m, c["limit"])]


## A value with its unit; `brief` leaves out what the percentage is of.
static func amount(m: Dictionary, v: float, brief := false) -> String:
	var unit: String = m["unit"]
	if unit == "class":
		return CLASS_NAMES[clampi(roundi(v) - 1, 0, 4)]
	var figure := Style.grouped(v) if absf(v) >= 10.0 or is_zero_approx(v - roundf(v)) else "%.1f" % v
	if brief and unit.begins_with("%"):
		unit = "%"
	return Style.units("%s %s" % [figure, unit])


# ---------------------------------------------------------------------------------------------
# The page
# ---------------------------------------------------------------------------------------------

func _clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


func _button(parent: Control, text: String, callback: Callable, variation := "") -> Button:
	var b := Button.new()
	b.theme_type_variation = variation
	b.text = text
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _fill() -> void:
	_clear(_body)
	if active():
		_fill_search()
	else:
		_fill_state()


## Without a search: what is wrong in the country now, as ready searches with the number they find.
func _fill_state() -> void:
	Style.text(_body, "State of the country", "kicker")
	Style.text(_body, "Number of regions with each problem. Click one to see where they are.", "small", true)
	for r in READY:
		var id: String = r["conditions"][0][0]
		if _measures.has(id):
			_state_row(r["name"], r["conditions"], true, func(): start_ready(r["id"]))
	if not _own.is_empty():
		Style.gap(_body, Style.SPACE_1)
		Style.text(_body, "Your searches", "kicker")
		for own in _own:
			_state_row(own[0], own[1], own[2], func(): _start(own[0], own[1], own[2]), own)
	Style.gap(_body, Style.SPACE_1)
	Style.text(_body, "Your own search", "kicker")
	_add_menu(_body, "Choose a measure ▾")


func _state_row(title: String, list: Array, all: bool, callback: Callable, own = null) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_1)
	_body.add_child(row)
	var b := _button(row, title, callback)
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.clip_text = true
	var needs := ""
	var made := []
	for c in list:
		if not _measures.has(c[0]):
			needs = "no data on this map"
			continue
		needs = _measures[c[0]]["needs"] if _measures[c[0]]["needs"] != "" else needs
		made.append({"id": c[0], "limit": float(c[1]), "low": c[2] if c.size() > 2 else _measures[c[0]]["low_is_bad"]})
	var count: Label
	if needs != "":
		b.disabled = true
		b.tooltip_text = "Not known yet. %s" % _sentence(needs)
		b.mouse_filter = Control.MOUSE_FILTER_STOP
		count = Style.text(row, "?", "data", false, Style.INK_3)
		count.tooltip_text = b.tooltip_text
		count.mouse_filter = Control.MOUSE_FILTER_STOP
	else:
		var result := evaluate(made, all)
		var n := 0
		for s in result[0]:
			n += 1 if s > 0.0 else 0
		count = Style.text(row, str(n), "data", false, Style.INK if n > 0 else Style.INK_3)
		b.tooltip_text = "\n".join(made.map(func(c): return "%s. %s" % [_words(c), _measures[c["id"]]["note"]]))
	count.custom_minimum_size = Vector2(34, 0)
	count.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	if own != null:
		var drop := _button(row, "✕", func():
			_own.erase(own)
			_save_own()
			_fill.call_deferred(), "QuietButton")
		drop.tooltip_text = "Forget this search"


static func _sentence(text: String) -> String:
	return text.left(1).to_upper() + text.substr(1) + "." if text != "" else ""


func _fill_search() -> void:
	var head := HBoxContainer.new()
	_body.add_child(head)
	_button(head, "◂ Back to the overview", clear, "LinkLikeButton")
	var title := Style.text(_body, _title if _title != "" else "Your own search", "title", true)
	title.add_theme_font_size_override("font_size", 17)
	for c in conditions:
		_condition_card(c)
	if conditions.size() > 1:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", Style.SPACE_1)
		_body.add_child(row)
		Style.text(row, "A region must meet", "label")
		for pair in [[true, "all"], [false, "any"]]:
			var b := _button(row, pair[1], func():
				match_all = pair[0]
				_title = ""
				_search()
				_fill.call_deferred())
			b.toggle_mode = true
			b.set_pressed_no_signal(match_all == pair[0])
	var tools := HBoxContainer.new()
	tools.add_theme_constant_override("separation", Style.SPACE_1)
	_body.add_child(tools)
	_add_menu(tools, "+ Measure ▾")
	if _title == "":
		var keep := _button(tools, "Keep", _keep)
		keep.tooltip_text = "Keep this search in the overview, for this and later games."
	_result = VBoxContainer.new()
	_result.add_theme_constant_override("separation", Style.SPACE_1)
	_body.add_child(_result)
	_fill_result()


## The menu of all measures by theme; what nobody measures yet is listed with what it needs.
func _add_menu(parent: Control, text: String) -> void:
	var menu := MenuButton.new()
	menu.flat = false
	menu.text = text
	menu.focus_mode = Control.FOCUS_NONE
	menu.add_theme_font_size_override("font_size", 13)
	parent.add_child(menu)
	var popup := menu.get_popup()
	var group := ""
	for i in _order.size():
		var m: Dictionary = _measures[_order[i]]
		if m["group"] != group:
			group = m["group"]
			popup.add_separator(group)
		popup.add_item(m["name"], i)
		var at := popup.get_item_index(i)
		popup.set_item_tooltip(at, m["note"] if m["needs"] == "" else "Not known yet. %s" % _sentence(m["needs"]))
		popup.set_item_disabled(at, m["needs"] != "" or conditions.any(func(c): return c["id"] == m["id"]))
	popup.id_pressed.connect(func(i):
		var m: Dictionary = _measures[_order[i]]
		conditions.append({"id": m["id"], "limit": float(m["start"]), "low": m["low_is_bad"]})
		_title = ""
		_before = -1
		_search()
		_fill.call_deferred())


## A measure of the search: its name, the side and the limit, how the regions spread over the scale, and the slider.
func _condition_card(c: Dictionary) -> void:
	var m: Dictionary = _measures[c["id"]]
	var card := PanelContainer.new()
	card.add_theme_stylebox_override("panel", Style.story_box(Style.Level.NOTE))
	_body.add_child(card)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 1)
	card.add_child(box)
	var head := HBoxContainer.new()
	box.add_child(head)
	var name := Style.text(head, m["name"], "data", true)
	name.tooltip_text = Style.units(m["note"])
	name.mouse_filter = Control.MOUSE_FILTER_STOP
	var drop := _button(head, "✕", func():
		conditions.erase(c)
		_title = ""
		_before = -1
		_search()
		_fill.call_deferred(), "QuietButton")
	drop.tooltip_text = "Remove this measure"
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", Style.SPACE_1)
	box.add_child(line)
	var limit := Label.new()
	var side := _button(line, "", func(): pass)
	side.tooltip_text = "Turn around: below the limit or from the limit up"
	limit.add_theme_font_size_override("font_size", 13)
	limit.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	limit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	limit.custom_minimum_size = Vector2(60, 0)
	line.add_child(limit)
	var spread := Spread.new()
	spread.setup(m, c, _own_values(c["id"]))
	box.add_child(spread)
	var slider := HSlider.new()
	slider.min_value = 0.0
	slider.max_value = 1.0
	slider.step = 0.25 if m["unit"] == "class" else 0.005
	slider.focus_mode = Control.FOCUS_NONE
	slider.value = scale_of(m, c["limit"]) if m["unit"] != "class" else (c["limit"] - m["low"]) / (m["high"] - m["low"])
	if m["unit"] == "class":
		slider.step = 1.0 / (m["high"] - m["low"])
	box.add_child(slider)
	var show := func():
		side.text = "below" if c["low"] else "at least"
		limit.text = amount(m, c["limit"])
		spread.queue_redraw()
	show.call()
	side.pressed.connect(func():
		c["low"] = not c["low"]
		show.call()
		_changed())
	slider.value_changed.connect(func(x: float):
		c["limit"] = value_at(m, x)
		show.call()
		_changed())


## A limit moved: the map follows at once, the list when the slider rests.
func _changed() -> void:
	_title = ""
	_before = -1
	_search()
	_wait = 0.12
	set_process(true)


func _process(delta: float) -> void:
	_wait -= delta
	if _wait <= 0.0:
		set_process(false)
		if is_instance_valid(_result) and _result.is_inside_tree():
			_fill_result()


func _own_values(id: String) -> PackedFloat32Array:
	var d := _values_of(id)
	var out := PackedFloat32Array()
	for u in d.get("values", PackedFloat32Array()).size():
		if d["kinds"][u] > UNKNOWN and views.owner_of(u) == "":
			out.append(d["values"][u])
	return out


## How many regions match, how many people live there, and the ranked list.
func _fill_result() -> void:
	_clear(_result)
	Style.rule(_result, Style.HAIRLINE, Style.INK)
	var n := _found.size()
	var head := HBoxContainer.new()
	_result.add_child(head)
	var count := Style.text(head, "%d region%s" % [n, "" if n == 1 else "s"], "title")
	count.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if n > 1:
		var sort := OptionButton.new()
		sort.focus_mode = Control.FOCUS_NONE
		sort.add_theme_font_size_override("font_size", 12)
		sort.tooltip_text = "Order of the list"
		for s in SORTS:
			sort.add_item(s)
		sort.select(_sort)
		sort.item_selected.connect(func(i):
			_sort = i
			_sort_found()
			_fill_result.call_deferred())
		head.add_child(sort)
	if n > 0:
		var people: PackedFloat32Array = _values_of("people").get("values", PackedFloat32Array())
		var sum := 0.0
		for u in _found:
			sum += people[u] if u < people.size() else 0.0
		Style.text(_result, "%s people live there." % Style.grouped(sum), "small", true)
	if _before >= 0 and _before != n:
		Style.text(_result, ("%d more than last season." if n > _before else "%d fewer than last season.") % absi(n - _before), "small", true, Style.CAUTION if n > _before else Style.INK_2)
	if _unknown > 0:
		Style.text(_result, "%d more are not known (hatched): nobody measures there." % _unknown, "small", true)
	if n == 0:
		Style.text(_result, "No region meets this. Move the limit to look further.", "small", true)
		return
	var ends := HBoxContainer.new()
	_result.add_child(ends)
	Style.text(ends, "at the limit", "small")
	var key := Key.new()
	key.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	key.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	ends.add_child(key)
	Style.text(ends, "far beyond", "small")
	var shown := n if _all_rows else mini(n, ROWS)
	for i in shown:
		_region_row(i + 1, _found[i])
	if n > ROWS:
		_button(_result, "Show fewer" if _all_rows else "Show all %d" % n, func():
			_all_rows = not _all_rows
			_fill_result.call_deferred(), "LinkLikeButton")
	_help()


## Links to the tools and windows that act on the first measure; a tool starts at the selected region.
func _help() -> void:
	var links: Array = HELP.get(conditions[0]["id"], []).filter(func(h): return not h[0].begins_with("tool:") or explain == null or explain.controller.tool_available(h[0].substr(5)))
	if links.is_empty() or explain == null:
		return
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", Style.SPACE_1)
	flow.add_theme_constant_override("v_separation", 2)
	_result.add_child(flow)
	Style.text(flow, "What helps:", "label")
	for h in links:
		var b := _button(flow, h[1], func():
			var at := PackedInt32Array([views.selected_unit]) if views.selected_unit in _found else PackedInt32Array()
			explain.open_target(h[0], at))
		b.tooltip_text = "Opens it for the region you selected in the list."


func _region_row(rank: int, unit: int) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_1)
	_result.add_child(row)
	var mark := Mark.new()
	mark.color = ramp_color(_severity[unit])
	row.add_child(mark)
	var b := _button(row, "%d. %s" % [rank, place(unit)], func(): choose(unit), "QuietButton")
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.clip_text = true
	b.add_theme_font_size_override("font_size", 13)
	var m: Dictionary = _measures[conditions[0]["id"]]
	var lines := PackedStringArray([views.place_title(unit)])
	for c in conditions:
		var cm: Dictionary = _measures[c["id"]]
		lines.append("%s: %s" % [cm["name"], _value_text(c["id"], unit, false)])
	b.tooltip_text = "\n".join(lines)
	Style.text(row, _value_text(m["id"], unit, true), "data")


## Name of a region: its town, or the town nearest to it.
func place(unit: int) -> String:
	if _places.has(unit):
		return _places[unit]
	var name: String = views.place_title(unit)
	if name.begins_with("Unit %d near " % unit):
		name = name.trim_prefix("Unit %d " % unit)
	elif name == "Unit %d" % unit:
		var at: Vector3 = views.focus_point(PackedInt32Array([unit]))
		var best := INF
		for town in _town_list():
			var way := Vector2(town[4], town[5]).distance_squared_to(Vector2(at.x, at.z))
			if way < best:
				best = way
				name = "near %s" % town[1]
	_places[unit] = name
	return name


func _value_text(id: String, unit: int, brief: bool) -> String:
	var d := _values_of(id)
	if unit >= d.get("kinds", PackedInt32Array()).size() or d["kinds"][unit] <= UNKNOWN:
		return "not known"
	var text := amount(_measures[id], d["values"][unit], brief)
	return text.get_slice(" people", 0) if brief else text


## Goes to a region: the map flies there and the inspector opens.
func choose(unit: int) -> void:
	chosen += 1
	region_chosen.emit(unit)


## The state of one region in the inspector, whatever the map shows: the measures of the search in use and of the
## ready searches, in the caution colour where they are beyond the limit.
func _add_glance(box: Control, unit: int) -> void:
	if views.owner_of(unit) != "":
		return
	var list := conditions.duplicate()
	for r in READY:
		for c in r["conditions"]:
			if _measures.has(c[0]) and not list.any(func(l): return l["id"] == c[0]):
				list.append({"id": c[0], "limit": float(c[1]), "low": _measures[c[0]]["low_is_bad"]})
	Style.gap(box, Style.SPACE_2)
	Style.text(box, "State of this region", "kicker")
	for c in list:
		var m: Dictionary = _measures[c["id"]]
		var d := _values_of(c["id"])
		var kind: int = d["kinds"][unit] if unit < d.get("kinds", PackedInt32Array()).size() else UNKNOWN
		if kind == NOT_APPLICABLE:
			continue
		var bad: bool = kind != UNKNOWN and severity(m, c, d["values"][unit]) > 0.0
		var row := HBoxContainer.new()
		box.add_child(row)
		var name := Style.text(row, m["name"], "small", true, Style.INK_2)
		name.tooltip_text = Style.units(m["note"] if m["needs"] == "" else "Not known yet. %s" % _sentence(m["needs"]))
		name.mouse_filter = Control.MOUSE_FILTER_STOP
		Style.text(row, _value_text(c["id"], unit, false), "data", false, Style.CAUTION if bad else (Style.INK_3 if kind == UNKNOWN else Style.INK))


static func ramp_color(s: float) -> Color:
	var x := clampf((s - 0.1) / 0.9, 0.0, 1.0)
	return RAMP[0].lerp(RAMP[1], x * 2.0) if x < 0.5 else RAMP[1].lerp(RAMP[2], x * 2.0 - 1.0)


## The note on the map while a search colours it, with the way out of it.
func _build_chip() -> void:
	var made: Array = layout.add_region_panel(true, 0, 0.3)
	_chip = made[0]
	_chip.visible = false
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	made[1].add_child(row)
	_chip_label = Style.text(row, "", "data")
	_button(row, "Change", open, "LinkLikeButton")
	_button(row, "Show the normal map", clear, "LinkLikeButton")


# ---------------------------------------------------------------------------------------------
# Names
# ---------------------------------------------------------------------------------------------

func _town_list() -> Array:
	if _towns.is_empty() and sites != null:
		var seen := {}
		for i in sites.data.settlement_count():
			var info: Dictionary = sites.data.settlement_info(i, sites.current_year())
			if info.is_empty() or views.owner_of(info["unit"]) != "" or seen.has(info["name"]):
				continue
			seen[info["name"]] = true
			_towns.append([str(info["name"]).to_lower(), info["name"], int(info["unit"]), float(info["population"]), float(info["x"]), float(info["z"])])
		_towns.sort_custom(func(a, b): return a[3] > b[3])
	return _towns


## Towns that begin with the text, then those that contain it; a number finds the unit.
func find_names(text: String) -> Array:
	var t := text.strip_edges().to_lower()
	if t.length() < 2 and not t.is_valid_int():
		return []
	var out := []
	if t.is_valid_int() and int(t) < views.sim.unit_count():
		out.append(["Unit %d" % int(t), int(t)])
	for begins in [true, false]:
		for town in _town_list():
			if out.size() < NAME_ROWS and town[0].contains(t) and town[0].begins_with(t) == begins:
				out.append([town[1], town[2]])
	return out


func _fill_names(text: String) -> void:
	_clear(_name_rows)
	var list := find_names(text)
	for entry in list:
		var b := _button(_name_rows, entry[0], func(): choose(entry[1]), "QuietButton")
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	if list.is_empty() and text.strip_edges().length() >= 2:
		Style.text(_name_rows, "No town of this name.", "small")


func _choose_first_name() -> void:
	var list := find_names(_name_field.text)
	if not list.is_empty():
		choose(list[0][1])
	_name_field.release_focus()


# ---------------------------------------------------------------------------------------------
# Searches of the player, saves
# ---------------------------------------------------------------------------------------------

func _packed() -> Array:
	return conditions.map(func(c): return [c["id"], c["limit"], c["low"]])


func _keep() -> void:
	var name := _name_of_search()
	_own = _own.filter(func(o): return o[0] != name)
	_own.append([name, _packed(), match_all])
	_title = name
	_save_own()
	_fill.call_deferred()


func _load_own() -> void:
	var cfg := ConfigFile.new()
	if MapDetail.interactive() and cfg.load(SETTINGS) == OK:
		var kept = cfg.get_value(SECTION, "own", [])
		_own = kept if kept is Array else []


func _save_own() -> void:
	if not MapDetail.interactive():
		return
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value(SECTION, "own", _own)
	cfg.save(SETTINGS)


func save_state() -> Dictionary:
	return {"conditions": _packed(), "all": match_all, "title": _title}


func restore_state(state: Dictionary) -> void:
	if not state.get("conditions", []).is_empty():
		_start(state.get("title", ""), state["conditions"], state.get("all", true))


func _from_env(text: String) -> void:
	open()
	if ":" in text:
		var list := []
		for part in text.split(",", false):
			list.append([part.get_slice(":", 0), float(part.get_slice(":", 1))])
		_start("", list, true)
	elif text != "1":
		start_ready(text)


# ---------------------------------------------------------------------------------------------
# Drawings
# ---------------------------------------------------------------------------------------------

## How the regions spread over the scale of a measure: the taller the bar, the more regions; the side
## that matches is in colour.
class Spread:
	extends Control

	const BINS := 28
	var _m: Dictionary
	var _c: Dictionary
	var _bins := PackedInt32Array()

	func setup(m: Dictionary, c: Dictionary, values: PackedFloat32Array) -> void:
		_m = m
		_c = c
		_bins.resize(BINS)
		for v in values:
			_bins[clampi(int(_at(v) * BINS), 0, BINS - 1)] += 1
		custom_minimum_size = Vector2(0, 26)
		mouse_filter = Control.MOUSE_FILTER_STOP
		tooltip_text = "How the regions spread over the scale: the taller a bar, the more regions. Coloured bars match."

	func _at(v: float) -> float:
		var low: float = _m["low"]
		var high: float = _m["high"]
		if _m["log"]:
			return clampf(log(maxf(v, low) / low) / log(high / low), 0.0, 1.0)
		return clampf((v - low) / (high - low), 0.0, 1.0)

	func _draw() -> void:
		var top := 1
		for n in _bins:
			top = maxi(top, n)
		# The slider below keeps half a grabber free at both ends.
		var pad := 8.0
		var w := (size.x - 2.0 * pad) / BINS
		var limit := _at(_c["limit"])
		for i in BINS:
			if _bins[i] == 0:
				continue
			var h := maxf(2.0, (size.y - 2.0) * sqrt(float(_bins[i]) / top))
			var middle := (i + 0.5) / BINS
			var hit: bool = middle < limit if _c["low"] else middle >= limit
			draw_rect(Rect2(pad + i * w + 0.5, size.y - h, w - 1.0, h), Style.SERIES_WARM if hit else Style.RULE)
		draw_line(Vector2(pad + limit * (size.x - 2.0 * pad), 0), Vector2(pad + limit * (size.x - 2.0 * pad), size.y), Style.INK, 1.5)


## The wash of the map from the limit to far beyond it.
class Key:
	extends Control

	func _init() -> void:
		custom_minimum_size = Vector2(0, 10)

	func _draw() -> void:
		var n := 24
		for i in n:
			var x := float(i) / (n - 1)
			var c: Color = RAMP[0].lerp(RAMP[1], x * 2.0) if x < 0.5 else RAMP[1].lerp(RAMP[2], x * 2.0 - 1.0)
			draw_rect(Rect2(size.x * i / n, 0, size.x / n + 1.0, size.y), c)
		draw_rect(Rect2(Vector2.ZERO, size), Style.INK_3, false, 1.0)


class Mark:
	extends Control

	var color := Style.ALERT

	func _init() -> void:
		custom_minimum_size = Vector2(9, 9)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER

	func _draw() -> void:
		draw_rect(Rect2(0, (size.y - 9.0) / 2.0, 9, 9), color)
		draw_rect(Rect2(0, (size.y - 9.0) / 2.0, 9, 9), Style.INK_3, false, 1.0)
