extends Node
## The newspaper of historic world events (`docs/modules/events.md`): after a season with news a
## folded paper lies at the corner of the map; a click opens the front page of the season
## (masthead, date, lead story with picture, side stories, and what each event does in the game),
## the cross dismisses it. Several events in one season share one front page, the most important
## as the lead story. The archive lists every front page so far, and the Newspaper button of the
## top bar opens the latest. Nothing here blocks the season loop.
##
## Data: `UpstreamActions.news_count`, `news_page`, `news_archive` (`sim/upstream-godot/src/
## news_api.rs`); the events and their effects are Rust (`upstream_game::world_events`). Pictures:
## `assets/news/<event id>.jpg` with the credit line from `assets/news/credits.cfg` (licences in
## `assets/news/CREDITS.md`), printed in newsprint by `shaders/newsprint.gdshader`. Fonts: Old
## Standard TT and UnifrakturMaguntia (SIL OFL, `assets/fonts/`). The masthead is fictional.
##
## The strongest items of the simulated news (docs/modules/news.md) stand on the same pages. Those of the last season have a link
## to what explains them: a page Why, the Economy window or another window.
##
## Automated runs (UPSTREAM_SEASONS) show no paper unless UPSTREAM_NEWS asks for it:
##   UPSTREAM_NEWS=paper     the folded paper on the map
##   UPSTREAM_NEWS=1         the latest front page
##   UPSTREAM_NEWS=archive   the archive
##   UPSTREAM_NEWS_PAGE=N    front page N of the archive (0 = oldest, -1 = latest)

