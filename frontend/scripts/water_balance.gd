extends Node
## Window "Water balance": the water of the country, of the catchment above a place or of one unit as
## a flow diagram, for the last season or the last four (docs/modules/explain.md). Data from
## `UpstreamActions.explain_balance`; the diagram is sankey.gd.

const Style := preload("res://scripts/style.gd")
const Words := preload("res://scripts/explain_words.gd")
const Sankey := preload("res://scripts/sankey.gd")

const TEXTS := {
	"title": "Water balance",
	"country": "Country",
	"above": "Above %s",
	"unit": "Only %s",
	"pick": "Click a place on the map first to see the water above it.",
	"season": "Season",
	"year": "Year",
	"depth": "mm",
	"volume": "m³",
	"close": "Close",
	"none": "No season has been played yet. Press Next season.",
	"closed": "The balance closes: everything that came in went out or is still stored.",
	"open": "The balance does not close: %s are not explained.",
	"partly": "Only what somebody measures or writes down is shown.",
	"uses": "Water use, drawn larger",
	"uses_none": "Nobody took water here.",
	"hatched": "Hatched: not measured, the difference of the other streams.",
}
const WINDOW := Vector2(1060, 690)

var api
var explain  # explain.gd: opens the orders and research behind what is missing
var sites
var views
var layout
var scope := "country"
var year := false
var as_depth := true

var _window: PanelContainer
var _bar: HBoxContainer
var _body: VBoxContainer


func setup(p_api, p_layout, p_views, p_sites) -> void:
	api = p_api
	layout = p_layout
	views = p_views
	sites = p_sites
	_window = layout.add_window(WINDOW, Style.PAPER)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", Style.SPACE_1)
	_window.add_child(outer)
	_bar = HBoxContainer.new()
	_bar.add_theme_constant_override("separation", Style.SPACE_2)
	outer.add_child(_bar)
	Style.rule(outer, Style.HAIRLINE, Style.INK)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(scroll)
	_body = VBoxContainer.new()
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_body.add_theme_constant_override("separation", Style.SPACE_1)
	scroll.add_child(_body)


## Opens the window; `p_scope` is "country", "above:<unit>", "unit:<unit>" or "" for the last one.
func open(p_scope := "") -> void:
	if p_scope != "":
		scope = p_scope
	_window.visible = true
	_fill()


func close() -> void:
	_window.visible = false


func toggle() -> void:
	if _window.visible:
		close()
	else:
		open()


func is_open() -> bool:
	return _window.visible


func refresh() -> void:
	if _window.visible:
		_fill()


func save_state() -> Dictionary:
	return {"scope": scope, "year": year, "depth": as_depth}


func restore_state(state: Dictionary) -> void:
	scope = state.get("scope", scope)
	year = state.get("year", year)
	as_depth = state.get("depth", as_depth)


func _clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


## The unit the choice "above" and "only" means: the one of the scope, else the one on the map.
func _unit() -> int:
	if ":" in scope:
		return int(scope.get_slice(":", 1))
	return views.selected_unit


func _choice(text: String, on: bool, callback: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.toggle_mode = true
	b.button_pressed = on
	b.pressed.connect(func():
		callback.call()
		_fill.call_deferred())
	_bar.add_child(b)
	return b


func _fill_bar() -> void:
	_clear(_bar)
	Style.text(_bar, TEXTS["title"], "headline").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var unit := _unit()
	_choice(TEXTS["country"], scope == "country", func(): scope = "country")
	if unit >= 0:
		var name := Words.place(unit, sites)
		_choice(TEXTS["above"] % name, scope.begins_with("above"), func(): scope = "above:%d" % unit)
		_choice(TEXTS["unit"] % name, scope.begins_with("unit"), func(): scope = "unit:%d" % unit)
	Style.vrule(_bar, Style.RULE)
	_choice(TEXTS["season"], not year, func(): year = false)
	_choice(TEXTS["year"], year, func(): year = true)
	Style.vrule(_bar, Style.RULE)
	_choice(TEXTS["depth"], as_depth, func(): as_depth = true)
	_choice(TEXTS["volume"], not as_depth, func(): as_depth = false)
	var b := Button.new()
	b.text = TEXTS["close"]
	b.pressed.connect(close)
	_bar.add_child(b)


func _fill() -> void:
	_fill_bar()
	_clear(_body)
	var d: Dictionary = api.explain_balance(scope, year)
	if d.is_empty():
		Style.text(_body, TEXTS["none"], "body", true)
		return
	Style.text(_body, Words.places(d["title"], sites), "title", true)
	Style.text(_body, d["text"], "small", true)
	Style.gap(_body, Style.SPACE_1)
	var main: Control = null
	if not d["water"]["streams"].is_empty():
		main = _diagram(d["water"], d, 400.0 if d["complete"] else 270.0)
		_body.add_child(main)
		Style.gap(_body, Style.SPACE_1)
	if d["complete"]:
		Style.text(_body, TEXTS["closed"] if d["closed"] else TEXTS["open"] % main.amount(absf(d["residual_m3"])), "small", true,
			Style.INK_2 if d["closed"] else Style.ALERT)
	else:
		var line: String = Words.places(d["missing"], sites)
		if main != null:
			line = TEXTS["partly"] + " " + line
		if d["water"]["streams"].any(func(s): return not s["known"]):
			line += " " + TEXTS["hatched"]
		Style.text(_body, line, "small", true)
		for n in d["needs"]:
			var target: String = n["open"]
			var b := Button.new()
			b.theme_type_variation = "LinkLikeButton"
			b.text = Style.units(n["text"])
			b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
			b.pressed.connect(func():
				close()
				explain.open_target(target))
			_body.add_child(b)
	if not ":" in scope and _unit() < 0:
		Style.text(_body, TEXTS["pick"], "caption", true)
	Style.gap(_body, Style.SPACE_2)
	Style.text(_body, TEXTS["uses"], "title", true)
	if d["uses"]["streams"].is_empty():
		Style.text(_body, TEXTS["uses_none"], "small", true)
		return
	var boxes := {}
	for n in d["uses"]["nodes"]:
		boxes[n["column"]] = boxes.get(n["column"], 0) + 1
	var uses := _diagram(d["uses"], d, maxf(170.0, boxes.values().max() * 40.0))
	uses.as_depth = false
	_body.add_child(uses)


func _diagram(picture: Dictionary, d: Dictionary, height: float) -> Control:
	var s := Sankey.new()
	s.custom_minimum_size = Vector2(0, height)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.as_depth = as_depth
	s.tooltip_text = " "  # the diagram writes its own (`_get_tooltip`)
	s.show_picture(picture, d["area_km2"], d["days"])
	return s
