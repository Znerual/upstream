extends RefCounted
## The panel of the map layer "Avalanche danger" (danger_map.gd): the day of the season on a strip, the country in a few lines, or a simulated
## bulletin of one region with its level, where the danger is largest, and the weather behind it. It opens low, so that the country stays in
## sight; "Details" unfolds the weather behind the level, the weak parts of the model and the full notes.
##
## What the panel has to say in every state (docs/modules/avalanche.md, section 0): the levels are simulated and no official bulletin, how often
## they match the official ones, and that they close and damage nothing in the game. The details add that they predict no single avalanche.

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Chart := preload("res://scripts/chart.gd")
const Parts := preload("res://scripts/panel_parts.gd")

const SKILL := "The level matches the official bulletins of past winters on about 56 % of days. It does not predict single avalanches."
## The blind test, beside the figure of the winters that were also used to find the faults of the law.
const UNSEEN := "In a winter that was never used before, January to April 2024, the level was the same on about 55 % of the days of the regions, and only 24 of the 81 days at level 4 were found."
## The second winter that was never used before, and the limit that it showed.
const UNSEEN_LATER := "In the winter 2024/25, also never used before, the level was the same on about 58 % of the days of the regions, and 41 of the 87 days at level 4 were found. Level 3 or 4 came about twice as often as in the official bulletins, on 21.0 % of the days of the regions against 10.7 %. This is a known limit of the simulation."
const NO_EFFECT := "For information only: the level closes no road or railway and causes no damage. Closures and avalanche damage in the game follow rules of their own."
## With the switch `release` of the snow model (off by default) its avalanches close lines; the level itself still does nothing.
const NO_EFFECT_RELEASE := "The level itself closes nothing, but avalanches of the same snow model can close roads and railways below avalanche paths. Avalanche damage in the game follows rules of its own."
const IN_SHORT_RELEASE := "The level itself closes nothing, but avalanches of the same snow model can close lines. It matches the official bulletins on about 56 % of days."
## With the switch `damage` (off by default) avalanches damage works by the level, alone or beside `release`.
const NO_EFFECT_DAMAGE := "The level closes no road or railway; closures in the game follow a rule of their own. From level 3 on, an avalanche after heavy snowfall can damage works."
const IN_SHORT_DAMAGE := "The level closes no line. From level 3 on, avalanches can damage works. The level matches the official bulletins on about 56 % of days."
const NO_EFFECT_BOTH := "Avalanches of the same snow model can close roads and railways below avalanche paths. From level 3 on, an avalanche after heavy snowfall can damage works."
const IN_SHORT_BOTH := "Avalanches of the same snow model can close lines and, from level 3 on, damage works. The level matches the official bulletins on about 56 % of days."
## Both in one line, while the details are folded.
const IN_SHORT := "For information only: the level closes no line and causes no damage. It matches the official bulletins on about 56 % of days."
## Figures of all texts: docs/modules/avalanche.md, "Figures the views may quote"; danger_window_checks.gd holds the texts to that table.
const HIGH_TOO_OFTEN := "Level 4 is still shown too often: on 3.1 % of the days of the regions, against 2.5 % in the official bulletins, and most of all in Lower and Upper Austria. For 4 February 2023 the model gives level 4 to all 6 regions of Lower Austria, the bulletin to 1."
## The model names the problem and the slope direction, and both are weak against the official bulletins: they stay below the inputs.
const PROBLEM_SKILL := "The problem and the slope direction are uncertain. The problem is among those of the official bulletins on about 69 % of days, and always naming wind slab would reach 83 %; the direction is hardly better than chance."
const NO_HISTORY := "This saved game holds no snow history, so the season played has no danger levels. They return with the next season between November and April."
const SHORT_HISTORY := "This saved game held no snow history: the levels of the first two to three weeks of the season are too low."
const NO_LEVELS := "No danger levels in this season. The simulation gives them from November to April."
const LINES := "Roads and railways below avalanche paths: %d"
const FACING := ["north", "east", "south", "west"]
## Regions named for a day of the country.
const NAMED := 6

var map  # danger_map.gd
var detailed := false  # the details are unfolded; stays from region to region
var _body: VBoxContainer
var _date: Label
var _strip: Strip
var _detail: VBoxContainer


func _init(p_map, p_body: VBoxContainer) -> void:
	map = p_map
	_body = p_body


## Everything but the day: after a season, or for another region.
func build() -> void:
	_clear(_body)
	_date = null
	var row := _row(_body, Style.SPACE_2)
	var title := Style.text(row, "Avalanche danger (simulated)" if map.region < 0 else map.regions[map.region]["name"], "title", true)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if map.has_levels():
		Parts.button(row, "‹", func(): map.set_day(map.day - 1)).tooltip_text = "The day before"
		_date = Style.text(row, "", "data")
		_date.custom_minimum_size = Vector2(96, 0)
		_date.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		Parts.button(row, "›", func(): map.set_day(map.day + 1)).tooltip_text = "The day after"
		_strip = Strip.new(map)
		_body.add_child(_strip)
		_key()
		_detail = VBoxContainer.new()
		_detail.add_theme_constant_override("separation", 4)
		_body.add_child(_detail)
	else:
		Style.text(_body, NO_HISTORY if map.without_history() else NO_LEVELS, "body", true)
	_foot()
	_actions()