const Style := preload("res://scripts/style.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const Language := preload("res://scripts/language.gd")
const Audio := preload("res://scripts/audio.gd")
const Words := preload("res://scripts/explain_words.gd")
# The paper keeps its printed faces, in the colours and pen lines of the interface (style.gd).
const PAPER := Style.PAPER
const PAPER_DARK := Style.PAPER_SUNK
const INK := Style.INK
const INK_DIM := Style.INK_2
const ACCENT := Style.ALERT
const MASTHEAD := "The Upstream Chronicle"
const MOTTO := "Water, weather and the wide world, every season since 1950"
const IMAGE_DIR := "res://assets/news/"
const FONT_DIR := "res://assets/fonts/"
const MONTHS := ["January", "February", "March", "April", "May", "June", "July", "August",
	"September", "October", "November", "December"]
const ARCHIVE := -2

var api  # UpstreamActions
var layout  # layout.gd
var explain  # explain.gd, for the links of the simulated news and the names of places
var economy  # economy.gd
var fonts := {}
var _credits := ConfigFile.new()
var _shader: Shader
var _window: PanelContainer
var _toolbar_label: Label
var _older: Button
var _newer: Button
var _archive_button: Button
var _scroll: ScrollContainer
var _body: VBoxContainer
var _folded: FoldedPaper
var _folded_layer: CanvasLayer
var _top_button: Button
var _page := -1  # page shown, ARCHIVE for the archive
var _seen := 0  # front pages the player has opened or dismissed
var _automated := OS.get_environment("UPSTREAM_SEASONS") != "" or OS.get_environment("UPSTREAM_SCREENSHOT") != ""


## The folded paper on the map: masthead, the lead headline and a hint of columns; a click opens
## the front page, the cross dismisses it.
class FoldedPaper:
	extends Control

	signal open_requested
	signal dismissed

	var headline := ""
	var season := ""
	var more := 0
	var fonts := {}
	var _close: Button

	func _init() -> void:
		custom_minimum_size = Vector2(176, 118)
		size = custom_minimum_size
		pivot_offset = size / 2.0
		rotation = deg_to_rad(-5.0)
		mouse_filter = Control.MOUSE_FILTER_STOP
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		_close = Button.new()
		_close.text = "x"
		_close.flat = true
		_close.focus_mode = Control.FOCUS_NONE
		_close.tooltip_text = "Put the paper away (the Newspaper button of the top bar opens it again)"
		_close.add_theme_color_override("font_color", INK_DIM)
		_close.add_theme_color_override("font_hover_color", ACCENT)
		_close.add_theme_font_size_override("font_size", 13)
		_close.position = Vector2(size.x - 22, -2)
		_close.size = Vector2(20, 20)
		_close.pressed.connect(func(): dismissed.emit())
		add_child(_close)

	func set_news(p_headline: String, p_season: String, p_more: int) -> void:
		headline = p_headline
		season = p_season
		more = p_more
		tooltip_text = "Read the newspaper of %s" % season
		queue_redraw()

	func _gui_input(event: InputEvent) -> void:
		if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
			open_requested.emit()
			accept_event()

	func _draw() -> void:
		var w := size.x
		var h := size.y
		# Shadow, then the paper with its fold: the right half lies a little lower.
		draw_rect(Rect2(Vector2(5, 6), size), Color(Style.INK, 0.25))
		draw_rect(Rect2(Vector2.ZERO, size), PAPER)
		draw_rect(Rect2(Vector2(w * 0.62, 0), Vector2(w * 0.38, h)), PAPER_DARK)
		draw_line(Vector2(w * 0.62, 0), Vector2(w * 0.62, h), Style.RULE, 1.0)
		draw_rect(Rect2(Vector2.ZERO, size), Style.INK_3, false, 1.0)
		var black: Font = fonts.get("masthead")
		var bold: Font = fonts.get("bold")
		var regular: Font = fonts.get("regular")
		if black != null:
			draw_string(black, Vector2(8, 22), Language.text(MASTHEAD), HORIZONTAL_ALIGNMENT_LEFT, w - 30, 13, INK)
		draw_line(Vector2(8, 28), Vector2(w - 8, 28), INK, 1.5)
		if regular != null:
			draw_string(regular, Vector2(8, 38), Language.text(season).to_upper(), HORIZONTAL_ALIGNMENT_LEFT, w - 16, 8, INK_DIM)
		draw_line(Vector2(8, 42), Vector2(w - 8, 42), INK, 0.8)
		if bold != null:
			draw_multiline_string(bold, Vector2(8, 55), Language.text(headline), HORIZONTAL_ALIGNMENT_LEFT, w * 0.62 - 12, 11, 4, INK)
		# Columns of type and a picture block on the folded half.
		for i in 5:
			var y := 92.0 + i * 5.0
			draw_line(Vector2(8, y), Vector2(w * 0.62 - 8, y), Style.INK_3, 1.0)
		draw_rect(Rect2(Vector2(w * 0.62 + 6, 48), Vector2(w * 0.38 - 12, 30)), Style.INK_3)
		for i in 6:
			var y := 84.0 + i * 5.0
			draw_line(Vector2(w * 0.62 + 6, y), Vector2(w - 6, y), Style.INK_3, 1.0)
		if more > 0 and regular != null:
			draw_string(regular, Vector2(w * 0.62 + 6, h - 4), Language.text("+%d more" % more), HORIZONTAL_ALIGNMENT_LEFT, w * 0.38 - 8, 8, ACCENT)


func setup(p_api, p_layout) -> void:
	api = p_api
	layout = p_layout
	_load_fonts()
	_credits.load(IMAGE_DIR + "credits.cfg")
	_shader = load("res://shaders/newsprint.gdshader")
	_build_window()
	_folded = FoldedPaper.new()
	_folded.fonts = fonts
	_folded.visible = false
	_folded.open_requested.connect(func(): open_page(-1))
	_folded.dismissed.connect(_dismiss)
	_folded_layer = CanvasLayer.new()
	_folded_layer.layer = Style.LAYER_MAP_NOTES
	add_child(_folded_layer)
	_folded_layer.add_child(_folded)
	_top_button = layout.add_tool("News", "news", "The newspaper: front page of the latest season with world news, and the archive", func(): open_page(-1))
	_top_button.disabled = true


func _load_fonts() -> void:
	for pair in [["masthead", "masthead"], ["regular", "serif"], ["italic", "serif_italic"], ["bold", "serif_bold"]]:
		var font: Font = Style.font(pair[1])
		if font != null:
			fonts[pair[0]] = font


## Front page `index` with the names of its places.
func page_of(index: int) -> Dictionary:
	var page: Dictionary = api.news_page(index)
	for s in page.get("stories", []):
		for key in ["headline", "deck", "story"]:
			s[key] = _places(s[key])
	return page


func _places(text: String) -> String:
	return Words.places(text, explain.sites if explain != null else null, true) if "<u" in text else text


## Called after every season: a new front page puts the folded paper on the map.
func refresh() -> void:
	var count: int = api.news_count()
	_top_button.disabled = count == 0
	if count > _seen and (not _automated or OS.get_environment("UPSTREAM_NEWS") != ""):
		var page: Dictionary = page_of(-1)
		var stories: Array = page.get("stories", [])
		if not stories.is_empty():
			_folded.set_news(stories[0]["headline"], _season_name(page), stories.size() - 1)
			_folded.visible = true
	else:
		_folded.visible = false


## The folded paper makes room for the build panel and comes back when it closes.
func make_room(building: bool) -> void:
	_folded_layer.visible = not building


## What a save keeps of the newspaper: the front pages the player has seen.
func save_state() -> Dictionary:
	return {"seen": _seen}


func restore_state(state: Dictionary) -> void:
	_seen = state.get("seen", 0)
	refresh()


## Automated runs: opens what UPSTREAM_NEWS and UPSTREAM_NEWS_PAGE ask for.
func apply_env() -> void:
	refresh()
	var page_env := OS.get_environment("UPSTREAM_NEWS_PAGE")
	var mode := OS.get_environment("UPSTREAM_NEWS")
	if page_env != "":
		open_page(int(page_env))
	elif mode == "archive":
		open_archive()
	elif mode == "1" or mode == "page":
		open_page(-1)


func _process(_delta: float) -> void:
	if _folded == null or not _folded.visible or layout == null:
		return
	var free: Rect2 = layout.free_rect()
	var at := Vector2(free.position.x + 18.0, free.end.y - _folded.size.y - 22.0)
	# It lies above a panel at the bottom of the map (the key of a view or a layer), not on it.
	for r in layout.covered_rects():
		if r.end.y > free.get_center().y and r.intersects(Rect2(at, _folded.size)):
			at.y = maxf(r.position.y - _folded.size.y - 14.0, free.position.y)
	_folded.position = at


func _dismiss() -> void:
	_seen = api.news_count()
	_folded.visible = false


func is_open() -> bool:
	return _window.visible


func close() -> void:
	_window.visible = false


# ---------------------------------------------------------------------------------------------
# Window
# ---------------------------------------------------------------------------------------------

func _build_window() -> void:
	_window = layout.add_window(Vector2(1020, 760), PAPER)
	var frame := Style.ink_box(PAPER, INK, 1.4, Style.InkBox.Edge.ALL, 18, false, true)
	frame.content_margin_top = 10
	_window.add_theme_stylebox_override("panel", frame)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", 6)
	_window.add_child(outer)
	var bar := HBoxContainer.new()
	bar.add_theme_constant_override("separation", 6)
	outer.add_child(bar)
	_toolbar_label = _text(bar, "", "italic", 13, INK_DIM)
	_toolbar_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_older = _paper_button(bar, "Older", func(): open_page(_page - 1))
	_newer = _paper_button(bar, "Newer", func(): open_page(_page + 1))
	_archive_button = _paper_button(bar, "Archive", open_archive)
	_paper_button(bar, "Close", close)
	_scroll = ScrollContainer.new()
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(_scroll)
	_body = VBoxContainer.new()
	_body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_body.add_theme_constant_override("separation", 6)
	_scroll.add_child(_body)


func _paper_button(parent: Control, text: String, callback: Callable) -> Button:
	# The buttons of the interface (theme); on the page itself (archive entries) a link in the
	# paper's face.
	var b := Button.new()
	b.text = text
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _text(parent: Control, text: String, face: String, font_size: int, color := INK, wrap := true) -> Label:
	var label := Label.new()
	label.text = text
	if fonts.has(face):
		label.add_theme_font_override("font", fonts[face])
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(60, 0)
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


func _rule(parent: Control, thickness := 1.0, vertical := false) -> void:
	# Pen lines of the interface (style.gd).
	if vertical:
		Style.vrule(parent, INK)
	else:
		Style.rule(parent, int(thickness), INK)


func _clear() -> void:
	for child in _body.get_children():
		_body.remove_child(child)
		child.queue_free()


## Masthead with the edition line between double rules.
func _masthead(edition: String, season: String) -> void:
	var title := _text(_body, MASTHEAD, "masthead", 48)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var motto := _text(_body, MOTTO, "italic", 13, INK_DIM)
	motto.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_rule(_body, 2.0)
	var line := HBoxContainer.new()
	_body.add_child(line)
	var left := _text(line, edition, "regular", 13)
	left.size_flags_stretch_ratio = 1.0
	var mid := _text(line, season.to_upper(), "bold", 15)
	mid.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var right := _text(line, "Seasonal edition, price one season", "regular", 13)
	right.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_rule(_body, 1.0)
	var gap := Control.new()
	gap.custom_minimum_size = Vector2(0, 2)
	_body.add_child(gap)


## Opens front page `index` (0 oldest, -1 latest).
func open_page(index: int) -> void:
	var count: int = api.news_count()
	if count == 0:
		return
	if index < 0:
		index += count
	index = clampi(index, 0, count - 1)
	var page: Dictionary = page_of(index)
	if page.is_empty():
		return
	_page = index
	if index == count - 1:
		_seen = count
		_folded.visible = false
	_clear()
	var season := _season_name(page)
	_masthead("No. %d" % (index + 1), season)
	var stories: Array = page["stories"]
	var columns := HBoxContainer.new()
	columns.add_theme_constant_override("separation", 16)
	_body.add_child(columns)
	var lead := VBoxContainer.new()
	lead.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	lead.size_flags_stretch_ratio = 1.85
	lead.add_theme_constant_override("separation", 6)
	columns.add_child(lead)
	_rule(columns, 1.0, true)
	var side := VBoxContainer.new()
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.add_theme_constant_override("separation", 6)
	columns.add_child(side)
	_story(lead, stories[0], true)
	# What the lead story means for the player heads the side column, in view without scrolling.
	_effects(side, stories[0], true)
	if stories.size() > 1:
		_text(side, "ALSO THIS SEASON", "bold", 12, ACCENT)
		for i in range(1, stories.size()):
			if i > 1:
				_rule(side, 1.0)
			_story(side, stories[i], false)
	else:
		_earlier(side, index)
	_toolbar_label.text = "Front page %d of %d" % [index + 1, count]
	_older.disabled = index == 0
	_newer.disabled = index == count - 1
	_archive_button.disabled = false
	_window.visible = true
	_scroll.scroll_vertical = 0
	Audio.cue("page")


## One story: headline, deck, picture with credit, dateline and text, and the box with its
## effects in the game.
func _story(box: VBoxContainer, s: Dictionary, lead: bool) -> void:
	_text(box, s["headline"], "bold", 34 if lead else 20)
	if s["deck"] != "":
		_text(box, s["deck"], "italic", 17 if lead else 14, INK_DIM)
	var text := "%s.  %s" % [_dateline(s["date"]), s["story"]]
	if lead:
		# Picture and text side by side, as on a broadsheet.
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 14)
		box.add_child(row)
		var pic := VBoxContainer.new()
		pic.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		pic.add_theme_constant_override("separation", 2)
		row.add_child(pic)
		if not _picture(pic, s["id"], 230.0):
			row.remove_child(pic)
			pic.queue_free()
		var body := _text(row, text, "regular", 16)
		body.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	else:
		_picture(box, s["id"], 120.0)
		_text(box, text, "regular", 14)
		_effects(box, s, false)
	var source := _text(box, "Source: " + s["source"], "italic", 10, INK_DIM)
	source.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY


## The box with what a story does in the game.
func _effects(box: VBoxContainer, s: Dictionary, lead: bool) -> void:
	var effect := PanelContainer.new()
	effect.add_theme_stylebox_override("panel", Style.story_box(Style.Level.NOTICE))
	box.add_child(effect)
	var lines := VBoxContainer.new()
	lines.add_theme_constant_override("separation", 2)
	effect.add_child(lines)
	_text(lines, "WHAT IT MEANS FOR YOUR TERM" if lead else "IN THE GAME", "bold", 12, ACCENT)
	for line in s["effects"]:
		_text(lines, "\u2022 " + line, "regular", 15 if lead else 13)
	match s.get("rule", ""):
		"event_effects":
			ClassMark.add(lines, "event_effects")
		"flood_closures":
			ClassMark.add(lines, "flood_closures")
		"debris_closures":
			ClassMark.add(lines, "debris_closures")
		"snow_closures":
			ClassMark.add(lines, "snow_closures")
	_link(lines, s.get("link", ""))
	if lead:
		var gap := Control.new()
		gap.custom_minimum_size = Vector2(0, 4)
		box.add_child(gap)


## The link of a simulated story to what explains it, when that exists this season (`NewsStory::link`).
func _link(parent: Control, link: String) -> void:
	if link == "" or explain == null:
		return
	var kind := link.get_slice(":", 0)
	var target := link.get_slice(":", 1)
	var text := "Why?"
	var go: Callable = explain.open.bind(link)
	if kind == "economy":
		if economy == null or not economy.unlocked() or not target in economy.tabs():
			return
		text = "To the share market" if target == "market" else "To the economy"
		go = economy.show_tab.bind(target)
	elif kind == "window":
		text = {"law": "To the laws", "food": "To the food supply", "politics": "To the politics window"}[target]
		go = explain.open_target.bind(link)
	elif kind in ["transport", "travel"]:
		# The name of the line holds a ":" itself.
		if explain.transport == null or not explain.transport.available():
			return
		text = "Show on the map"
		go = explain.open_target.bind(link)
	elif not explain.has_cause(link):
		return
	elif kind == "loss":
		# Not why the firm failed: what its industry lost.
		text = "What its industry lost"
	var b := _paper_button(parent, text, func():
		close()
		go.call())
	b.name = "Link"
	b.set_meta("link", link)
	b.theme_type_variation = "LinkLikeButton"
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN


## The picture of an event, printed in newsprint, with caption and credit; nothing (false) when
## the event has no picture.
func _picture(box: VBoxContainer, id: String, height: float) -> bool:
	if not _credits.has_section(id):
		return false
	var path: String = IMAGE_DIR + str(_credits.get_value(id, "file", id + ".jpg"))
	var texture: Texture2D = null
	if ResourceLoader.exists(path):
		texture = load(path)
	else:
		var image := Image.load_from_file(ProjectSettings.globalize_path(path))
		if image != null and not image.is_empty():
			texture = ImageTexture.create_from_image(image)
	if texture == null:
		return false
	var rect := TextureRect.new()
	rect.texture = texture
	rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	rect.custom_minimum_size = Vector2(0, height)
	rect.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var material := ShaderMaterial.new()
	material.shader = _shader
	material.set_shader_parameter("ink", INK)
	material.set_shader_parameter("paper", PAPER)
	rect.material = material
	rect.tooltip_text = str(_credits.get_value(id, "title", ""))
	box.add_child(rect)
	var caption := str(_credits.get_value(id, "caption", ""))
	if caption != "":
		var c := _text(box, caption, "italic", 13 if height > 200.0 else 12, INK)
		c.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var credit := _text(box, str(_credits.get_value(id, "credit", "")), "regular", 11, INK_DIM)
	credit.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	return true


