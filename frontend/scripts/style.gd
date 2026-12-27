extends RefCounted
## Design system of the interface ("ink on paper", `docs/ui-design.md`): the tokens (colours,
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
##   - Ink on paper, drawn by hand: pen lines that wobble a little (ink_box.gd, `rule`), washes of
##     colour with irregular edges, paper grain on the map. Numbers and data stay crisp.
##   - Text is ink; a number is coloured only when it crosses an alert threshold.
##   - Two accents, reserved: ALERT (signal red) for critical alerts, FOCUS (marker yellow) for
##     what the player looks at now (selected view, selected unit, the lead story's place).
##     CAUTION (ochre) is the one intermediate alert level.
##   - Handwriting (Kalam) for headlines, titles and decks; a highly readable sans (Source Sans 3)
##     for numbers, labels, data, controls and explanations. The newspaper keeps its printed
##     faces (Old Standard TT, the Fraktur masthead) as an object of the world.
##   - Hand-drawn rules and boxes instead of nested panels, one shadow level for paper on the map.

const InkBox := preload("res://scripts/ink_box.gd")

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
## Warm ink (temperature, heat): sepia red.
const SERIES_WARM := Color("#a8502a")
## A further series (a second scenario): green-grey ink.
const SERIES_EXTRA := Color("#5b7a52")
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

## Units that a search finds (analysis.gd) or a loss colours (economy.gd), from little to much: marker yellow to signal red.
const RAMP_FIND := [FOCUS, SERIES_WARM, ALERT]

## The levels 1 to 4 of the European avalanche danger scale in its colours (danger_map.gd); level 4 stands for 4 and 5. Always with the number.
const DANGER := [Color("#ccff66"), Color("#ffff00"), Color("#ff9900"), Color("#ff0000")]
## A day shown as "2 to 3": half way between the two colours, as the ramp of the map gives it.
const DANGER_BETWEEN := Color("#ffcc00")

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
	"sediment": [RAMP_LOAD, false],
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


## A class colour of a class map as the map shows it under the ink wash (the legend swatches use
## it; terrain_view.gdshader does the same in linear colour).
static func class_color(c: Color) -> Color:
	var grey := c.get_luminance()
	return c.lerp(Color(grey, grey, grey), 0.2 * MAP_WASH).lerp(MAP_PAPER, 0.25 * MAP_WASH)


## Plain terrain: how far the band colours are muted towards the paper (0 = as exported).
const RELIEF_MUTE := 0.62
## Outside the catchment the terrain fades into the map paper by this much.
const OUTSIDE_FADE := 0.72
## Focus: how strongly the map outside the focus is faded and desaturated.
const FOCUS_DIM := 0.62
## Strength of the ink wash on the map (pigment variation, pooling at unit borders, pencil
## hatching, paper grain; terrain_view.gdshader `wash`).
const MAP_WASH := 1.0
## National border: a pen line in ink on a paper halo (between two neighbours: INK_3).
const BORDER_INK := INK
## Cells of a view that are not known (paper grey under full hatching).
const UNKNOWN := Color("#cfc7b5")
## Rivers (low and high flow).
const RIVER_LOW := Color("#8fb4cf")
const RIVER_HIGH := Color("#1f4e79")

## Weather of the season playback (weather.gd, weather.gdshaderinc): rain in the blue-black ink of the
## rivers, snowfall as asterisks in the second ink over a paper-white wash, cloud as a wash of the
## third ink, strong wind as strokes of the second ink.
const WEATHER_RAIN := RIVER_HIGH
const WEATHER_SNOW := INK_2
const WEATHER_SNOW_WASH := PAPER
const WEATHER_CLOUD := INK_3
const WEATHER_WIND := INK_2