## The day `map.day`.
func show_day() -> void:
	if _date == null:
		return
	_date.text = date_text(map.season["start"], map.day)
	_strip.queue_redraw()
	_clear(_detail)
	if map.region < 0:
		_country()
	else:
		_bulletin()


func _highest() -> int:
	if map.region < 0:
		return map.highest_day(map.levels)
	var line := PackedByteArray()
	for d in map.levels.size():
		line.append(map.level_of(map.region, d))
	return line.find(Array(line).max())


# ---------------------------------------------------------------------------------------------
# The country
# ---------------------------------------------------------------------------------------------

func _country() -> void:
	var levels: PackedByteArray = map.levels[map.day]
	var top: int = Array(levels).max()
	if top == 0:
		Style.text(_detail, "No danger level on this day. The simulation gives them from November to April.", "body", true)
		return
	Style.text(_detail, "Regions at the highest level of the day, %d: %d of %d" % [top, levels.count(top), levels.size()], "data", true)
	if not detailed:
		return
	var flow := Parts.actions(_detail)
	var named := 0
	for r in levels.size():
		if levels[r] == top and named < NAMED:
			named += 1
			Parts.button(flow, map.regions[r]["name"], func(): map.show_target(str(r))).set_meta("region", r)
	Style.text(_detail, "A click on the map or on a name opens the bulletin of a region.", "small", true)


# ---------------------------------------------------------------------------------------------
# The bulletin of a region
# ---------------------------------------------------------------------------------------------

func _bulletin() -> void:
	var why: Dictionary = map.api.avalanche_why(map.region, map.day)
	if why.is_empty():
		Style.text(_detail, "No danger level on this day. The simulation gives them from November to April.", "body", true)
		return
	var level: int = why["level"]
	var head := _row(_detail, Style.SPACE_2)
	head.add_child(Badge.new(level, 22.0))
	Style.text(head, why["level_name"], "data")
	if level > 1:
		Style.text(head, where_text(why), "body")
	if not detailed:
		return
	var columns := _row(_detail, Style.SPACE_4)
	var left := VBoxContainer.new()
	var right := VBoxContainer.new()
	for c in [left, right]:
		c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		c.add_theme_constant_override("separation", 3)
		columns.add_child(c)
	if level > 1:
		Style.text(left, "Likely problem (simulated): %s" % why["problem_name"], "label", true)
		Style.text(left, "Likely slope direction (simulated): %s" % FACING[why["aspect"]], "label", true)
		Style.text(left, PROBLEM_SKILL, "small", true)
	Style.text(right, "The weather and the snow behind it (simulated)", "kicker")
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", Style.SPACE_3)
	grid.add_theme_constant_override("v_separation", 1)
	right.add_child(grid)
	for line in inputs(why):
		var name := Style.text(grid, line[0], "label")
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		Style.text(grid, line[1], "data").horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT


## The heights at which the danger is largest.
static func where_text(why: Dictionary) -> String:
	if why["to_m"] < 0.0:
		return "Largest above %s" % metres(why["from_m"])
	return "Largest between %s and %s" % [metres(why["from_m"]), metres(why["to_m"])]


static func metres(m: float) -> String:
	return "%s m" % Style.grouped(m)


## What stands behind the level: name and value.
static func inputs(why: Dictionary) -> Array:
	return [
		["New snow of the day, as water", "%.0f mm" % why["snow_1d_mm"]],
		["New snow of three days, as water", "%.0f mm" % why["snow_3d_mm"]],
		["Drifted snow of three days, as water", "%.1f mm" % why["drift_3d_mm"]],
		["Rain on the snow", "%.0f mm" % why["rain_mm"]],
		["Air temperature", "%.0f °C" % why["air_c"]],
		["Wind on the ridges", "%.0f m/s" % why["wind_ms"]],
		["Depth of the snow", "%.1f m" % why["depth_m"]],
		["Liquid water in the snow", "%.1f %%" % why["wet_percent"]],
	]


# ---------------------------------------------------------------------------------------------
# Parts
# ---------------------------------------------------------------------------------------------

## The four levels; for a region with its days at each of them in the season.
func _key() -> void:
	var row := Parts.key(_body)
	var names: PackedStringArray = map.api.avalanche_level_names()
	for l in names.size():
		var box := Parts.entry(row, Badge.new(l + 1, 14.0), names[l])
		if map.region >= 0:
			var days: int = map.season["level_days"][map.region * map.LEVELS + l]
			Style.text(box, "%d day%s" % [days, "" if days == 1 else "s"], "data")


