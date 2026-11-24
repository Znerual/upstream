extends RefCounted
## Design system of the interface ("paper and ink", `docs/ui-design.md`): the tokens (colours,
## type scale, spacing, line weights, alert levels, map ramps and z-order) and the theme built
## from them. Scripts use it through `const Style := preload("res://scripts/style.gd")`.
##
## The theme the game uses is `res://assets/theme/upstream.tres` (project setting
## `gui/theme/custom`). It is generated from this file by `scripts/make_theme.gd`; after a change
## of a token run
##   godot --headless --path frontend -s res://scripts/make_theme.gd
## (`frontend/check.sh` fails when the saved theme differs from the tokens).
##
## Rules in short (the design document has the reasons):
##   - Paper and ink. Text is ink; a number is coloured only when it crosses an alert threshold.
##   - Two accents, reserved: ALERT (signal red) for critical alerts, FOCUS (marker yellow) for
##     what the player looks at now (selected view, selected unit, the lead story's place).
##     CAUTION (ochre) is the one intermediate alert level.
##   - Serif (Old Standard TT) for headlines, titles, key figures and story text; sans (Source
##     Sans 3) for labels, data, controls and explanations. Fraktur only in the masthead.
##   - Square corners, hairline rules instead of boxes, one shadow level for paper lying on the map.

# ---------------------------------------------------------------------------------------------
# Colours
# ---------------------------------------------------------------------------------------------

## Page and panel background (newsprint).
const PAPER := Color("#f3eddf")
## Panels lying on the map: the paper with a trace of transparency.
const PAPER_PANEL := Color(0.953, 0.929, 0.875, 0.97)
## Sunk areas: table bands, boxes inside a panel, hovered buttons.
const PAPER_SUNK := Color("#e8dfcb")
## Pressed buttons and the background of selected rows.
const PAPER_DEEP := Color("#d9ccb1")
## Background of the map (the table the paper lies on is the same paper, a shade darker).
const MAP_PAPER := Color("#e6ddc9")

## Text and rules.
const INK := Color("#1e1b17")
## Secondary text: row labels, explanations, units.
const INK_2 := Color("#564e43")
## Tertiary: disabled, footnotes, placeholders (only 12 px and larger, never the only cue).
const INK_3 := Color("#8a8072")
## Hairline rules between rows and around panels.
const RULE := Color("#bcb09a")

## Alert levels. Only CAUTION and ALERT carry colour; NOTE and NOTICE are ink.
const ALERT := Color("#b3301e")
const ALERT_WASH := Color("#f2d6cc")
const CAUTION := Color("#9a5f0c")
const CAUTION_WASH := Color("#f1e0b9")
## The player's focus: selected rows, the focus unit on the map (marker pen on newsprint).
const FOCUS := Color("#f2cf4a")
const FOCUS_WASH := Color("#f7e7a6")

## Alert levels of a story or a row, lowest first.
enum Level { NOTE, NOTICE, CAUTION, CRITICAL }

## Text colour of an alert level.
static func level_color(level: int) -> Color:
	match level:
		Level.CRITICAL:
			return ALERT
		Level.CAUTION:
			return CAUTION
		Level.NOTE:
			return INK_2
	return INK


## Kicker word of an alert level (empty for NOTE and NOTICE).
static func level_word(level: int) -> String:
	match level:
		Level.CRITICAL:
			return "ALERT"
		Level.CAUTION:
			return "CAUTION"
	return ""


# Chart tokens (adopted by the shared chart helper of the border-and-graphs branch).
## The player's own measurements and the line "with your action".
const SERIES_PLAYER := INK
## Model values: simulation, estimate, forecast centre.
const SERIES_MODEL := Color("#2f6690")
## The historic record (observed gauge, observed climate).
const SERIES_RECORD := Color("#8a8072")
## Comparison line ("without your action"): INK_3, drawn dashed.
const SERIES_COMPARE := INK_3
## Uncertainty band around SERIES_MODEL.
const SERIES_BAND := Color(0.184, 0.4, 0.565, 0.18)
## Plot area, grid and axes.
const CHART_GRID := Color(0.737, 0.69, 0.604, 0.55)
const CHART_AXIS := INK_3
const LINE_DATA := 2.0
const LINE_REFERENCE := 1.0

# ---------------------------------------------------------------------------------------------
# Map
# ---------------------------------------------------------------------------------------------

