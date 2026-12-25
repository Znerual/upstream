extends VBoxContainer
## The preview "with and without a work" in the build panel (docs/modules/actions.md, "With and without the work").
##
## `UpstreamActions.start_trial` takes a copy of the campaign and plays the next seasons on threads, once with the work
## finished and once without it, under the same borrowed weather; this node polls `trial_state` and shows a table that
## grows more certain with every further course of the weather. The game goes on being usable meanwhile, and nothing of
## the campaign changes. It names what the result is not: a forecast.

const Style := preload("res://scripts/style.gd")
const Layout := preload("res://scripts/layout.gd")

## Quantity id of the API -> [name, unit, digits after the point, better: 1 more, -1 less, 0 neither,
## view that must be open to see the values themselves ("": always seen), its least level (1 if not named)].
const QUANTITIES := {
	"flood_damage": ["Flood damage", "million EUR", 2, -1, ""],
	"flood_people": ["People hit by floods", "", 0, -1, ""],
	"high_flow": ["Highest flow of the river", "m3/s", 1, -1, ""],
	"low_flow": ["Lowest flow of the river", "m3/s", 2, 1, ""],
	"delivered": ["Water delivered", "% of the demand", 1, 1, ""],
	"missing": ["Missing water", "million m3", 3, -1, ""],
	"illness": ["Illness from the water", "cases", 0, -1, "health", 2],
	"clean_days": ["Tap water within the guidelines", "% of the days", 1, 1, "quality"],
	"safe_water": ["Safe drinking water", "% of the people", 1, 1, ""],
	"nitrate": ["Nitrate in the river", "mg N/l", 2, -1, "nitrate"],
	"phosphorus": ["Phosphorus in the river", "mg/l", 3, -1, "quality"],
	"warmest": ["Warmest river water", "°C", 1, -1, "watertemp"],
	"silt": ["Suspended soil in the river", "mg/l", 1, -1, "sediment"],
	"electricity": ["Electricity of your plants", "GWh", 1, 1, ""],
	"hazard_repair": ["Repairs after natural hazards", "million EUR", 2, -1, ""],
	"fund": ["Water fund at the end", "million EUR", 2, 1, ""],
	"river_status": ["Status class of the river (1 best, 5 worst)", "", 0, -1, "ecology"],
	"lost_output": ["Lost output of the economy", "million EUR", 2, -1, ""],
	"gdp": ["Economic output a year", "million EUR", 1, 1, ""],
}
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
	about = [controller.kind(), controller.params()]
	var err: String = controller.start_trial()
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
		_status.text = "Playing the next seasons with and without the work …"
	if not s["running"]:
		_end()


func _end() -> void:
	_running = false
	_progress.visible = false
	set_process(false)


func _draw_flood(f: Dictionary) -> void:
	_label(_table, "A flood as it comes once in %.0f years (%.1f m3/s) costs %.1f million EUR here without the work and %.1f with it; it hits %.0f people without and %.0f with it." % [
		f["years"], f["flow_m3s"], f["damage_meur"][0], f["damage_meur"][1], f["people"][0], f["people"][1]], 12, Style.INK, true)


func _fill(s: Dictionary) -> void:
	for c in _table.get_children():
		_table.remove_child(c)
		c.queue_free()
	var done := int(s["done"])
	var left := int(s["courses"]) - done
	var from := Layout.season_name(s["season"], s["year"], "%d-12-01" % (s["year"] - 1) if s["season"] == "Winter" else "")
	_status.text = "%d seasons from %s, as if the work were finished." % [s["seasons"], from]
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
	for r in s["rows"]:
		if r["id"] in ECONOMY and not _economy_known(r):
			continue
		# The state of the work always shows its economy, also when next to nothing changes.
		if r["purpose"] or differs(r) or (r["id"] in ECONOMY and r["place"] == "state"):
			hidden = _row(grid, r, s) or hidden
			shown += 1
	grid.visible = shown > 0
	var economy: Dictionary = api.economy_season()
	if not economy.is_empty() and economy["time"] < economy["structure_from"]:
		_label(_table, "What it changes for the economy follows in %d, the year of the tables behind it." % economy["structure_from"], 11, Style.INK_2, true)
	if hidden:
		_label(_table, "Without measurements only the calculated difference is shown.", 11, Style.INK_2, true)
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


## One line of the table; true when its values are not measured and stay hidden.
func _row(grid: GridContainer, r: Dictionary, s: Dictionary) -> bool:
	var q: Array = QUANTITIES[r["id"]]
	var name_box := VBoxContainer.new()
	name_box.add_theme_constant_override("separation", -2)
	name_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_child(name_box)
	var title := _label(name_box, q[0], 12, Style.INK, true)
	title.custom_minimum_size = Vector2(150, 0)
	var where := HBoxContainer.new()
	where.add_theme_constant_override("separation", 6)
	name_box.add_child(where)
	_label(where, _place(r["place"], int(s["state"])), 11, Style.INK_2)
	if q[1] != "":
		_label(where, q[1], 11, Style.INK_2)
	var secret: bool = q[4] != "" and controller.sim.view_info(q[4]).get("level", 0) < (q[5] if q.size() > 5 else 1)
	var without := mean(r["without"])
	var with := mean(r["with"])
	for v in [without, with]:
		_number(grid, "?" if secret else figure(v, q[2]), Style.INK)
	var d := difference(r)
	var color: Color = Style.INK
	if q[3] != 0 and signed(d[0], q[2]) != "0":
		color = Style.INK if d[0] * q[3] > 0.0 else Style.ALERT
	var text := signed(d[0], q[2])
	if signed(d[1], q[2]) != signed(d[2], q[2]):
		text += " (%s … %s)" % [signed(d[1], q[2]), signed(d[2], q[2])]
	_number(grid, text, color)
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
	return signed(most, q[2]) != "0" and most > LEAST_SHARE * absf(mean(r["without"]))


static func figure(v: float, digits: int) -> String:
	if absf(v) >= 1000.0:
		return Style.grouped(v)
	return String.num(v, digits).pad_decimals(digits)


## "+1.2", "-0.4", "0".
static func signed(v: float, digits: int) -> String:
	if absf(v) < 0.5 * pow(10.0, -digits):
		return "0"
	return ("+" if v > 0.0 else "-") + figure(absf(v), digits)