func _foot() -> void:
	# What the level does in this game: 1 closures, 2 damages.
	var effect := int(map.api.avalanches_close_lines()) + 2 * int(map.api.avalanches_damage_works())
	Style.text(_body, map.api.avalanche_disclaimer(), "data", true)
	if map.season.get("short_history", false) and Array(map.levels[0]).max() > 0:
		Style.text(_body, SHORT_HISTORY, "small", true)
	if not detailed:
		Style.text(_body, [IN_SHORT, IN_SHORT_RELEASE, IN_SHORT_DAMAGE, IN_SHORT_BOTH][effect], "small", true)
		return
	Style.text(_body, SKILL, "small", true)
	Style.text(_body, UNSEEN, "small", true)
	Style.text(_body, UNSEEN_LATER, "small", true)
	Style.text(_body, HIGH_TOO_OFTEN, "small", true)
	Style.text(_body, [NO_EFFECT, NO_EFFECT_RELEASE, NO_EFFECT_DAMAGE, NO_EFFECT_BOTH][effect], "small", true)
	if map.region < 0 and not map.links.is_empty():
		Style.text(_body, LINES % map.links.size(), "small", true)


func _actions() -> void:
	var row := Parts.actions(_body)
	if map.has_levels():
		Parts.button(row, "Day with the highest danger", func(): map.set_day(_highest())).name = "Highest"
		if map.region >= 0:
			Parts.button(row, "The whole country", func(): map.select(-1)).name = "Whole"
	Parts.button(row, "Fewer details" if detailed else "Details", func():
		detailed = not detailed
		build()
		show_day()).name = "Details"
	Parts.hide(row, func(): map.set_enabled(false))


func _row(parent: Control, gap: int) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", gap)
	parent.add_child(row)
	return row


static func _clear(box: Control) -> void:
	for child in box.get_children():
		box.remove_child(child)
		child.queue_free()


## "14 Jan 2031": `days` after the date `start` (year-month-day).
static func date_text(start: String, days: int) -> String:
	var d := _date_of(start, days)
	return "%d %s %d" % [d["day"], Chart.MONTHS[d["month"] - 1], d["year"]]


static func _date_of(start: String, days: int) -> Dictionary:
	return Time.get_datetime_dict_from_unix_time(Time.get_unix_time_from_datetime_string(start) + days * 86400)


## A level as a small square with its number.
class Badge:
	extends Control

	const Map := preload("res://scripts/danger_map.gd")

	var level := 1

	func _init(p_level: int, side: float) -> void:
		level = p_level
		custom_minimum_size = Vector2(side, side)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		Map.draw_badge(self, Rect2(Vector2.ONE, size - Vector2(2, 2)), level, Style.font("sans_semibold"))


## The season, a column a day: the level of the region, or for the country the shares of the regions at each level. A click or a drag chooses the
## day.
class Strip:
	extends Control

	const Panel_ := preload("res://scripts/danger_panel.gd")
	const AXIS := 14.0

	var map

	func _init(p_map) -> void:
		map = p_map
		name = "Strip"
		custom_minimum_size = Vector2(0, 44)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tooltip_text = "A click or a drag chooses the day" if map.region >= 0 else "Share of the regions at each level, day by day. A click or a drag chooses the day"

	func _gui_input(event: InputEvent) -> void:
		var pressed: bool = event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.pressed
		if pressed or (event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT):
			map.set_day(int(event.position.x / size.x * map.levels.size()))
			accept_event()

	func _draw() -> void:
		var days: int = map.levels.size()
		var w := size.x / days
		var h := size.y - AXIS
		draw_line(Vector2(0, h), Vector2(size.x, h), Style.INK_2, 1.0)
		for d in days:
			var x := d * w
			if map.region >= 0:
				var l: int = map.level_of(map.region, d)
				if l > 0:
					_column(Rect2(x, h * (1.0 - l / 4.0), w, h * l / 4.0), l)
			else:
				var levels: PackedByteArray = map.levels[d]
				var y := h
				for l in range(1, 5):
					var part := h * levels.count(l) / maxf(1.0, levels.size())
					y -= part
					if part > 0.0:
						_column(Rect2(x, y, w, part), l)
		var font := Style.font("sans")
		for d in days:
			var date: Dictionary = Panel_._date_of(map.season["start"], d)
			if date["day"] == 1:
				draw_line(Vector2(d * w, h), Vector2(d * w, h + 4.0), Style.INK_2, 1.0)
				draw_string(font, Vector2(d * w + 3.0, size.y - 2.0), Language.text(Chart.MONTHS[date["month"] - 1]), HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Style.INK_2)
		draw_rect(Rect2(map.day * w - 1.0, 0.0, w + 2.0, h), Style.INK, false, 2.0)

	func _column(box: Rect2, level: int) -> void:
		draw_rect(box, Style.DANGER[level - 1])
		if box.size.x > 3.0:
			draw_line(box.position, Vector2(box.position.x, box.end.y), Color(Style.PAPER, 0.7), 1.0)