## Three-colour ramps (low, middle, high) per family. Every ramp starts near the paper and ends
## in a dark ink of its hue, so "darker means more" in every view; all are ColorBrewer-derived
## single- or two-hue sequences that stay ordered for the common colour-vision deficiencies.
const RAMP_WATER := [Color("#e3ecee"), Color("#6c9ec2"), Color("#173f69")]
const RAMP_USE := [Color("#ece6ef"), Color("#9a86bf"), Color("#47267a")]
const RAMP_LOAD := [Color("#f3ebc6"), Color("#d9983c"), Color("#7c2f10")]
const RAMP_COLD := [Color("#eeeadf"), Color("#8fa9cf"), Color("#2b3a85")]
const RAMP_SOIL := [Color("#ece3c8"), Color("#8db08e"), Color("#2d5f56")]
## Diverging (temperature, changes): blue, paper, red-brown.
const RAMP_DIVERGING := [Color("#3b5c98"), Color("#efe9d8"), Color("#a3402a")]

## Ramp family of every view with a continuous legend; views not listed keep their table ramp.
## `true` as the second element reverses the ramp (depth to the water table: shallow is wet).
const VIEW_RAMPS := {
	"rivers": [RAMP_WATER, false],
	"lakes": [RAMP_WATER, false],
	"glaciers": [RAMP_WATER, false],
	"groundwater": [RAMP_WATER, true],
	"springs": [RAMP_WATER, false],
	"soil": [RAMP_SOIL, false],
	"frost": [RAMP_COLD, false],
	"water_use": [RAMP_USE, false],
	"quality": [RAMP_LOAD, false],
	"nitrate": [RAMP_LOAD, false],
	"bacteria": [RAMP_LOAD, false],
	"health": [RAMP_LOAD, false],
	"watertemp": [RAMP_DIVERGING, false],
}


## The ramp of a view in the design palette; `table_ramp` (from the view table) when the view
## has no family.
static func view_ramp(view_id: String, table_ramp: PackedColorArray) -> PackedColorArray:
	if not VIEW_RAMPS.has(view_id) or table_ramp.size() != 3:
		return table_ramp
	var entry: Array = VIEW_RAMPS[view_id]
	var out := PackedColorArray(entry[0])
	if entry[1]:
		out.reverse()
	return out


## Plain terrain: how far the band colours are muted towards the paper (0 = as exported).
const RELIEF_MUTE := 0.62
## Outside the catchment the terrain fades into the map paper by this much.
const OUTSIDE_FADE := 0.72
## Focus: how strongly the map outside the focus is faded and desaturated.
const FOCUS_DIM := 0.62
## Rivers (low and high flow).
const RIVER_LOW := Color("#8fb4cf")
const RIVER_HIGH := Color("#1f4e79")

## Z-order of the map, bottom to top (render priority of the 3D overlays, canvas layers of the
## 2D ones). Shader passes inside the terrain follow the same order.
const Z_ORDER := [
	"terrain relief (muted band colours, hill shading)",
	"view fill (ramp or classes)",
	"uncertainty hatching (pencil)",
	"foreign units (paper wash, fine hatching)",
	"focus dimming (everything outside the focus)",
	"rivers, lakes",
	"catchment outline, national border",
	"settlements and industry",
	"focus outline (ink) and selected unit",
	"station markers",
	"map labels",
	"focus callout",
	"build hover and pick tint",
]
## Canvas layers of the 2D interface.
const LAYER_UI := 2  # docks, legend, top bar, status line (layout.gd)
const LAYER_MAP_NOTES := 3  # callout, folded newspaper
const LAYER_WINDOWS := 4  # windows (layout.gd overlay)
const LAYER_LOADING := 100

# ---------------------------------------------------------------------------------------------
# Type, spacing, lines
# ---------------------------------------------------------------------------------------------

const FONT_DIR := "res://assets/fonts/"
const FONT_FILES := {
	"sans": "SourceSans3-Regular.ttf",
	"sans_italic": "SourceSans3-It.ttf",
	"sans_semibold": "SourceSans3-Semibold.ttf",
	"sans_bold": "SourceSans3-Bold.ttf",
	"serif": "OldStandard-Regular.ttf",
	"serif_italic": "OldStandard-Italic.ttf",
	"serif_bold": "OldStandard-Bold.ttf",
	"masthead": "UnifrakturMaguntia-Book.ttf",
}