## "Autumn 1957", or "Winter 1978/79" for a winter (as the season names of the HUD).
static func _season_name(page: Dictionary) -> String:
	var year: int = page["year"]
	if page["season"] == "Winter":
		return "Winter %d/%02d" % [year - 1, year % 100]
	return "%s %d" % [page["season"], year]


## "4 October 1957" from "1957-10-04".
func _dateline(date: String) -> String:
	var parts := date.split("-")
	if parts.size() != 3:
		return date
	return "%d %s %s" % [int(parts[2]), MONTHS[clampi(int(parts[1]) - 1, 0, 11)], parts[0]]


## Side column of a front page with a single story: the previous front pages.
func _earlier(side: VBoxContainer, index: int) -> void:
	_text(side, "EARLIER FRONT PAGES", "bold", 12, ACCENT)
	var archive: Array = api.news_archive()
	var shown := 0
	for i in range(index - 1, -1, -1):
		if shown == 5:
			break
		_archive_entry(side, archive[i], 14)
		shown += 1
	if shown == 0:
		_text(side, "This is the first front page of your term. Each season with world news brings a new one; the Archive keeps them all.", "italic", 14, INK_DIM)


func _archive_entry(parent: Control, entry: Dictionary, font_size: int) -> void:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 0)
	parent.add_child(box)
	var heads: PackedStringArray = entry["headlines"]
	var title := _season_name(entry)
	var b := _paper_button(box, title, open_page.bind(int(entry["index"])))
	b.theme_type_variation = "LinkLikeButton"
	if fonts.has("regular"):
		b.add_theme_font_override("font", fonts["regular"])
	b.add_theme_font_size_override("font_size", 15)
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	for h in heads:
		_text(box, _places(h), "bold", font_size)


## The archive: every front page so far, newest first.
func open_archive() -> void:
	var count: int = api.news_count()
	if count == 0:
		return
	_page = ARCHIVE
	_clear()
	_masthead("Archive", "%d front pages" % count)
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 24)
	grid.add_theme_constant_override("v_separation", 10)
	_body.add_child(grid)
	var archive: Array = api.news_archive()
	for i in range(archive.size() - 1, -1, -1):
		var cell := VBoxContainer.new()
		cell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		grid.add_child(cell)
		_archive_entry(cell, archive[i], 15)
	_toolbar_label.text = "Archive: click a season to read its front page"
	_older.disabled = true
	_newer.disabled = true
	_archive_button.disabled = true
	_window.visible = true
	_scroll.scroll_vertical = 0
