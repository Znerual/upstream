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
## The third, on which the display "2 to 3" had its only test (research, section 27).
const UNSEEN_LAST := "In the winter 2025/26, also never used before, the level was the same on about 58 % of the days of the regions. Level 3 or 4 came on 23.7 % of them, against 25.0 % in the official bulletins, and only 158 of the 529 days at level 4 were found."
## A level 2 or 3 near the limit between them (`avalanche_between`). The figures say which of the two came more often in the bulletins.
const BETWEEN := "2 to 3 stands where the simulation lies close to the limit between the levels 2 and 3 and cannot tell them apart well. In the winter 2025/26 the official bulletins had level 2 on 54 % of these days, level 3 on 32 % and another level on 14 %. The days without this mark can be wrong as well."
const BETWEEN_NAME := "Moderate to considerable danger"
const BETWEEN_KEY := "2 to 3, near the limit"
## A save does not hold the marks.
const NO_MARKS := "This season comes from a saved game, which does not keep the mark 2 to 3. It returns with the next season between November and April."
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
const HIGH_SHARE := "From November 2021 to December 2023 level 4 came too often, on 3.1 % of the days of the regions against 2.5 % in the official bulletins, and most of all in Lower and Upper Austria. In the winter 2024/25 it came about as often as there, on 0.6 % against 0.5 %, and in the winter 2025/26 too rarely, on 1.5 % against 2.8 %."
## The model names the problem and the slope direction, and both are weak against the official bulletins: they stay below the inputs.
const PROBLEM_SKILL := "The problem and the slope direction are uncertain. The problem is among those of the official bulletins on about 69 % of days, and always naming wind slab would reach 83 %; the direction is hardly better than chance."
## Avalanches of the switch `events`: on the day, in the season, days with any. The test behind the note: research, section 31.
const EVENTS := "Simulated avalanches on this day: %d; in the season: %d; days with any: %d"
const EVENTS_NOTE := "Counted are avalanches large enough to enter an official register, at most one a day in each unit of the map, drawn by chance from the snow and the weather. Against two registers that were never used before, 19 winters in South Tyrol and 33 winters in Norway, the simulation found the right days and winters better than the snowfall alone. It cannot tell well which winter becomes a great one: six of the seven greatest winters in South Tyrol and two of the seven in Norway got less than half of the recorded number. They close no line and cause no damage."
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
	if detailed and not map.events.is_empty():
		_avalanches()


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
	# A region between 2 and 3 counts for itself and not as a 2 or a 3, as on the map.
	var near: Array = range(levels.size()).filter(func(r): return map.between(r, map.day))
	var highest: Array = range(levels.size()).filter(func(r): return levels[r] == top and r not in near)
	if highest.is_empty():
		highest = near
		Style.text(_detail, "Regions at 2 to 3, the highest of the day: %d of %d" % [near.size(), levels.size()], "data", true)
	elif near.is_empty():
		Style.text(_detail, "Regions at the highest level of the day, %d: %d of %d" % [top, highest.size(), levels.size()], "data", true)
	else:
		Style.text(_detail, "Regions at the highest level of the day, %d: %d of %d; at 2 to 3: %d" % [top, highest.size(), levels.size(), near.size()], "data", true)
	if not detailed:
		return
	var flow := Parts.actions(_detail)
	var named := 0
	for r in highest:
		if named < NAMED:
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
	var near: bool = map.between(map.region, map.day)
	head.add_child(Badge.new(level, 22.0, near))
	Style.text(head, BETWEEN_NAME if near else why["level_name"], "data")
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


## The avalanches of the day and of the season, for the country or the region.
func _avalanches() -> void:
	var by_day: Array = range(map.events.size()).map(func(d): return map.avalanches(map.region, d))
	var sum: int = by_day.reduce(func(a, b): return a + b, 0)
	Style.text(_detail, EVENTS % [by_day[map.day], sum, by_day.size() - by_day.count(0)], "data", true)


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