## Type scale: role -> [face, size px, colour]. Sizes are for a 1440 x 810 window.
const TYPE := {
	"masthead": ["masthead", 26, INK],
	"display": ["serif_bold", 30, INK],  # lead headline of a front page
	"headline": ["serif_bold", 22, INK],  # lead headline in the dock, window titles
	"title": ["serif_bold", 18, INK],  # inspector title, season name, section heads of windows
	"deck": ["serif_italic", 15, INK_2],  # line under a headline
	"figure": ["serif_bold", 24, INK],  # key numbers
	"story": ["serif", 15, INK],  # story text
	"kicker": ["sans_semibold", 11, INK_2],  # small capitals above a headline or a section
	"body": ["sans", 14, INK],
	"label": ["sans", 13, INK_2],  # row names, legend text
	"data": ["sans_semibold", 13, INK],  # row values
	"small": ["sans", 12, INK_2],  # explanations
	"caption": ["sans_italic", 12, INK_2],  # sources, footnotes
}

## Spacing scale (px).
const SPACE_1 := 4
const SPACE_2 := 8
const SPACE_3 := 12
const SPACE_4 := 16
const SPACE_5 := 24
## Line weights (px).
const HAIRLINE := 1
const RULE_HEAVY := 2

static var _fonts := {}
static var _variants := {}


## A font face of FONT_FILES ("sans", "serif_bold", ...); null when the file is missing.
static func font(face: String) -> Font:
	if _fonts.has(face):
		return _fonts[face]
	var path: String = FONT_DIR + str(FONT_FILES.get(face, ""))
	var f: Font = null
	if ResourceLoader.exists(path):
		f = load(path)
	else:
		var file := FontFile.new()
		if file.load_dynamic_font(ProjectSettings.globalize_path(path)) == OK:
			f = file
	_fonts[face] = f
	return f


## Kicker face: the sans semibold with a little letter spacing (small capitals are set in upper
## case by the caller).
static func kicker_font() -> Font:
	if _variants.has("kicker"):
		return _variants["kicker"]
	var v := FontVariation.new()
	v.base_font = font("sans_semibold")
	v.spacing_glyph = 1
	_variants["kicker"] = v
	return v


## A label in a type role of TYPE; `wrap` lets it wrap to the width of its parent.
static func text(parent: Node, content: String, role := "body", wrap := false, color := Color(0, 0, 0, 0)) -> Label:
	var label := Label.new()
	var spec: Array = TYPE.get(role, TYPE["body"])
	label.text = content.to_upper() if role == "kicker" else content
	var f: Font = kicker_font() if role == "kicker" else font(spec[0])
	if f != null:
		label.add_theme_font_override("font", f)
	label.add_theme_font_size_override("font_size", spec[1])
	label.add_theme_color_override("font_color", color if color.a > 0.0 else spec[2])
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(60, 0)
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if parent != null:
		parent.add_child(label)
	return label


## A horizontal rule; `double` draws the heavy-over-hairline pair under a masthead.
static func rule(parent: Node, weight := HAIRLINE, color := RULE, double := false) -> Control:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 2)
	box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for w in ([RULE_HEAVY, HAIRLINE] if double else [weight]):
		var r := ColorRect.new()
		r.color = INK if double else color
		r.custom_minimum_size = Vector2(0, w)
		r.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		r.mouse_filter = Control.MOUSE_FILTER_IGNORE
		box.add_child(r)
	parent.add_child(box)
	return box


## Vertical space.
static func gap(parent: Node, height: int) -> void:
	var g := Control.new()
	g.custom_minimum_size = Vector2(0, height)
	g.mouse_filter = Control.MOUSE_FILTER_IGNORE
	parent.add_child(g)


## Panel style: paper with a hairline border; `shadow` for paper lying on the map.
static func panel_box(bg := PAPER_PANEL, padding := SPACE_3, shadow := true, border := RULE) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(HAIRLINE)
	s.set_content_margin_all(padding)
	if shadow:
		s.shadow_color = Color(0.12, 0.1, 0.06, 0.16)
		s.shadow_size = 6
		s.shadow_offset = Vector2(0, 2)
	return s


## A box inside a panel: sunk paper, a heavy rule on the left in the colour of its level.
static func story_box(level: int) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = ALERT_WASH if level == Level.CRITICAL else (CAUTION_WASH if level == Level.CAUTION else PAPER_SUNK)
	s.border_color = level_color(level) if level >= Level.CAUTION else INK
	s.border_width_left = 3
	s.set_content_margin_all(SPACE_2)
	s.content_margin_left = SPACE_3
	return s


