extends Node
## Short introduction at the start of a game: who the player is, the goal, what Next season does
## and where the views, the build tools, research and the reports are. One page, skippable; it
## names the catchment and fits the package (a landscape-only package has no towns, so its
## introduction says what there is to watch).
##
## It is shown once per run at the start of an interactive game. Automated runs skip it: it does
## not open when UPSTREAM_SCREENSHOT or UPSTREAM_SEASONS is set, unless UPSTREAM_INTRO=1 (for a
## screenshot of it); UPSTREAM_INTRO=0 skips it in an interactive game. The game keeps no settings
## file, so the dismissal is not remembered between runs; the About window (status line) opens it
## again.

const Style := preload("res://scripts/style.gd")
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const ACCENT := Style.INK_2

## The player wants the guided tour (tutorial.gd), or goes on without it.
signal tour_requested
signal closed

var layout  # layout.gd
var _window: PanelContainer
var _body: VBoxContainer


## Whether the introduction opens at the start of this run.
static func wanted() -> bool:
	var flag := OS.get_environment("UPSTREAM_INTRO")
	if flag != "":
		return flag == "1"
	return OS.get_environment("UPSTREAM_SCREENSHOT") == "" and OS.get_environment("UPSTREAM_SEASONS") == ""


func setup(p_layout, catchment: String, has_actions: bool) -> void:
	layout = p_layout
	_window = layout.add_window(Vector2(640, 400 if has_actions else 380), Style.PAPER)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", 8)
	_window.add_child(outer)
	var title := Label.new()
	title.text = "Welcome to Upstream"
	title.add_theme_font_size_override("font_size", 22)
	title.add_theme_font_override("font", Style.font("hand_bold"))
	title.add_theme_color_override("font_color", TEXT)
	outer.add_child(title)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(scroll)
	_body = VBoxContainer.new()
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_body.add_theme_constant_override("separation", 10)
	scroll.add_child(_body)
	for part in _parts(catchment, has_actions):
		_paragraph(part[0], part[1])
	var buttons := HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_END
	buttons.add_theme_constant_override("separation", 8)
	outer.add_child(buttons)
	var skip := Button.new()
	skip.text = "Skip"
	skip.flat = true
	skip.pressed.connect(close)
	buttons.add_child(skip)
	if has_actions:
		skip.text = "Start playing"
		skip.flat = false
		skip.custom_minimum_size = Vector2(150, 34)
	var start := Button.new()
	start.text = "Show me around" if has_actions else "Start playing"
	start.theme_type_variation = "PrimaryButton"
	start.custom_minimum_size = Vector2(150, 34)
	start.pressed.connect(func():
		_window.visible = false
		if has_actions:
			tour_requested.emit()
		else:
			closed.emit())
	buttons.add_child(start)


## [heading, text] of every paragraph.
func _parts(catchment: String, has_actions: bool) -> Array:
	if not has_actions:
		return [
			["Your map", "This is the catchment of the %s, a landscape package: it has no towns, water use or budget, only the water cycle. Rain and snow fall as the weather of the record, snow and ice store water and release it, rivers carry it to the outlet gauge." % catchment],
			["Next season", "One turn is one season. Next season (top left) plays its days; a short summary of what you could see follows, and the Season tab on the right keeps the full report."],
			["What you can see", "Map views (left) show the land and what can be seen from the ground: snow cover, glaciers and rivers. Locked views say what they would need. Click the map to inspect a unit; drag to pan and use the wheel to zoom."],
		]
	return [
		["Your role", "You run the water administration of a country. Its land, rivers and groundwater are real: %s. Season by season you decide what to build, what to research and which laws to pass." % catchment],
		["Your goal", "Keep every person supplied with safe drinking water through droughts, floods and epidemics, without running out of money or the approval of the people."],
		["How a season goes", "First look: Find (top bar) counts the regions that lack water, drink untreated water or have sick rivers. Then act: Build, Research and Law. Then press Next season (top left) and read what happened."],
		["You see only what you measure", "Much of the country is unknown at the start. Research and stations open more map views and more measures."],
	]


func _paragraph(heading: String, text: String) -> void:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 2)
	_body.add_child(box)
	var h := Label.new()
	h.text = heading
	h.add_theme_font_size_override("font_size", 19)
	h.add_theme_font_override("font", Style.font("hand_bold"))
	h.add_theme_color_override("font_color", ACCENT)
	box.add_child(h)
	var t := Label.new()
	t.text = text
	t.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	t.custom_minimum_size = Vector2(100, 0)
	t.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	t.add_theme_font_size_override("font_size", 13)
	t.add_theme_color_override("font_color", TEXT)
	box.add_child(t)


func open() -> void:
	_window.visible = true


func close() -> void:
	_window.visible = false
	closed.emit()


func is_open() -> bool:
	return _window.visible