## The four levels and "2 to 3"; for a region with its days at each of them in the season.
func _key() -> void:
	var row := Parts.key(_body)
	if map.region >= 0:
		Style.text(row, "Days at", "small")
	var names: PackedStringArray = map.api.avalanche_level_names()
	for l in names.size():
		var box := Parts.entry(row, Badge.new(l + 1, 14.0), names[l])
		if map.region >= 0:
			_days(box, map.season["level_days"][map.region * map.LEVELS + l] - map.marked_days(map.region, l + 1))
		# In its place on the scale.
		if l == 1 and map.has_marks():
			# With the days of a region the row has no room for the words, and the badge says them.
			var near := Parts.entry(row, Badge.new(2, 14.0, true), BETWEEN_KEY if map.region < 0 else "")
			if map.region >= 0:
				_days(near, map.marked_days(map.region, 2) + map.marked_days(map.region, 3))


func _days(box: Control, days: int) -> void:
	Style.text(box, str(days), "data")


func _foot() -> void:
	# What the level does in this game: 1 closures, 2 damages.
	var effect := int(map.api.avalanches_close_lines()) + 2 * int(map.api.avalanches_damage_works())
	Style.text(_body, map.api.avalanche_disclaimer(), "data", true)
	if map.season.get("short_history", false) and Array(map.levels[0]).max() > 0:
		Style.text(_body, SHORT_HISTORY, "small", true)
	if not detailed:
		Style.text(_body, [IN_SHORT, IN_SHORT_RELEASE, IN_SHORT_DAMAGE, IN_SHORT_BOTH][effect], "small", true)
		return
	if map.has_levels():
		Style.text(_body, BETWEEN if map.has_marks() else NO_MARKS, "small", true)
	Style.text(_body, SKILL, "small", true)
	Style.text(_body, UNSEEN, "small", true)
	Style.text(_body, UNSEEN_LATER, "small", true)
	Style.text(_body, UNSEEN_LAST, "small", true)
	Style.text(_body, HIGH_SHARE, "small", true)
	if not map.events.is_empty():
		Style.text(_body, EVENTS_NOTE, "small", true)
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


## A level as a small square with its number, or as two of them side by side for "2 to 3".
class Badge:
	extends Control

	const Map := preload("res://scripts/danger_map.gd")

	var level := 1
	var between := false

	func _init(p_level: int, side: float, p_between := false) -> void:
		level = p_level
		between = p_between
		custom_minimum_size = Vector2(side * (Map.WIDE if between else 1.0), side)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		Map.draw_badge(self, Rect2(Vector2.ONE, size - Vector2(2, 2)), level, Style.font("sans_semibold"), 1.0, between)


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
				if map.between(map.region, d):
					# Up to 2 in the colour of 2, the step to 3 in the colour of 3 and half as high.
					_column(Rect2(x, h * 0.5, w, h * 0.5), Style.DANGER[1])
					_column(Rect2(x, h * 0.375, w, h * 0.125), Style.DANGER[2])
				elif l > 0:
					_column(Rect2(x, h * (1.0 - l / 4.0), w, h * l / 4.0), Style.DANGER[l - 1])
			else:
				var shares: PackedInt32Array = map.shares(d)
				var y := h
				for k in shares.size():
					var part := h * shares[k] / maxf(1.0, map.levels[d].size())
					y -= part
					if part > 0.0:
						_column(Rect2(x, y, w, part), [Style.DANGER[0], Style.DANGER[1], Style.DANGER_BETWEEN, Style.DANGER[2], Style.DANGER[3]][k])
		var font := Style.font("sans")
		for d in days:
			var date: Dictionary = Panel_._date_of(map.season["start"], d)
			if date["day"] == 1:
				draw_line(Vector2(d * w, h), Vector2(d * w, h + 4.0), Style.INK_2, 1.0)
				draw_string(font, Vector2(d * w + 3.0, size.y - 2.0), Language.text(Chart.MONTHS[date["month"] - 1]), HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Style.INK_2)
		draw_rect(Rect2(map.day * w - 1.0, 0.0, w + 2.0, h), Style.INK, false, 2.0)

	func _column(box: Rect2, colour: Color) -> void:
		draw_rect(box, colour)
		if box.size.x > 3.0:
			draw_line(box.position, Vector2(box.position.x, box.end.y), Color(Style.PAPER, 0.7), 1.0)