static func _flat(bg: Color, padding_x := 8, padding_y := 3, border := Color(0, 0, 0, 0), border_w := 0) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.content_margin_left = padding_x
	s.content_margin_right = padding_x
	s.content_margin_top = padding_y
	s.content_margin_bottom = padding_y
	if border_w > 0:
		s.border_color = border
		s.set_border_width_all(border_w)
	return s


## Bottom rule only (selected tab, link hover).
static func _underline(bg: Color, color: Color, width: int, padding_x := 10) -> StyleBoxFlat:
	var s := _flat(bg, padding_x, 4)
	s.border_color = color
	s.border_width_bottom = width
	return s


## The theme of the interface, built from the tokens (make_theme.gd saves it as the .tres).
static func build_theme() -> Theme:
	var t := Theme.new()
	t.default_font = font("sans")
	t.default_font_size = TYPE["body"][1]

	# Text.
	for type in ["Label", "RichTextLabel", "LinkButton", "CheckBox", "CheckButton", "OptionButton", "LineEdit", "TooltipLabel"]:
		t.set_color("font_color", type, INK)
	t.set_color("default_color", "RichTextLabel", INK)
	t.set_color("font_shadow_color", "Label", Color(0, 0, 0, 0))
	t.set_constant("line_spacing", "Label", 1)

	# Buttons: a sunk paper chip without a border; hover darkens it, pressed and toggled are
	# marked (marker wash with an ink rule), disabled is bare paper.
	var normal := _flat(PAPER_SUNK, 7, 3)
	var hover := _flat(PAPER_DEEP, 7, 3)
	var pressed := _flat(FOCUS_WASH, 7, 3, INK, HAIRLINE)
	var disabled := _flat(Color(0, 0, 0, 0), 7, 3, Color(RULE, 0.6), HAIRLINE)
	var focus := StyleBoxEmpty.new()
	for type in ["Button", "OptionButton", "MenuButton", "CheckBox", "CheckButton"]:
		t.set_stylebox("normal", type, normal if type in ["Button", "OptionButton", "MenuButton"] else StyleBoxEmpty.new())
		t.set_stylebox("hover", type, hover)
		t.set_stylebox("pressed", type, pressed)
		t.set_stylebox("hover_pressed", type, pressed)
		t.set_stylebox("disabled", type, disabled)
		t.set_stylebox("focus", type, focus)
		t.set_color("font_color", type, INK)
		t.set_color("font_hover_color", type, INK)
		t.set_color("font_pressed_color", type, INK)
		t.set_color("font_hover_pressed_color", type, INK)
		t.set_color("font_focus_color", type, INK)
		t.set_color("font_disabled_color", type, INK_3)
		t.set_font_size("font_size", type, TYPE["body"][1])
	t.set_font("font", "Button", font("sans_semibold"))
	t.set_font_size("font_size", "Button", 13)

	# Primary action (Next season, Order): ink plate with paper text.
	t.set_type_variation("PrimaryButton", "Button")
	t.set_stylebox("normal", "PrimaryButton", _flat(INK, 14, 6))
	t.set_stylebox("hover", "PrimaryButton", _flat(Color("#3a342c"), 14, 6))
	t.set_stylebox("pressed", "PrimaryButton", _flat(Color("#000000"), 14, 6))
	t.set_stylebox("disabled", "PrimaryButton", _flat(INK_3, 14, 6))
	for key in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_disabled_color"]:
		t.set_color(key, "PrimaryButton", PAPER)
	t.set_font("font", "PrimaryButton", font("sans_bold"))
	t.set_font_size("font_size", "PrimaryButton", 15)

	# Quiet button (lists, toolbars): no border until hovered; the toggled one is marked.
	t.set_type_variation("QuietButton", "Button")
	t.set_stylebox("normal", "QuietButton", _flat(Color(0, 0, 0, 0), 6, 3))
	t.set_stylebox("hover", "QuietButton", _flat(PAPER_SUNK, 6, 3))
	t.set_stylebox("pressed", "QuietButton", _flat(FOCUS_WASH, 6, 3))
	t.set_stylebox("hover_pressed", "QuietButton", _flat(FOCUS_WASH, 6, 3))
	t.set_stylebox("disabled", "QuietButton", _flat(Color(0, 0, 0, 0), 6, 3))
	t.set_font("font", "QuietButton", font("sans"))

	# Link: underlined on hover (story "Show on the map", "Full report").
	t.set_type_variation("LinkLikeButton", "Button")
	t.set_stylebox("normal", "LinkLikeButton", _flat(Color(0, 0, 0, 0), 2, 1))
	t.set_stylebox("hover", "LinkLikeButton", _underline(Color(0, 0, 0, 0), INK, 1, 2))
	t.set_stylebox("pressed", "LinkLikeButton", _underline(Color(0, 0, 0, 0), INK, 1, 2))
	t.set_font("font", "LinkLikeButton", font("sans_semibold"))
	t.set_font_size("font_size", "LinkLikeButton", 13)

	# Panels and windows.
	t.set_stylebox("panel", "PanelContainer", panel_box())
	t.set_stylebox("panel", "Panel", panel_box())
	t.set_type_variation("WindowPanel", "PanelContainer")
	t.set_stylebox("panel", "WindowPanel", panel_box(PAPER, SPACE_5 - 4, true, INK_3))
	t.set_stylebox("panel", "TooltipPanel", _flat(PAPER, 8, 5, INK, HAIRLINE))
	t.set_color("font_color", "TooltipLabel", INK)

	# Tabs: words on paper, the selected one underlined in ink.
	t.set_stylebox("panel", "TabContainer", StyleBoxEmpty.new())
	t.set_stylebox("tabbar_background", "TabContainer", StyleBoxEmpty.new())
	t.set_stylebox("tab_selected", "TabContainer", _underline(Color(0, 0, 0, 0), INK, RULE_HEAVY))
	t.set_stylebox("tab_unselected", "TabContainer", _underline(Color(0, 0, 0, 0), RULE, HAIRLINE))
	t.set_stylebox("tab_hovered", "TabContainer", _underline(PAPER_SUNK, INK_3, HAIRLINE))
	t.set_stylebox("tab_focus", "TabContainer", StyleBoxEmpty.new())
	t.set_color("font_selected_color", "TabContainer", INK)
	t.set_color("font_unselected_color", "TabContainer", INK_2)
	t.set_color("font_hovered_color", "TabContainer", INK)
	t.set_font("font", "TabContainer", font("sans_semibold"))
	t.set_font_size("font_size", "TabContainer", 13)

	# Scroll bars: a thin ink grabber on a hairline track.
	for type in ["VScrollBar", "HScrollBar"]:
		var track := StyleBoxFlat.new()
		track.bg_color = Color(RULE, 0.35)
		track.set_content_margin_all(3)
		var grab := StyleBoxFlat.new()
		grab.bg_color = INK_3
		grab.set_content_margin_all(3)
		var grab_hi := grab.duplicate()
		grab_hi.bg_color = INK_2
		t.set_stylebox("scroll", type, track)
		t.set_stylebox("grabber", type, grab)
		t.set_stylebox("grabber_highlight", type, grab_hi)
		t.set_stylebox("grabber_pressed", type, grab_hi)

	# Sliders and progress bars.
	var slider := StyleBoxFlat.new()
	slider.bg_color = RULE
	slider.content_margin_top = 2
	slider.content_margin_bottom = 2
	var slider_fill := slider.duplicate()
	slider_fill.bg_color = INK
	t.set_stylebox("slider", "HSlider", slider)
	t.set_stylebox("grabber_area", "HSlider", slider_fill)
	t.set_stylebox("grabber_area_highlight", "HSlider", slider_fill)
	var bar_bg := _flat(PAPER_SUNK, 0, 0, RULE, HAIRLINE)
	var bar_fill := _flat(INK_2, 0, 0)
	t.set_stylebox("background", "ProgressBar", bar_bg)
	t.set_stylebox("fill", "ProgressBar", bar_fill)
	t.set_color("font_color", "ProgressBar", INK)

	# Text fields and menus.
	t.set_stylebox("normal", "LineEdit", _flat(PAPER, 6, 3, RULE, HAIRLINE))
	t.set_stylebox("focus", "LineEdit", _flat(PAPER, 6, 3, INK, HAIRLINE))
	t.set_stylebox("panel", "PopupMenu", _flat(PAPER, 6, 6, INK, HAIRLINE))
	t.set_color("font_color", "PopupMenu", INK)
	t.set_color("font_hover_color", "PopupMenu", INK)
	t.set_stylebox("hover", "PopupMenu", _flat(FOCUS_WASH, 6, 2))
	t.set_color("font_separator_color", "PopupMenu", INK_2)
	return t