## Z-order of the map, bottom to top (render priority of the 3D overlays, canvas layers of the
## 2D ones). Shader passes inside the terrain follow the same order.
const Z_ORDER := [
	"terrain relief (muted band colours, hill shading)",
	"view fill (ramp or classes)",
	"ink wash (pigment variation, pooling at unit borders)",
	"uncertainty hatching (pencil)",
	"foreign units (paper wash, counter-hatching)",
	"land outside the catchment (paper)",
	"focus dimming (everything outside the focus)",
	"focus outline (ink) and selected unit",
	"build pick and hover tint",
	"paper grain",
	"weather of the season playback (cloud wash, rain hatching, snow asterisks, wind strokes)",
	"national borders (last in the terrain shader, readable over a dimmed map)",
	"rivers, lakes (own geometry)",
	"catchment outline",
	"settlements and industry",
	"station markers",
	"map labels (Kalam on a paper halo)",
	"focus callout (canvas layer 3)",
]
## Canvas layers of the 2D interface.
const LAYER_MAP_MARKS := 1  # marks of the weather replay on the map (weather.gd): under every panel
const LAYER_UI := 2  # docks, legend, top bar, status line (layout.gd)
const LAYER_MAP_NOTES := 3  # callout, folded newspaper
const LAYER_WINDOWS := 4  # windows (layout.gd overlay)
const LAYER_CHARTS := 6  # enlarged charts (chart.gd Overlay)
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
	"hand": "Kalam-Regular.ttf",
	"hand_bold": "Kalam-Bold.ttf",
	"serif": "OldStandard-Regular.ttf",
	"serif_italic": "OldStandard-Italic.ttf",
	"serif_bold": "OldStandard-Bold.ttf",
	"masthead": "UnifrakturMaguntia-Book.ttf",
}

