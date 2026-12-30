extends VBoxContainer
## The preview "with and without a work" in the build panel (docs/modules/actions.md, "With and without the work").
##
## `UpstreamActions.start_trial` takes a copy of the campaign and plays the next seasons on threads, once with the work
## finished and once without it, under the same borrowed weather; this node polls `trial_state` and shows a table that
## grows more certain with every further course of the weather. The game goes on being usable meanwhile, and nothing of
## the campaign changes. It names what the result is not: a forecast.

const Style := preload("res://scripts/style.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const Layout := preload("res://scripts/layout.gd")
const Language := preload("res://scripts/language.gd")

## Under the lost output while the game has transport links: the preview draws its closures from its own seed.
const CHANCE_CLOSES := "Lost output holds roads and railways that chance closes in these courses. It is one possible course, no forecast."
## Quantity id of the API -> [digits after the point, better: 1 more, -1 less, 0 neither].
const QUANTITIES := {
	"flood_damage": [2, -1],
	"flood_people": [0, -1],
	"high_flow": [1, -1],
	"low_flow": [2, 1],
	"delivered": [1, 1],
	"missing": [3, -1],
	"illness": [0, -1],
	"clean_days": [1, 1],
	"safe_water": [1, 1],
	"nitrate": [2, -1],
	"phosphorus": [3, -1],
	"warmest": [1, -1],
	"silt": [1, -1],
	"electricity": [1, 1],
	"hazard_repair": [2, -1],
	"fund": [2, 1],
	"river_status": [0, -1],
	"lost_output": [2, -1],
	"gdp": [1, 1],
}
## Under the output of the country: what the building itself adds to it (docs/research/work-economy.md).
const CAPITAL := "Of this: the work itself as public water capital"
## Rows of the economic model: shown for the years that its data cover, like the Economy window (docs/modules/economy.md, 8a).
const ECONOMY := ["lost_output", "gdp"]
## A difference below this share of the value is not shown for what the work is not built for.
const LEAST_SHARE := 0.001

var controller
var api
## Called for the slower preview of the range of the flow, or not set.
var more := Callable()
## What the preview is about: the kind of work and its parameters.
var about := []
## A law instead of a work: [id, level, choice].
var law := []
var _version := -1
var _running := false
var _progress: ProgressBar
var _table: VBoxContainer
var _status: Label
var _states: Array = []


func _init(p_controller = null) -> void:
	controller = p_controller
	add_theme_constant_override("separation", 3)
	set_process(false)


## Starts the preview of the current tool.
func start() -> void:
	api = controller.api
	_status = _label(self, "", 12, Style.INK_2, true)
	_progress = ProgressBar.new()
	_progress.show_percentage = false
	_progress.custom_minimum_size = Vector2(0, 6)
	add_child(_progress)
	_table = VBoxContainer.new()
	_table.add_theme_constant_override("separation", 3)
	add_child(_table)
	about = law if not law.is_empty() else [controller.kind(), controller.params()]
	if law.is_empty() and controller.tool == "station":
		_progress.visible = false
		_station(controller.station_preview())
		return
	var err: String = controller.start_trial() if law.is_empty() else api.start_law_trial(law[0], law[1], law[2])
	if err != "":
		_progress.visible = false
		_status.text = Style.units("No preview: " + err)
		_status.add_theme_color_override("font_color", Style.ALERT)
		return
	_running = true
	set_process(true)
	_poll()


func running() -> bool:
	return _running


func _process(_delta: float) -> void:
	# The engine switches the processing on when the node is ready, also after a refusal.
	if _running:
		_poll()


func _exit_tree() -> void:
	if _running:
		_running = false
		api.stop_trial()


func _poll() -> void:
	var s: Dictionary = api.trial_state()
	if s.is_empty():
		# The season was played or another campaign loaded.
		_end()
		if _version < 0:
			_status.text = "The season went on before the preview was ready."
		return
	if s["law"] == law.is_empty():
		# There is one preview at a time: a law took the place of a work, or the other way round.
		_end()
		if _version < 0:
			_status.text = "Another preview was started."
		return
	_progress.max_value = s["steps"]
	_progress.value = s["played"]
	if s["error"] != "":
		_status.text = Style.units("No preview: " + s["error"])
		_status.add_theme_color_override("font_color", Style.ALERT)
		_end()
		return
	if s["version"] != _version:
		_version = s["version"]
		if s.has("rows"):
			_fill(s)
	if _version == 0:
		_status.text = "Playing the next seasons with and without the work …" if law.is_empty() else "Playing the next seasons with and without the law …"
	if not s["running"]:
		_end()


## A station changes nothing in the water: what it takes away is uncertainty.
func _station(s: Dictionary) -> void:
	if s["error"] != "":
		_status.text = Style.units("No preview: " + s["error"])
		_status.add_theme_color_override("font_color", Style.ALERT)
		return
	_status.text = "A station changes what you know, not the water. Its uncertainty for the season that ended:"
	var grid := GridContainer.new()
	grid.columns = 4
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 2)
	_table.add_child(grid)
	for title in ["", "Today", "With the station", ""]:
		var l := _label(grid, title, 11, Style.INK_2)
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	var notes := PackedStringArray()
	for r in s["rows"]:
		var name := _capital(Language.text(r["name"]))
		var title := _label(grid, name, 12, Style.INK, true)
		title.custom_minimum_size = Vector2(150, 0)
		title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for v in [r["now"], r["with"]]:
			_number(grid, uncertainty(v, r["unit"]), Style.INK)
		grid.add_child(Control.new())
		if r["why"] != "":
			notes.append("%s: no uncertainty, %s." % [name, r["why"]])
		elif r["now"] >= 0.0 and r["with"] >= r["now"]:
			notes.append("%s: what you know today is already more certain." % name)
		if r["first_values"] > 0:
			notes.append("%s: a first estimate at %d other places." % [name, r["first_values"]])
		if r["better"] > 0:
			notes.append("%s: a more certain estimate at %d other places." % [name, r["better"]])
	for n in notes:
		_label(_table, n, 11, Style.INK_2, true)
	if s["wide"]:
		_label(_table, "The figures are the middle ones of all places.", 11, Style.INK_2, true)
	_label(_table, "Two of three values lie within the uncertainty. It grows without maintenance.", 11, Style.INK_2, true)


static func _capital(t: String) -> String:
	return t.left(1).to_upper() + t.substr(1)


static func uncertainty(v: float, unit: String) -> String:
	if v < 0.0:
		return "not known"
	return "± %s %s" % [figure(v, 0 if unit == "%" and v >= 1.0 else 1), unit]


func _end() -> void:
	_running = false
	_progress.visible = false
	set_process(false)


func _draw_flood(f: Dictionary) -> void:
	_label(_table, "A flood as it comes once in %.0f years (%.1f m3/s) costs %.1f million EUR here without the work and %.1f with it; it hits %.0f people without and %.0f with it." % [
		f["years"], f["flow_m3s"], f["damage_meur"][0], f["damage_meur"][1], f["people"][0], f["people"][1]], 12, Style.INK, true)
	ClassMark.add(_table, "flood_damage")


func _fill(s: Dictionary) -> void:
	for c in _table.get_children():
		_table.remove_child(c)
		c.queue_free()
	var done := int(s["done"])
	var left := int(s["courses"]) - done
	var from := Layout.season_name(s["season"], s["year"], "%d-12-01" % (s["year"] - 1) if s["season"] == "Winter" else "")
	_status.text = ("%d seasons from %s, as if the work were finished." if law.is_empty() else "%d seasons from %s, as if the law were in force and obeyed.") % [s["seasons"], from]
	if done == 1:
		_label(_table, "One possible course of the weather, not a forecast.", 12, Style.INK_2, true)
	else:
		_label(_table, "Mean of %d possible courses of the weather, in brackets the range. Not a forecast." % done, 12, Style.INK_2, true)
	if left > 0 and s["running"]:
		_label(_table, "%d more follow." % left, 12, Style.INK_2, true)
	if s.has("flood"):
		_draw_flood(s["flood"])
	var grid := GridContainer.new()
	grid.columns = 5  # the last one keeps the figures clear of the scroll bar
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 2)
	_table.add_child(grid)
	for title in ["", "Without", "With", "Difference"]:
		var l := _label(grid, title, 11, Style.INK_2)
		if title != "":
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	grid.add_child(Control.new())
	var hidden := false
	var shown := 0
	var output := false
	for r in s["rows"]:
		if r["id"] in ECONOMY and not _economy_known(r):
			continue
		# The state of the work always shows its economy, also when next to nothing changes.
		var output_of_country: bool = r["id"] == "gdp" and r["place"] == "country" and s.has("gdp_parts") and _counts(s["gdp_parts"]["total"])
		if r["purpose"] or differs(r) or output_of_country or (r["id"] in ECONOMY and r["place"] == "state"):
			hidden = _row(grid, r, s) or hidden
			if output_of_country and _counts(s["gdp_parts"]["capital"]):
				_capital_row(grid, r["unit"], s["gdp_parts"]["capital"])
			shown += 1
			output = output or r["id"] == "lost_output"
	grid.visible = shown > 0
	var economy: Dictionary = api.economy_season()
	if not economy.is_empty() and economy["time"] < economy["structure_from"]:
		_label(_table, "What it changes for the economy follows in %d, the year of the tables behind it." % economy["structure_from"], 11, Style.INK_2, true)
	if output and api.economy_transport_on():
		_label(_table, CHANCE_CLOSES, 11, Style.INK_2, true)
	if hidden:
		_label(_table, "Without measurements only the calculated difference is shown.", 11, Style.INK_2, true)
	if not law.is_empty():
		_label(_table, "What is not listed changes hardly or not at all.", 11, Style.INK_2, true)
		return
	_label(_table, "What is not listed changes hardly or not at all. The building cost of %s comes on top, and the work takes %s to build." % [
		controller.meur(s["capex_meur"]), "one season" if int(s["build_seasons"]) == 1 else "%d seasons" % s["build_seasons"]], 11, Style.INK_2, true)
	if more.is_valid():
		var b := Button.new()
		b.text = "Range of the river flow (takes longer)"
		b.theme_type_variation = "LinkLikeButton"
		b.tooltip_text = "24 courses of the weather for the water alone, without the economy. The game stands still meanwhile."
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(more)
		_table.add_child(b)