## Type scale: role -> [face, size px, colour]. Sizes are for a 1440 x 810 window.
const TYPE := {
	"masthead": ["masthead", 26, INK],  # the newspaper only
	"display": ["hand_bold", 30, INK],  # lead headline of a front page, window titles
	"headline": ["hand_bold", 24, INK],  # lead headline in the dock, inspector title, season name
	"title": ["hand_bold", 19, INK],  # legend title, summary headline, section heads of windows
	"deck": ["hand", 16, INK_2],  # line under a headline
	"figure": ["sans_bold", 26, INK],  # key numbers: the readable face, never handwriting
	"story": ["serif", 15, INK],  # newspaper story text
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
	if f != null and face.begins_with("hand"):
		# Kalam has tall ascenders and descenders for its loops; headings sit tighter.
		var v := FontVariation.new()
		v.base_font = f
		v.spacing_top = -5
		v.spacing_bottom = -4
		f = v
	_fonts[face] = f
	return f


## Every font the interface may use (theme check, `theme_checks.gd`).
static func all_fonts() -> Array:
	var out := [kicker_font()]
	for face in FONT_FILES:
		var f := font(face)
		if f != null:
			out.append(f)
	return out


## The colours of the design (theme check): a colour override must be one of these (alpha free).
static func palette() -> Array:
	return [PAPER, PAPER_PANEL, PAPER_SUNK, PAPER_DEEP, MAP_PAPER, INK, INK_2, INK_3, RULE, ALERT,
		ALERT_WASH, CAUTION, CAUTION_WASH, FOCUS, FOCUS_WASH, SERIES_PLAYER, SERIES_MODEL, SERIES_RECORD,
		SERIES_COMPARE, SERIES_EXTRA, SERIES_WARM, CHART_GRID, UNKNOWN, RIVER_LOW, RIVER_HIGH, Color(0, 0, 0, 0)]


## True when `c` is a colour of the palette (any alpha).
static func is_token(c: Color) -> bool:
	for t in palette():
		if absf(t.r - c.r) < 0.004 and absf(t.g - c.g) < 0.004 and absf(t.b - c.b) < 0.004:
			return true
	return c.a < 0.01


## A label with the look of the old per-script helpers (`_label(parent, text, size, colour)`):
## 15 px and up is a heading in the handwriting (section heads), smaller text the readable sans.
static func label_sized(parent: Node, content: String, size_px: int, color: Color, wrap := false) -> Label:
	var role := "body"
	# Numbers stay in the readable face at every size; words of 16 px and up are headings.
	var numeric := content.length() > 0 and content[0] in "0123456789+-−."
	if size_px >= 16 and numeric:
		role = "figure"
	elif size_px >= 20:
		role = "headline"
	elif size_px >= 15:
		role = "title"
	var label := text(parent, content, role, wrap, color)
	if size_px < 16 or numeric:
		label.add_theme_font_size_override("font_size", size_px)
	return label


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


## A whole number with thousands separators (127,955), as the figures of the windows.
static func grouped(v: float) -> String:
	var digits := "%.0f" % absf(v)
	var out := ""
	while digits.length() > 3:
		out = "," + digits.substr(digits.length() - 3) + out
		digits = digits.substr(0, digits.length() - 3)
	return ("-" if v <= -0.5 else "") + digits + out


## Units and figures as the player reads them: m3 -> m³, km2 -> km², degC and "degrees C" -> °C,
## +- -> ±, and whole numbers of four digits and more with thousands separators (21336 -> 21,336,
## 4975 -> 4,975; a four-digit number from 1800 to 2200 stays as a year unless a unit follows).
## The model, the tables and the API write them plainly. Applied by `text` and the charts, so every label and axis shows the same form.
static var _unit_rules: Array = []
static var _long_number: RegEx
static var _unit_after: RegEx


static func units(t: String) -> String:
	if _unit_rules.is_empty():
		for pair in [["\\b(k|M|h|c)?m3\\b", "$1m³"], ["\\b(k|M|h|c)?m2\\b", "$1m²"], ["\\bdeg ?C\\b", "°C"], ["\\bdegrees C\\b", "°C"], ["\\+-|\\+/-", "±"]]:
			var r := RegEx.new()
			r.compile(pair[0])
			_unit_rules.append([r, pair[1]])
		_long_number = RegEx.create_from_string("(?<![\\d.,])\\d{4,}(?!\\d|[.,]\\d)")
		_unit_after = RegEx.create_from_string("^ ?(people|residents|m\\b|m²|m³|km|ha\\b|t\\b|kg|L\\b|MW|GWh|units|towns|EUR|mm\\b|°C)")
	var out := t
	for rule in _unit_rules:
		out = rule[0].sub(out, rule[1], true)
	var matches := _long_number.search_all(out)
	for k in range(matches.size() - 1, -1, -1):
		var m: RegExMatch = matches[k]
		var v := float(m.get_string())
		# Four digits from 1800 to 2200 are a year unless a unit follows (2634 m³, 1990 m).
		if m.get_string().length() == 4 and v >= 1800.0 and v <= 2200.0 and _unit_after.search(out.substr(m.get_end(), 12)) == null:
			continue
		out = out.substr(0, m.get_start()) + grouped(v) + out.substr(m.get_end())
	return out


## A drawn icon of `assets/icons` (our own drawings); null when it is missing.
static func icon(name: String) -> Texture2D:
	var path := "res://assets/icons/%s.svg" % name
	return load(path) if ResourceLoader.exists(path) else null


static func text(parent: Node, content: String, role := "body", wrap := false, color := Color(0, 0, 0, 0)) -> Label:
	var label := Label.new()
	var spec: Array = TYPE.get(role, TYPE["body"])
	content = units(content)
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


## A pen line drawn by hand across its width (a slight wobble, overshoot and a faint second pass,
## as ink_box.gd).
class InkRule:
	extends Control

	var color := INK
	var width := 1.0
	var double := false
	var vertical := false

	func _init() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func _draw() -> void:
		var box: StyleBox = InkBox.new()
		box.ink_color = color
		box.ink_width = width
		box.edge = InkBox.Edge.BOTTOM
		box.wobble = 0.8
		if vertical:
			box.edge = InkBox.Edge.LEFT
			box.draw(get_canvas_item(), Rect2(Vector2(size.x / 2.0, 0), Vector2(1.0, size.y)))
			return
		var y := size.y - width
		box.draw(get_canvas_item(), Rect2(Vector2(0, y - 1.0), Vector2(size.x, 1.0)))
		if double:
			box.ink_width = 1.0
			box.seed = 2.7
			box.draw(get_canvas_item(), Rect2(Vector2(0, y - 4.0 - width), Vector2(size.x, 1.0)))


## A horizontal rule; `double` draws a heavy line under a hairline (masthead, report head).
static func rule(parent: Node, weight := HAIRLINE, color := RULE, double := false) -> Control:
	var r := InkRule.new()
	r.color = INK if double else color
	r.width = float(RULE_HEAVY if double else weight) * (1.2 if color == INK or double else 1.0)
	r.double = double
	r.custom_minimum_size = Vector2(0, 7 if double else 3 + weight)
	parent.add_child(r)
	return r


## A vertical pen line over the height of its row.
static func vrule(parent: Node, color := INK) -> Control:
	var r := InkRule.new()
	r.color = color
	r.vertical = true
	r.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	r.size_flags_vertical = Control.SIZE_EXPAND_FILL
	r.custom_minimum_size = Vector2(4, 0)
	parent.add_child(r)
	return r


## Vertical space.
static func gap(parent: Node, height: int) -> void:
	var g := Control.new()
	g.custom_minimum_size = Vector2(0, height)
	g.mouse_filter = Control.MOUSE_FILTER_IGNORE
	parent.add_child(g)


## A hand-drawn ink box (ink_box.gd): `bg` fill (a wash with an irregular edge when `wash`), pen
## lines on `edge` in `ink`, `padding` inside.
static func ink_box(bg := Color(0, 0, 0, 0), ink := INK, width := 1.2, edge := 0, padding := SPACE_2, wash := false, shadow := false) -> StyleBox:
	var b: StyleBox = InkBox.new()
	b.bg_color = bg
	b.ink_color = ink
	b.ink_width = width
	b.edge = edge
	b.wash = wash
	b.shadow = shadow
	b.set_content_margin_all(padding)
	return b


## Panel style: paper with a hand-drawn border; `shadow` for paper lying on the map.
static func panel_box(bg := PAPER_PANEL, padding := SPACE_3, shadow := true, border := INK_2) -> StyleBox:
	var b := ink_box(bg, border, 1.1, InkBox.Edge.ALL, padding, false, shadow)
	b.wobble = 1.1
	return b


## A box inside a panel: a wash in the colour of its level and a pen line on the left.
static func story_box(level: int) -> StyleBox:
	var bg := ALERT_WASH if level == Level.CRITICAL else (CAUTION_WASH if level == Level.CAUTION else PAPER_SUNK)
	var b := ink_box(bg, level_color(level) if level >= Level.CAUTION else INK, 2.2, InkBox.Edge.LEFT, SPACE_2, true)
	b.content_margin_left = SPACE_3
	return b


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


## A button box: a fill (a wash with an irregular edge when `wash`) inside a pen outline.
static func _ink_button(bg: Color, ink: Color, width: float, padding_x := 8, padding_y := 3, wash := false) -> StyleBox:
	var b := ink_box(bg, ink, width, InkBox.Edge.ALL if width > 0.0 else InkBox.Edge.NONE, padding_x, wash)
	b.content_margin_top = padding_y
	b.content_margin_bottom = padding_y
	return b


## A pen line under the content (tabs, links).
static func _ink_line(ink: Color, width: float, padding_x := 8, padding_y := 3) -> StyleBox:
	var b := ink_box(Color(0, 0, 0, 0), ink, width, InkBox.Edge.BOTTOM, padding_x)
	b.content_margin_top = padding_y
	b.content_margin_bottom = padding_y + 2
	return b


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

	# Buttons: a pale wash in a pen outline; hover deepens the wash, pressed and toggled are a
	# marker wash in ink. Disabled has neither wash nor outline: what has an outline can be clicked.
	var normal := _ink_button(PAPER_SUNK, INK_3, 0.9, 8, 3, true)
	var hover := _ink_button(PAPER_DEEP, INK, 1.4, 8, 3, true)
	var pressed := _ink_button(FOCUS_WASH, INK, 1.4, 8, 3, true)
	var disabled := _ink_button(Color(0, 0, 0, 0), Color(0, 0, 0, 0), 0.0, 8, 3)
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
	t.set_stylebox("normal", "PrimaryButton", _ink_button(INK, INK, 1.2, 14, 6, true))
	t.set_stylebox("hover", "PrimaryButton", _ink_button(INK_2, INK, 1.2, 14, 6, true))
	t.set_stylebox("pressed", "PrimaryButton", _ink_button(INK, FOCUS, 1.6, 14, 6, true))
	t.set_stylebox("disabled", "PrimaryButton", _ink_button(INK_3, INK_3, 1.0, 14, 6, true))
	for key in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_disabled_color"]:
		t.set_color(key, "PrimaryButton", PAPER)
	t.set_font("font", "PrimaryButton", font("sans_bold"))
	t.set_font_size("font_size", "PrimaryButton", 15)

	# Quiet button (lists, toolbars): no border until hovered; the toggled one is marked.
	t.set_type_variation("QuietButton", "Button")
	t.set_stylebox("normal", "QuietButton", _ink_button(Color(0, 0, 0, 0), Color(0, 0, 0, 0), 0.0, 6, 3))
	t.set_stylebox("hover", "QuietButton", _ink_button(PAPER_SUNK, Color(0, 0, 0, 0), 0.0, 6, 3, true))
	t.set_stylebox("pressed", "QuietButton", _ink_button(FOCUS_WASH, Color(0, 0, 0, 0), 0.0, 6, 3, true))
	t.set_stylebox("hover_pressed", "QuietButton", _ink_button(FOCUS_WASH, Color(0, 0, 0, 0), 0.0, 6, 3, true))
	t.set_stylebox("disabled", "QuietButton", _ink_button(Color(0, 0, 0, 0), Color(0, 0, 0, 0), 0.0, 6, 3))
	t.set_font("font", "QuietButton", font("sans"))

	# Tool of the top bar: an icon over a word in a pen outline, so it reads as a button before the mouse
	# is on it; open or active it is marked.
	t.set_type_variation("ToolbarButton", "Button")
	t.set_stylebox("normal", "ToolbarButton", _ink_button(PAPER_SUNK, INK_2, 1.1, 7, 4, true))
	t.set_stylebox("hover", "ToolbarButton", _ink_button(PAPER_DEEP, INK, 1.7, 7, 4, true))
	t.set_stylebox("pressed", "ToolbarButton", _ink_button(FOCUS_WASH, INK, 1.7, 7, 4, true))
	t.set_stylebox("hover_pressed", "ToolbarButton", _ink_button(FOCUS_WASH, INK, 1.7, 7, 4, true))
	t.set_font("font", "ToolbarButton", font("sans_semibold"))
	t.set_font_size("font_size", "ToolbarButton", 12)
	t.set_constant("h_separation", "ToolbarButton", 2)
	t.set_constant("icon_max_width", "ToolbarButton", 22)

	# Figure of the top bar that opens its window: a lighter outline on bare paper (its labels lie inside).
	t.set_type_variation("FigureButton", "Button")
	t.set_stylebox("normal", "FigureButton", _ink_button(Color(0, 0, 0, 0), RULE, 1.0, 8, 3))
	t.set_stylebox("hover", "FigureButton", _ink_button(PAPER_DEEP, INK, 1.7, 8, 3, true))
	t.set_stylebox("pressed", "FigureButton", _ink_button(FOCUS_WASH, INK, 1.7, 8, 3, true))

	# Link: underlined on hover (story "Show on the map", "Full report").
	t.set_type_variation("LinkLikeButton", "Button")
	t.set_stylebox("normal", "LinkLikeButton", _ink_line(INK_3, 0.8, 2, 1))
	t.set_stylebox("hover", "LinkLikeButton", _ink_line(INK, 1.3, 2, 1))
	t.set_stylebox("pressed", "LinkLikeButton", _ink_line(INK, 1.3, 2, 1))
	t.set_font("font", "LinkLikeButton", font("sans_semibold"))
	t.set_font_size("font_size", "LinkLikeButton", 13)

	# Panels and windows.
	t.set_stylebox("panel", "PanelContainer", panel_box())
	t.set_stylebox("panel", "Panel", panel_box())
	t.set_type_variation("WindowPanel", "PanelContainer")
	t.set_stylebox("panel", "WindowPanel", panel_box(PAPER, SPACE_5 - 4, true, INK))
	t.set_stylebox("panel", "TooltipPanel", ink_box(PAPER, INK, 1.0, InkBox.Edge.ALL, 7))
	t.set_color("font_color", "TooltipLabel", INK)

	# Tabs: words on paper, the selected one underlined in ink.
	t.set_stylebox("panel", "TabContainer", StyleBoxEmpty.new())
	t.set_stylebox("tabbar_background", "TabContainer", StyleBoxEmpty.new())
	t.set_stylebox("tab_selected", "TabContainer", _ink_line(INK, 2.2, 10, 4))
	t.set_stylebox("tab_unselected", "TabContainer", _ink_line(RULE, 1.0, 10, 4))
	t.set_stylebox("tab_hovered", "TabContainer", _ink_line(INK_3, 1.2, 10, 4))
	t.set_stylebox("tab_focus", "TabContainer", StyleBoxEmpty.new())
	t.set_color("font_selected_color", "TabContainer", INK)
	t.set_color("font_unselected_color", "TabContainer", INK_2)
	t.set_color("font_hovered_color", "TabContainer", INK)
	t.set_color("font_disabled_color", "TabContainer", INK_3)
	t.set_color("font_outline_color", "TabContainer", PAPER)
	t.set_font("font", "TabContainer", font("hand_bold"))
	t.set_font_size("font_size", "TabContainer", 16)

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

	# Separators: a pen hairline.
	var hsep := ink_box(Color.TRANSPARENT, INK_3, 1.0, InkBox.Edge.BOTTOM, 0)
	t.set_stylebox("separator", "HSeparator", hsep)
	t.set_constant("separation", "HSeparator", 9)
	var vsep := ink_box(Color.TRANSPARENT, INK_3, 1.0, InkBox.Edge.LEFT, 0)
	t.set_stylebox("separator", "VSeparator", vsep)
	t.set_constant("separation", "VSeparator", 9)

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
	t.set_stylebox("normal", "LineEdit", ink_box(PAPER, INK_3, 0.9, InkBox.Edge.ALL, 6))
	t.set_stylebox("focus", "LineEdit", ink_box(PAPER, INK, 1.2, InkBox.Edge.ALL, 6))
	t.set_color("font_placeholder_color", "LineEdit", INK_3)
	t.set_color("caret_color", "LineEdit", INK)
	t.set_color("clear_button_color", "LineEdit", INK_2)
	t.set_color("font_disabled_color", "PopupMenu", INK_3)
	t.set_stylebox("panel", "PopupMenu", ink_box(PAPER, INK, 1.1, InkBox.Edge.ALL, 6))
	t.set_color("font_color", "PopupMenu", INK)
	t.set_color("font_hover_color", "PopupMenu", INK)
	t.set_stylebox("hover", "PopupMenu", _flat(FOCUS_WASH, 6, 2))
	t.set_color("font_separator_color", "PopupMenu", INK_2)
	return t