## The part of the difference in the output that the building itself is worth, by the rule on public water capital.
func _capital_row(grid: GridContainer, unit: String, values: PackedFloat64Array) -> void:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", -2)
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_child(box)
	var title := _label(box, CAPITAL, 12, Style.INK_2, true)
	title.custom_minimum_size = Vector2(150, 0)
	_label(box, unit, 11, Style.INK_2)
	for i in 2:
		grid.add_child(Control.new())
	var sorted := values.duplicate()
	sorted.sort()
	_number(grid, spread([mean(values), sorted[0], sorted[sorted.size() - 1]], QUANTITIES["gdp"][0]), Style.INK_2)
	grid.add_child(Control.new())


## Whether any course shows a difference in the figures of the output.
static func _counts(values: PackedFloat64Array) -> bool:
	for v in values:
		if signed(v, QUANTITIES["gdp"][0]) != "0":
			return true
	return false


## One line of the table; true when its values are not measured and stay hidden.
func _row(grid: GridContainer, r: Dictionary, s: Dictionary) -> bool:
	var q: Array = QUANTITIES[r["id"]]
	var name_box := VBoxContainer.new()
	name_box.add_theme_constant_override("separation", -2)
	name_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_child(name_box)
	var title := _label(name_box, r["name"], 12, Style.INK, true)
	title.custom_minimum_size = Vector2(150, 0)
	var where := HBoxContainer.new()
	where.add_theme_constant_override("separation", 6)
	name_box.add_child(where)
	_label(where, _place(r["place"], int(s["state"])), 11, Style.INK_2)
	if r["unit"] != "":
		_label(where, r["unit"], 11, Style.INK_2)
	if r["id"] == "flood_damage":
		ClassMark.add(name_box, "flood_damage")
	elif r["id"] == "hazard_repair":
		ClassMark.add(name_box, "works_damage")
	var secret: bool = not r["known"]
	var without := mean(r["without"])
	var with := mean(r["with"])
	for v in [without, with]:
		_number(grid, "?" if secret else figure(v, q[0]), Style.INK)
	var d := difference(r)
	var color: Color = Style.INK
	if q[1] != 0 and signed(d[0], q[0]) != "0":
		color = Style.INK if d[0] * q[1] > 0.0 else Style.ALERT
	_number(grid, spread(d, q[0]), color)
	grid.add_child(Control.new())
	return secret


## Losses and states rest on the table of the industries, the output of the country on the quarterly accounts.
func _economy_known(r: Dictionary) -> bool:
	var s: Dictionary = api.economy_season()
	if s.is_empty():
		return false
	return s["time"] >= s["structure_from"] or (r["id"] == "gdp" and r["place"] == "country" and s["cycle"])


func _place(place: String, state: int) -> String:
	if place == "state":
		if _states.is_empty():
			_states = api.economy_places().get("states", [])
		if state >= 0 and state < _states.size():
			return _states[state]["name"]
	return "here" if place == "here" else "whole country"


func _number(grid: GridContainer, text: String, color: Color) -> void:
	var l := _label(grid, text, 12, color)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	l.size_flags_vertical = Control.SIZE_SHRINK_BEGIN


func _label(parent: Node, text: String, size_px: int, color: Color, wrap := false) -> Label:
	return Style.label_sized(parent, Style.units(text), size_px, color, wrap)


static func mean(v: PackedFloat64Array) -> float:
	var sum := 0.0
	for x in v:
		sum += x
	return sum / maxf(1.0, v.size())


## Mean, least and largest difference (with minus without) over the courses of the weather.
static func difference(r: Dictionary) -> Array:
	var each := PackedFloat64Array()
	for k in r["with"].size():
		each.append(r["with"][k] - r["without"][k])
	var sorted := each.duplicate()
	sorted.sort()
	return [mean(each), sorted[0], sorted[sorted.size() - 1]]


## True when the work changes a quantity visibly: in the figures as shown and by more than a trace.
static func differs(r: Dictionary) -> bool:
	var q: Array = QUANTITIES[r["id"]]
	var d := difference(r)
	var most := maxf(absf(d[1]), absf(d[2]))
	return signed(most, q[0]) != "0" and most > LEAST_SHARE * absf(mean(r["without"]))


static func figure(v: float, digits: int) -> String:
	if absf(v) >= 1000.0:
		return Style.grouped(v)
	return String.num(v, digits).pad_decimals(digits)


## Mean of a difference with its range in brackets, from [mean, least, largest].
static func spread(d: Array, digits: int) -> String:
	var text := signed(d[0], digits)
	if signed(d[1], digits) != signed(d[2], digits):
		text += " (%s … %s)" % [signed(d[1], digits), signed(d[2], digits)]
	return text


## "+1.2", "-0.4", "0".
static func signed(v: float, digits: int) -> String:
	if absf(v) < 0.5 * pow(10.0, -digits):
		return "0"
	return ("+" if v > 0.0 else "-") + figure(absf(v), digits)
