extends Control
## Shared chart of the front end: every graph and sparkline of the game is one of these, so all
## look and behave the same (docs/modules/views.md, "Charts"; frontend/README.md).
##
##   var chart := Chart.new("Year", "Population", "thousands")
##   chart.add_line(years, values, Chart.SERIES_BLUE, "Population")
##
## - Axes: the x-axis carries time labels (years at round steps; months for a span of less than a
##   year and a half, or the categories of `x_categories`) and the title `x_label`; the y-axis the
##   quantity and unit, "`y_label` (`y_unit`)", with tick values at round numbers (1, 2, 2.5 or 5
##   times a power of ten). A chart is created with both labels and the unit; one without them is
##   reported as "CHART FAIL" when it enters the tree (frontend/check.sh fails on it).
## - Y range from the data (`value_range`): the axis includes zero when the series crosses it or
##   comes within its own spread of it (the smallest value is at most the difference between the
##   largest and the smallest); otherwise it spans only the data, so changes in a narrow band show,
##   and the foot of the y-axis carries a break mark (two short slanted strokes) and the tooltip says
##   "the axis does not start at zero". `y_include` forces values into the range.
##   `log_y` draws positive values on a logarithmic axis (long series that grow by percentages): equal
##   heights are equal changes in percent, the ticks are 1, 2, 5 times a power of ten or finer.
## - Hover: a vertical guide and a box with the time and the value of every series there; markers
##   (`add_marker`) draw a labelled vertical line; `end_labels` writes the last value of each line at
##   its end. Several named series get a legend row under the title.
## Series: lines (NaN breaks a line), filled bands between a low and a high line, and box marks
## (5-25-50-75-95 percentiles) per category for the previews.
## - Enlarge and zoom: a click on a chart opens a larger copy in an overlay (`open_enlarged`); there
##   the mouse wheel zooms the time axis around the pointer, a drag moves it, and "Reset zoom" (or a
##   double click) shows the whole range again. The y range follows the data in view. Box charts
##   (categories) enlarge without zoom.
## Look (docs/ui-design.md, "Charts"): ink on paper from the tokens of style.gd; numbers in the
## readable sans, the chart title in the handwriting.
##   UPSTREAM_CHART_ENLARGE=TEXT  screenshots: enlarge the first chart whose title or y-axis title
##                                contains TEXT; UPSTREAM_CHART_ZOOM=F zooms it to the last share F
##                                of its time axis

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const TEXT := Style.INK
const DIM := Style.INK_2
const GRID := Style.CHART_GRID
const AXIS := Style.CHART_AXIS
const PLOT_BG := Color.TRANSPARENT
## Series colours (style.gd chart tokens); the old names stay as aliases.
const SERIES_MODEL := Style.SERIES_MODEL
const SERIES_RECORD := Style.SERIES_RECORD
const SERIES_PLAYER := Style.SERIES_PLAYER
const SERIES_COMPARE := Style.SERIES_COMPARE
const SERIES_EXTRA := Style.SERIES_EXTRA
const SERIES_WARM := Style.SERIES_WARM
const SERIES_BLUE := SERIES_MODEL
const SERIES_ORANGE := SERIES_WARM
const SERIES_GREY := SERIES_COMPARE
const SERIES_GREEN := SERIES_EXTRA
const SERIES_RED := Style.ALERT
## Font sizes at the game's UI scale (1440 x 810, no content scaling).
const TICK_FONT := 12
const LABEL_FONT := 12
const TITLE_FONT := 16
## Shortest time span the zoom shows, years (about a week).
const MIN_ZOOM_SPAN := 0.02
const MONTHS := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]

var title := ""
var x_label := ""
var y_label := ""
var y_unit := ""
## Category names of the x-axis (box charts): x positions 0, 1, ... are these categories.
var x_categories := PackedStringArray()
## Fixed x range in years (NAN: from the data).
var x_min := NAN
var x_max := NAN
## Shortest x span in years (a series of one year is shown over this many years).
var min_x_span := 0.0
## Values the y range must include (for example a threshold).
var y_include := PackedFloat64Array()
## Write the last value of each line at its end.
var end_labels := false
## Annual values: the time axis ticks whole years only, also for a short span.
var whole_years := false
## A chart in a stack that shares the x-axis of the chart below: no x tick labels and no x title
## (the labels are still set and checked).
var x_axis_shared := false
## Legend row for two or more named series (off where the panel names the series once for a
## stack of charts).
var show_legend := true
## Logarithmic y-axis; all values are above zero.
var log_y := false
## Fewer y ticks for a short chart.
var max_y_ticks := 5
## {kind: line|band|boxes, name, color, x, y | low, high | boxes, width, dots, offset}
var series: Array[Dictionary] = []
## {x, label, color}
var markers: Array[Dictionary] = []

## A click opens the enlarged copy (off in the overlay itself and where the panel handles clicks).
var enlargeable := true
## Wheel and drag zoom and move the time axis (the enlarged copy).
var zoomable := false

static var _enlarged_once := false

var _view := Vector2(NAN, NAN)  # time range in view while zoomed, NAN: all
var _press := Vector2(-1, -1)
var _press_view := Vector2.ZERO
var _dragged := false
var _hover := Vector2(-1, -1)
var _hover_fraction := -1.0
var _plot := Rect2()
var _x_range := Vector2.ZERO
var _y := {}


func _init(p_x_label := "", p_y_label := "", p_y_unit := "", height := 150.0) -> void:
	# Units as the player reads them (m³, km², °C; `Style.units`).
	x_label = Style.units(p_x_label)
	y_label = Style.units(p_y_label)
	y_unit = Style.units(p_y_unit)
	custom_minimum_size = Vector2(0, height)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	mouse_filter = Control.MOUSE_FILTER_PASS


func _notification(what: int) -> void:
	if what == NOTIFICATION_ENTER_TREE:
		# Screenshots: UPSTREAM_CHART_HOVER=F shows the hover box at the fraction F of every plot.
		var hover := OS.get_environment("UPSTREAM_CHART_HOVER")
		if hover != "":
			hover_at(float(hover))
		var problems := label_problems()
		if not problems.is_empty():
			push_error("CHART FAIL: chart \"%s\": %s" % [title, ", ".join(problems)])
	elif what == NOTIFICATION_MOUSE_EXIT:
		_hover = Vector2(-1, -1)
		_hover_fraction = -1.0
		queue_redraw()


## What is missing for axes that say what they show (empty when nothing is).
func label_problems() -> PackedStringArray:
	var out := PackedStringArray()
	if x_label.strip_edges() == "":
		out.append("no x-axis label")
	if y_label.strip_edges() == "":
		out.append("no y-axis label")
	if y_unit.strip_edges() == "":
		out.append("no y-axis unit")
	return out


## Title of the y-axis: quantity and unit.
func y_title() -> String:
	return "%s (%s)" % [y_label, y_unit] if y_unit != "" else y_label


## A line; NaN values break it. `names` (optional) names the points for the hover box, for example
## the season of each value.
func add_line(x, y, color: Color, name := "", width := 2.0, dots := false, names := PackedStringArray()) -> void:
	series.append({"kind": "line", "x": floats(x), "y": floats(y), "color": color, "name": name, "width": width, "dots": dots, "names": names})
	queue_redraw()


func add_band(x, low, high, color: Color, name := "") -> void:
	series.append({"kind": "band", "x": floats(x), "low": floats(low), "high": floats(high), "color": color, "name": name})
	queue_redraw()


## Box marks per category: `boxes[i]` has p05, p25, p50, p75 and p95; `offset` shifts them sideways
## in pixels (two series side by side).
func add_boxes(boxes: Array, color: Color, name := "", offset := 0.0) -> void:
	series.append({"kind": "boxes", "boxes": boxes, "color": color, "name": name, "offset": offset})
	queue_redraw()


func add_marker(x: float, label: String, color := Style.INK_2) -> void:
	markers.append({"x": x, "label": label, "color": color})
	queue_redraw()


func clear_series() -> void:
	series.clear()
	markers.clear()
	queue_redraw()


## Any array of numbers (packed float32 or float64, Array) as float64 values.
static func floats(values) -> PackedFloat64Array:
	var out := PackedFloat64Array()
	for v in values:
		out.append(float(v))
	return out


# --- scales -------------------------------------------------------------------------------------

## Round step for a span divided into about `count` parts: 1, 2, 2.5 or 5 times a power of ten.
static func nice_step(span: float, count: int) -> float:
	if span <= 0.0 or count < 1:
		return 1.0
	var raw := span / count
	var power := pow(10.0, floor(log(raw) / log(10.0)))
	for f in [1.0, 2.0, 2.5, 5.0, 10.0]:
		if f * power >= raw * 0.999:
			return f * power
	return 10.0 * power


## Y range of data between `low` and `high`: `{low, high, step, zero}`. The range is the data
## with 4 % of air at each end (none at an end that is zero), ticks lie at the multiples of `step`
## inside it (at least three where the range allows, at most about `ticks`); `zero` is true when
## the range includes zero (see the class comment for the rule).
static func value_range(low: float, high: float, ticks := 5) -> Dictionary:
	if low > high:
		return {"low": 0.0, "high": 1.0, "step": 0.25, "zero": true}
	if absf(low) < 1e-9 and absf(high) < 1e-9:
		low = 0.0
		high = 0.0
	if low > 0.0 and low <= high - low:
		low = 0.0
	elif high < 0.0 and -high <= high - low:
		high = 0.0
	if high - low < 1e-9:
		if low == 0.0:
			high = 1.0
		else:
			var pad := absf(low) * 0.1
			low -= pad
			high += pad
	var air := 0.04 * (high - low)
	var lo := low if low == 0.0 else low - air
	var hi := high if high == 0.0 else high + air
	var step := nice_step(hi - lo, maxi(ticks - 1, 1))
	while tick_count(lo, hi, step) < mini(3, ticks):
		step = smaller_step(step)
	return {"low": lo, "high": hi, "step": step, "zero": lo <= 0.0 and hi >= 0.0}


## Y range of a logarithmic axis: as `value_range`, with the values of its ticks as `ticks`. It has no zero to start from, so
## `zero` is true (no break mark).
static func log_range(low: float, high: float, ticks := 5) -> Dictionary:
	if low > high or low <= 0.0:
		low = 1.0
		high = maxf(high, 10.0)
	var air := maxf(0.04 * log(high / low), 0.02)
	var lo := low * exp(-air)
	var hi := high * exp(air)
	var best := PackedFloat64Array()
	for set in [[1.0], [1.0, 3.0], [1.0, 2.0, 5.0], [1.0, 1.5, 2.0, 3.0, 5.0, 7.0], [1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]]:
		var found := PackedFloat64Array()
		for k in range(int(floor(log(lo) / log(10.0))), int(ceil(log(hi) / log(10.0))) + 1):
			for f in set:
				if f * pow(10.0, k) >= lo and f * pow(10.0, k) <= hi:
					found.append(f * pow(10.0, k))
		if found.size() <= ticks or best.is_empty():
			best = found
	if best.size() < 3:
		# A narrow range: evenly spaced ticks, as on a linear axis.
		var step := nice_step(hi - lo, maxi(ticks - 1, 1))
		return {"low": lo, "high": hi, "step": 10.0 * step, "zero": true, "ticks": tick_values({"low": lo, "high": hi, "step": step})}
	return {"low": lo, "high": hi, "step": pow(10.0, floor(log(lo) / log(10.0) + 1e-9)), "zero": true, "ticks": best}


## Number of multiples of `step` from `lo` to `hi`.
static func tick_count(lo: float, hi: float, step: float) -> int:
	return int(floor(hi / step + 1e-9) - ceil(lo / step - 1e-9)) + 1


## The next round step below `step` (5 to 2.5, 2.5 to 2, 2 to 1, 1 to 0.5).
static func smaller_step(step: float) -> float:
	var power := pow(10.0, floor(log(step) / log(10.0) + 1e-9))
	var f := step / power
	if f > 4.0:
		return 2.5 * power
	if f > 2.2:
		return 2.0 * power
	if f > 1.5:
		return power
	return 0.5 * power


## Values of the ticks of a y range.
static func tick_values(r: Dictionary) -> PackedFloat64Array:
	if r.has("ticks"):
		return r["ticks"]
	var out := PackedFloat64Array()
	var step: float = r["step"]
	var k: float = ceil(r["low"] / step - 1e-9)
	while k * step <= r["high"] + step * 1e-9:
		out.append(k * step)
		k += 1.0
	return out


## Text of `v` with as many decimals as the tick step needs.
static func format_value(v: float, step: float) -> String:
	var decimals := 0
	while decimals < 4 and step > 0.0 and absf(step * pow(10.0, decimals) - round(step * pow(10.0, decimals))) > 1e-6 * maxf(1.0, step * pow(10.0, decimals)):
		decimals += 1
	if absf(v) < step * 1e-6:
		v = 0.0
	var text := ("%." + str(decimals) + "f") % v
	if decimals == 0 and absf(v) >= 10000.0:
		var digits := "%d" % int(round(absf(v)))
		var grouped := ""
		while digits.length() > 3:
			grouped = "," + digits.right(3) + grouped
			digits = digits.left(digits.length() - 3)
		text = ("-" if v < 0.0 else "") + digits + grouped
	return text


## Time of a date "YYYY-MM-DD" (or a longer ISO date) in years: the year plus the share of it
## passed at the start of that day.
static func year_of_date(date: String, plus_days := 0.0) -> float:
	var unix := Time.get_unix_time_from_datetime_string(date.substr(0, 10)) + plus_days * 86400.0
	var day: Dictionary = Time.get_datetime_dict_from_unix_time(int(unix))
	var year: int = day["year"]
	var start := Time.get_unix_time_from_datetime_string("%04d-01-01" % year)
	var end := Time.get_unix_time_from_datetime_string("%04d-01-01" % (year + 1))
	return year + (unix - start) / (end - start)


## Inverse of `year_of_date` for labels: "12 Apr 1951" (or "Apr 1951" when `day` is false).
static func date_text(t: float, day := true) -> String:
	var year := int(floor(t))
	var start := Time.get_unix_time_from_datetime_string("%04d-01-01" % year)
	var end := Time.get_unix_time_from_datetime_string("%04d-01-01" % (year + 1))
	var d: Dictionary = Time.get_datetime_dict_from_unix_time(int(start + (t - year) * (end - start) + 0.5))
	if day:
		return "%d %s %d" % [d["day"], MONTHS[d["month"] - 1], d["year"]]
	return "%s %d" % [MONTHS[d["month"] - 1], d["year"]]


## Ticks of a time axis from `t0` to `t1` (years) in `width` pixels: [[t, label], ...]. Years at a
## round step for a span of a year and a half or more, else the first day of the months.
static func time_ticks(t0: float, t1: float, width: float, years_only := false) -> Array:
	var out := []
	if t1 <= t0:
		return out
	var count := maxi(int(width / 64.0), 2)
	if t1 - t0 >= 1.5 or years_only:
		var step := 1
		for s in [1, 2, 5, 10, 20, 25, 50, 100]:
			step = s
			if (t1 - t0) / s <= count:
				break
		var y := int(ceil(t0 / step - 1e-6)) * step
		while y <= t1 + 1e-6:
			out.append([float(y), "%d" % y])
			y += step
		return out
	var months: Array = []
	var year := int(floor(t0))
	while year <= int(floor(t1)):
		for m in 12:
			var t := year_of_date("%04d-%02d-01" % [year, m + 1])
			if t >= t0 - 1e-6 and t <= t1 + 1e-6:
				months.append([t, MONTHS[m] if m != 0 else "Jan %d" % year])
		year += 1
	var every := maxi(int(ceil(float(months.size()) / count)), 1)
	for k in range(0, months.size(), every):
		out.append(months[k])
	if not out.is_empty() and out[0][1].length() == 3:
		out[0] = [out[0][0], "%s %d" % [out[0][1], int(floor(out[0][0] + 1e-6))]]
	return out


# --- data extent --------------------------------------------------------------------------------

func _finite(v: float) -> bool:
	return not is_nan(v) and not is_inf(v)


func _x_extent() -> Vector2:
	if not x_categories.is_empty():
		return Vector2(-0.5, x_categories.size() - 0.5)
	if zoomed():
		return _view
	return full_x_extent()


## The time range of all data (without the zoom).
func full_x_extent() -> Vector2:
	var lo := INF
	var hi := -INF
	for s in series:
		if s.has("x"):
			for t in s["x"]:
				lo = minf(lo, t)
				hi = maxf(hi, t)
	if not is_nan(x_min):
		lo = x_min
	if not is_nan(x_max):
		hi = x_max
	if lo > hi:
		return Vector2(0, 1)
	if hi - lo < maxf(min_x_span, 1e-9):
		hi = lo + maxf(min_x_span, 1.0)
	return Vector2(lo, hi)


func _y_extent() -> Vector2:
	var lo := INF
	var hi := -INF
	var take := func(v: float, l: float, h: float) -> Vector2:
		return Vector2(minf(l, v), maxf(h, v)) if _finite(v) else Vector2(l, h)
	# While zoomed only the values in view (and the nearest point on each side) set the range.
	var window := _view if zoomed() else Vector2(-INF, INF)
	for s in series:
		var keys: Array = []
		match s["kind"]:
			"line":
				keys = ["y"]
			"band":
				keys = ["low", "high"]
		for k in keys:
			var xs: PackedFloat64Array = s["x"]
			var values: PackedFloat64Array = s[k]
			for i in values.size():
				if i < xs.size() and not _near_window(xs, i, window):
					continue
				var r: Vector2 = take.call(values[i], lo, hi)
				lo = r.x
				hi = r.y
		if s["kind"] == "boxes":
			for b in s["boxes"]:
				for k in ["p05", "p95"]:
					var r: Vector2 = take.call(float(b[k]), lo, hi)
					lo = r.x
					hi = r.y
	for v in y_include:
		lo = minf(lo, v)
		hi = maxf(hi, v)
	return Vector2(lo, hi)


## True when point `i` of `xs` lies in `window` or is the neighbour of one that does.
static func _near_window(xs: PackedFloat64Array, i: int, window: Vector2) -> bool:
	if xs[i] >= window.x and xs[i] <= window.y:
		return true
	if i > 0 and xs[i - 1] >= window.x and xs[i - 1] <= window.y:
		return true
	if i + 1 < xs.size() and xs[i + 1] >= window.x and xs[i + 1] <= window.y:
		return true
	# A segment that spans the whole window.
	return i + 1 < xs.size() and xs[i] < window.x and xs[i + 1] > window.y


func has_data() -> bool:
	var e := _y_extent()
	return e.x <= e.y


## The y range the chart shows now (`value_range` of its data), for tests.
func y_range() -> Dictionary:
	var e := _y_extent()
	var ticks := clampi(int((_plot.size.y if _plot.size.y > 0.0 else size.y * 0.6) / 22.0) + 1, 2, max_y_ticks)
	return _range_of(e, ticks)


func _range_of(e: Vector2, ticks: int) -> Dictionary:
	return log_range(e.x, e.y, ticks) if log_y else value_range(e.x, e.y, ticks)


func _px(t: float, v: float) -> Vector2:
	var x := _plot.position.x + _plot.size.x * (t - _x_range.x) / (_x_range.y - _x_range.x)
	var share: float = (v - _y["low"]) / (_y["high"] - _y["low"])
	if log_y:
		share = log(maxf(v, 1e-9) / _y["low"]) / log(_y["high"] / _y["low"])
	var y: float = _plot.end.y - _plot.size.y * share
	return Vector2(x, y)


# --- drawing ------------------------------------------------------------------------------------

func _named() -> Array:
	return series.filter(func(s): return s.get("name", "") != "")


func _draw() -> void:
	# Screenshots: the first visible chart that matches UPSTREAM_CHART_ENLARGE opens enlarged.
	var wanted := OS.get_environment("UPSTREAM_CHART_ENLARGE")
	if wanted != "" and enlargeable and not _enlarged_once and (wanted in title or wanted in y_title()):
		_enlarged_once = true
		_open_for_screenshot.call_deferred()
	var font: Font = Style.font("sans")
	var top := 0.0
	if title != "":
		var hand: Font = Style.font("hand_bold")
		var h := hand.get_multiline_string_size(Language.text(title), HORIZONTAL_ALIGNMENT_LEFT, size.x - 4.0, TITLE_FONT).y
		hand.draw_multiline_string(get_canvas_item(), Vector2(2, TITLE_FONT), Style.units(Language.text(title)), HORIZONTAL_ALIGNMENT_LEFT, size.x - 4.0, TITLE_FONT, -1, TEXT)
		top += h + 2.0
	var named := _named()
	if named.size() >= 2 and show_legend:
		top = _draw_legend(font, named, top)
	# Title of the y-axis above the tick labels.
	top += LABEL_FONT + 2.0
	draw_string(font, Vector2(2, top - 2.0), Language.text(y_title()), HORIZONTAL_ALIGNMENT_LEFT, size.x - 4.0, LABEL_FONT, DIM)
	top += 8.0
	var bottom := 4.0 if x_axis_shared else TICK_FONT + 6.0 + LABEL_FONT + 4.0
	_x_range = _x_extent()
	var e := _y_extent()
	var plot_h := maxf(size.y - top - bottom, 10.0)
	var ticks := clampi(int(plot_h / 22.0) + 1, 2, max_y_ticks)
	_y = _range_of(e, ticks)
	var left := 6.0
	var tick_ys := tick_values(_y)
	for v in tick_ys:
		left = maxf(left, font.get_string_size(Language.text(format_value(v, _y["step"] / (10.0 if log_y else 1.0))), HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT).x + 8.0)
	var right := 8.0
	if end_labels:
		right = 52.0
	_plot = Rect2(Vector2(left, top), Vector2(maxf(size.x - left - right, 20.0), plot_h))
	draw_rect(_plot, PLOT_BG)
	# Y grid and ticks.
	for v in tick_ys:
		var y := _px(_x_range.x, v).y
		var strong: bool = absf(v) < _y["step"] * 1e-6
		draw_line(Vector2(_plot.position.x, y), Vector2(_plot.end.x, y), AXIS if strong else GRID, 1.0)
		draw_string(font, Vector2(2, y + TICK_FONT * 0.35), Language.text(format_value(v, _y["step"] / (10.0 if log_y else 1.0))), HORIZONTAL_ALIGNMENT_RIGHT, left - 6.0, TICK_FONT, DIM)
	draw_line(_plot.position, Vector2(_plot.position.x, _plot.end.y), AXIS, 1.0)
	draw_line(Vector2(_plot.position.x, _plot.end.y), _plot.end, AXIS, 1.0)
	if not _y["zero"]:
		_draw_axis_break()
	_draw_x_axis(font)
	if not has_data():
		draw_string(font, _plot.get_center() - Vector2(40, -4), Language.text("no data yet"), HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT, DIM)
		return
	if enlargeable:
		# A small magnifier mark in the corner says that a click enlarges the chart.
		var c := Vector2(size.x - 9.0, 8.0)
		draw_arc(c, 4.0, 0.0, TAU, 16, Style.INK_3, 1.2, true)
		draw_line(c + Vector2(3.0, 3.0), c + Vector2(6.5, 6.5), Style.INK_3, 1.5, true)
	for s in series:
		match s["kind"]:
			"band":
				_draw_band(s)
	for s in series:
		match s["kind"]:
			"line":
				_draw_line(s)
			"boxes":
				_draw_boxes(s)
	var written: Array[Rect2] = []
	for m in markers:
		_draw_marker(font, m, written)
	if end_labels:
		_draw_end_labels(font)
	if _hover_fraction >= 0.0:
		_hover = Vector2(_plot.position.x + _plot.size.x * _hover_fraction, _plot.get_center().y)
	if _plot.has_point(_hover):
		_draw_hover(font)


func _draw_legend(font: Font, named: Array, top: float) -> float:
	var x := 2.0
	var y := top + TICK_FONT
	for s in named:
		var name := Language.text(s["name"])
		var w := font.get_string_size(name, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT).x
		if x + 22.0 + w > size.x and x > 2.0:
			x = 2.0
			y += TICK_FONT + 4.0
		var c: Color = s["color"]
		if s["kind"] == "band":
			draw_rect(Rect2(x, y - 8.0, 16.0, 8.0), Color(c, 0.35))
		elif s["kind"] == "boxes":
			draw_rect(Rect2(x + 4.0, y - 10.0, 8.0, 10.0), Color(c, 0.7))
		else:
			draw_line(Vector2(x, y - 4.0), Vector2(x + 16.0, y - 4.0), c, 2.0)
		draw_string(font, Vector2(x + 20.0, y), name, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT, TEXT)
		x += 20.0 + w + 14.0
	return y + 4.0


## Two slanted strokes across the foot of the y-axis: the axis does not start at zero.
func _draw_axis_break() -> void:
	var p := Vector2(_plot.position.x, _plot.end.y - 7.0)
	draw_line(p + Vector2(-5, 3), p + Vector2(5, -1), Style.PAPER, 5.0)
	draw_line(p + Vector2(-5, 1), p + Vector2(5, -3), AXIS, 1.2)
	draw_line(p + Vector2(-5, 5), p + Vector2(5, 1), AXIS, 1.2)


func _draw_x_axis(font: Font) -> void:
	var ticks: Array = []
	if not x_categories.is_empty():
		var every := maxi(int(ceil(x_categories.size() * 70.0 / maxf(_plot.size.x, 1.0))), 1)
		for i in range(0, x_categories.size(), every):
			ticks.append([float(i), x_categories[i]])
	else:
		ticks = time_ticks(_x_range.x, _x_range.y, _plot.size.x, whole_years)
	for t in ticks:
		var x := _px(t[0], _y["low"]).x
		draw_line(Vector2(x, _plot.end.y), Vector2(x, _plot.end.y + 3.0), AXIS, 1.0)
		if x_categories.is_empty():
			draw_line(Vector2(x, _plot.position.y), Vector2(x, _plot.end.y), GRID, 1.0)
		if x_axis_shared:
			continue
		var tick := Language.text(t[1])
		var w := font.get_string_size(tick, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT).x
		var px := clampf(x - w / 2.0, 0.0, size.x - w)
		draw_string(font, Vector2(px, _plot.end.y + TICK_FONT + 3.0), tick, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT, DIM)
	if not x_axis_shared:
		var name := Language.text(x_label)
		var w := font.get_string_size(name, HORIZONTAL_ALIGNMENT_LEFT, -1, LABEL_FONT).x
		draw_string(font, Vector2(_plot.get_center().x - w / 2.0, size.y - 3.0), name, HORIZONTAL_ALIGNMENT_LEFT, -1, LABEL_FONT, DIM)


func _clamped(p: Vector2) -> Vector2:
	return Vector2(p.x, clampf(p.y, _plot.position.y - 2.0, _plot.end.y + 2.0))


func _draw_line(s: Dictionary) -> void:
	var xs: PackedFloat64Array = s["x"]
	var ys: PackedFloat64Array = s["y"]
	var run := PackedVector2Array()
	var single := []
	for i in mini(xs.size(), ys.size()):
		if not _finite(ys[i]):
			if run.size() == 1:
				single.append(run[0])
			if run.size() >= 2:
				_polyline_in_plot(run, s["color"], s["width"])
			run = PackedVector2Array()
			continue
		run.append(_clamped(_px(xs[i], ys[i])))
	if run.size() == 1:
		single.append(run[0])
	if run.size() >= 2:
		_polyline_in_plot(run, s["color"], s["width"])
	for p in single:
		if _in_plot_x(p.x):
			draw_circle(p, 2.5, s["color"])
	if s["dots"]:
		for i in mini(xs.size(), ys.size()):
			if _finite(ys[i]):
				var p := _px(xs[i], ys[i])
				if _in_plot_x(p.x):
					draw_circle(p, 2.5, s["color"])


func _in_plot_x(x: float) -> bool:
	return x >= _plot.position.x - 0.5 and x <= _plot.end.x + 0.5


## A polyline cut to the width of the plot (the parts outside it while zoomed are not drawn).
func _polyline_in_plot(points: PackedVector2Array, color: Color, width: float) -> void:
	var x0 := _plot.position.x
	var x1 := _plot.end.x
	var piece := PackedVector2Array()
	for i in points.size() - 1:
		var a := points[i]
		var b := points[i + 1]
		if (a.x < x0 and b.x < x0) or (a.x > x1 and b.x > x1):
			if piece.size() >= 2:
				draw_polyline(piece, color, width, true)
			piece = PackedVector2Array()
			continue
		var ca := a
		var cb := b
		if absf(b.x - a.x) > 1e-6:
			if ca.x < x0:
				ca = a.lerp(b, (x0 - a.x) / (b.x - a.x))
			elif ca.x > x1:
				ca = a.lerp(b, (x1 - a.x) / (b.x - a.x))
			if cb.x > x1:
				cb = a.lerp(b, (x1 - a.x) / (b.x - a.x))
			elif cb.x < x0:
				cb = a.lerp(b, (x0 - a.x) / (b.x - a.x))
		if piece.is_empty() or not piece[piece.size() - 1].is_equal_approx(ca):
			if piece.size() >= 2:
				draw_polyline(piece, color, width, true)
			piece = PackedVector2Array([ca])
		piece.append(cb)
	if piece.size() >= 2:
		draw_polyline(piece, color, width, true)


func _draw_band(s: Dictionary) -> void:
	# Quads between neighbouring points (no polygon triangulation, which fails where the band is
	# zero wide).
	var xs: PackedFloat64Array = s["x"]
	var c := Color(s["color"], 0.25)
	var colors := PackedColorArray([c, c, c, c])
	for i in xs.size() - 1:
		if zoomed() and (xs[i + 1] < _x_range.x or xs[i] > _x_range.y):
			continue
		var quad := PackedVector2Array([
			_clamped(_px(xs[i], s["high"][i])), _clamped(_px(xs[i + 1], s["high"][i + 1])),
			_clamped(_px(xs[i + 1], s["low"][i + 1])), _clamped(_px(xs[i], s["low"][i]))])
		draw_primitive(quad, colors, PackedVector2Array())


func _draw_boxes(s: Dictionary) -> void:
	var c: Color = s["color"]
	var boxes: Array = s["boxes"]
	for i in boxes.size():
		var b: Dictionary = boxes[i]
		var x := _px(float(i), 0.0).x + float(s["offset"])
		draw_line(Vector2(x, _px(0, b["p05"]).y), Vector2(x, _px(0, b["p95"]).y), Color(c, 0.7), 1.5)
		var top := _px(0, b["p75"]).y
		var bottom := _px(0, b["p25"]).y
		draw_rect(Rect2(x - 4.0, top, 8.0, maxf(bottom - top, 1.0)), Color(c, 0.55))
		draw_circle(Vector2(x, _px(0, b["p50"]).y), 2.5, c)


## `written` holds the places of the labels drawn so far: a label that would cover one stands a line lower.
func _draw_marker(font: Font, m: Dictionary, written: Array[Rect2]) -> void:
	if zoomed() and (m["x"] < _x_range.x or m["x"] > _x_range.y):
		return
	var t: float = clampf(m["x"], _x_range.x, _x_range.y)
	var x := _px(t, 0.0).x
	draw_line(Vector2(x, _plot.position.y), Vector2(x, _plot.end.y), Color(m["color"], 0.8), 1.5)
	if m["label"] != "":
		var name := Language.text(m["label"])
		var w := font.get_string_size(name, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT).x
		var px := x + 4.0 if x + 4.0 + w <= _plot.end.x else x - 4.0 - w
		var place := Rect2(px, _plot.position.y, w, TICK_FONT + 2.0)
		while written.any(func(r): return r.intersects(place)):
			place.position.y += place.size.y
		written.append(place)
		draw_string(font, Vector2(px, place.position.y + TICK_FONT), name, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT, m["color"])


func _draw_end_labels(font: Font) -> void:
	# The last value of every line, moved apart where they would overlap (a label a line apart).
	var labels := []
	for s in series:
		if s["kind"] != "line":
			continue
		var ys: PackedFloat64Array = s["y"]
		for i in range(ys.size() - 1, -1, -1):
			if _finite(ys[i]):
				var p := _clamped(_px(s["x"][i], ys[i]))
				labels.append([p.y, format_value(ys[i], _y["step"] / 10.0), s["color"]])
				break
	labels.sort_custom(func(a, b): return a[0] < b[0])
	var gap := TICK_FONT + 1.0
	# Lines that end on the same value (with and without a policy that has not acted yet) share
	# one label instead of printing the figure twice.
	var unique := []
	for l in labels:
		if not unique.is_empty() and unique[-1][1] == l[1] and absf(unique[-1][0] - l[0]) < gap:
			continue
		unique.append(l)
	labels = unique
	for k in range(1, labels.size()):
		labels[k][0] = maxf(labels[k][0], labels[k - 1][0] + gap)
	# Pushed past the foot of the plot: shift the stack up again.
	var over: float = (labels[-1][0] - _plot.end.y) if not labels.is_empty() else 0.0
	if over > 0.0:
		for k in labels.size():
			labels[k][0] -= over
	for l in labels:
		draw_string(font, Vector2(_plot.end.x + 4.0, l[0] + TICK_FONT * 0.35), Language.text(l[1]), HORIZONTAL_ALIGNMENT_LEFT, 48.0, TICK_FONT, TEXT)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_hover = event.position
		_hover_fraction = -1.0
		if _press.x >= 0.0 and event.position.distance_to(_press) > 4.0:
			_dragged = true
		if _dragged and zoomable and zoomed():
			pan_by(event.position.x - _press.x)
		queue_redraw()
		return
	if not event is InputEventMouseButton:
		return
	var b := event as InputEventMouseButton
	if zoomable and b.pressed and (b.button_index == MOUSE_BUTTON_WHEEL_UP or b.button_index == MOUSE_BUTTON_WHEEL_DOWN):
		zoom_at(_t_at(b.position.x), 0.8 if b.button_index == MOUSE_BUTTON_WHEEL_UP else 1.25)
		accept_event()
		return
	if b.button_index != MOUSE_BUTTON_LEFT:
		return
	if b.pressed:
		if b.double_click and zoomable:
			reset_zoom()
			accept_event()
			return
		_press = b.position
		_press_view = _x_extent()
		_dragged = false
		accept_event()
	else:
		if not _dragged and enlargeable and _press.x >= 0.0:
			open_enlarged()
		_press = Vector2(-1, -1)
		_dragged = false
		accept_event()


# --- zoom -----------------------------------------------------------------------------------------

func zoomed() -> bool:
	return not is_nan(_view.x)


## Time at the screen x of the plot.
func _t_at(x: float) -> float:
	var r := _x_extent()
	if _plot.size.x <= 0.0:
		return (r.x + r.y) / 2.0
	return r.x + (x - _plot.position.x) / _plot.size.x * (r.y - r.x)


## Zooms the time axis by `factor` (below 1 zooms in) around the time `t`; the range stays inside
## the data and never below MIN_ZOOM_SPAN; zooming out to the whole range ends the zoom.
func zoom_at(t: float, factor: float) -> void:
	if not x_categories.is_empty():
		return
	var full := full_x_extent()
	var r := _x_extent()
	var span := clampf((r.y - r.x) * factor, MIN_ZOOM_SPAN, full.y - full.x)
	if span >= (full.y - full.x) * 0.999:
		reset_zoom()
		return
	var share := (t - r.x) / maxf(r.y - r.x, 1e-9)
	var lo := clampf(t - share * span, full.x, full.y - span)
	_view = Vector2(lo, lo + span)
	queue_redraw()


## Moves the zoomed time axis by `dx` pixels of a drag since the press.
func pan_by(dx: float) -> void:
	var full := full_x_extent()
	var span := _press_view.y - _press_view.x
	var dt := -dx / maxf(_plot.size.x, 1.0) * span
	var lo := clampf(_press_view.x + dt, full.x, full.y - span)
	_view = Vector2(lo, lo + span)
	queue_redraw()


func reset_zoom() -> void:
	_view = Vector2(NAN, NAN)
	queue_redraw()


# --- enlarge ------------------------------------------------------------------------------------

## A copy of this chart (labels, scales, series, markers) at `height` pixels.
func copy(height: float) -> Control:
	var c = get_script().new(x_label, y_label, y_unit, height)
	c.title = title
	c.x_categories = x_categories
	c.x_min = x_min
	c.x_max = x_max
	c.min_x_span = min_x_span
	c.y_include = y_include
	c.end_labels = end_labels
	c.log_y = log_y
	c.whole_years = whole_years
	c.show_legend = true
	c.max_y_ticks = 9
	for s in series:
		c.series.append(s.duplicate(true))
	for m in markers:
		c.markers.append(m.duplicate())
	return c


## Opens the enlarged copy in an overlay above everything (Close, Escape or a click beside it
## closes it).
func open_enlarged() -> void:
	if not is_inside_tree():
		return
	enlarge(copy(400.0), title if title != "" else y_title(), get_tree())


## Shows `big` (a chart not in the tree) in the overlay: zoomable unless it has categories.
static func enlarge(big: Control, heading: String, tree: SceneTree) -> void:
	big.enlargeable = false
	big.zoomable = big.x_categories.is_empty()
	big.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var overlay := Overlay.new()
	tree.root.add_child(overlay)
	overlay.show_chart(big, heading)


func _open_for_screenshot() -> void:
	open_enlarged()
	var share := float(OS.get_environment("UPSTREAM_CHART_ZOOM")) if OS.get_environment("UPSTREAM_CHART_ZOOM") != "" else 0.0
	if share > 0.0 and share < 1.0 and Overlay.last != null and Overlay.last.chart != null:
		var big = Overlay.last.chart
		var full: Vector2 = big.full_x_extent()
		big._view = Vector2(full.y - (full.y - full.x) * share, full.y)


## The overlay of an enlarged chart: a paper scrim and a window with the title, Reset zoom, Close,
## a line on how to zoom, and the chart.
class Overlay:
	extends CanvasLayer

	static var last: Overlay
	var chart: Control

	func show_chart(big: Control, heading: String) -> void:
		last = self
		layer = Style.LAYER_CHARTS
		chart = big
		var scrim := ColorRect.new()
		scrim.color = Color(Style.MAP_PAPER, 0.8)
		scrim.set_anchors_preset(Control.PRESET_FULL_RECT)
		scrim.gui_input.connect(func(e: InputEvent):
			if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
				close())
		add_child(scrim)
		var panel := PanelContainer.new()
		panel.theme_type_variation = "WindowPanel"
		panel.set_anchors_preset(Control.PRESET_FULL_RECT)
		panel.anchor_left = 0.1
		panel.anchor_right = 0.9
		panel.anchor_top = 0.1
		panel.anchor_bottom = 0.9
		add_child(panel)
		var box := VBoxContainer.new()
		box.add_theme_constant_override("separation", Style.SPACE_2)
		panel.add_child(box)
		var head := HBoxContainer.new()
		head.add_theme_constant_override("separation", Style.SPACE_2)
		box.add_child(head)
		var t := Style.text(head, heading, "headline", true)
		t.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		if big.zoomable:
			var reset := Button.new()
			reset.text = "Reset zoom"
			reset.pressed.connect(func(): big.reset_zoom())
			head.add_child(reset)
		var close_button := Button.new()
		close_button.text = "Close"
		close_button.pressed.connect(close)
		head.add_child(close_button)
		if big.zoomable:
			Style.text(box, "Mouse wheel: zoom the time axis around the pointer. Drag: move along it. Double click or Reset zoom: the whole range.", "small", true)
		Style.rule(box, Style.HAIRLINE, Style.INK)
		box.add_child(big)

	func close() -> void:
		if last == self:
			last = null
		queue_free()

	func _unhandled_key_input(event: InputEvent) -> void:
		if event is InputEventKey and event.pressed and event.keycode == KEY_ESCAPE:
			close()
			get_viewport().set_input_as_handled()


## Text of the x position `t` for the hover box.
func x_text(t: float) -> String:
	if not x_categories.is_empty():
		return x_categories[clampi(int(round(t)), 0, x_categories.size() - 1)]
	if absf(t - round(t)) < 1e-6 or _x_range.y - _x_range.x > 20.0:
		return "%d" % int(round(t))
	return date_text(t, _x_range.y - _x_range.x < 1.5)


func _draw_hover(font: Font) -> void:
	var t := _x_range.x + (_hover.x - _plot.position.x) / _plot.size.x * (_x_range.y - _x_range.x)
	var rows := PackedStringArray()
	var at := t
	var head := ""
	if not x_categories.is_empty():
		at = clampf(round(t), 0.0, x_categories.size() - 1.0)
	for s in series:
		var name: String = s.get("name", "")
		match s["kind"]:
			"line":
				var k := _nearest(s["x"], t)
				if k < 0:
					continue
				at = s["x"][k]
				if head == "" and k < s["names"].size():
					head = s["names"][k]
				var v: float = s["y"][k]
				rows.append("%s%s %s" % [name + ": " if name != "" else "", "not measured" if not _finite(v) else format_value(v, _y["step"] / 10.0), y_unit if _finite(v) else ""])
			"band":
				var k := _nearest(s["x"], t)
				if k >= 0:
					rows.append("%s%s to %s %s" % [name + ": " if name != "" else "", format_value(s["low"][k], _y["step"] / 10.0), format_value(s["high"][k], _y["step"] / 10.0), y_unit])
			"boxes":
				var i := int(at)
				if i < s["boxes"].size():
					var b: Dictionary = s["boxes"][i]
					rows.append("%s%s (%s to %s) %s" % [name + ": " if name != "" else "", format_value(b["p50"], _y["step"] / 10.0), format_value(b["p05"], _y["step"] / 10.0), format_value(b["p95"], _y["step"] / 10.0), y_unit])
	if not _y["zero"]:
		rows.append("The axis does not start at zero.")
	var x := _px(at, 0.0).x
	draw_line(Vector2(x, _plot.position.y), Vector2(x, _plot.end.y), Color(Style.INK, 0.45), 1.0)
	if head == "":
		head = x_text(at)
	head = Language.text(head)
	rows = PackedStringArray(Language.texts(rows))
	var w := font.get_string_size(head, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT).x
	for r in rows:
		w = maxf(w, font.get_string_size(r, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT).x)
	var h := (rows.size() + 1) * (TICK_FONT + 3.0) + 6.0
	var box := Rect2(Vector2(x + 8.0, _plot.position.y + 2.0), Vector2(w + 12.0, h))
	if box.end.x > size.x:
		box.position.x = x - 8.0 - box.size.x
	box.position.x = maxf(box.position.x, 0.0)
	draw_rect(box, Color(Style.PAPER, 0.96))
	draw_rect(box, Style.INK_2, false, 1.0)
	var y := box.position.y + TICK_FONT + 3.0
	draw_string(font, Vector2(box.position.x + 6.0, y), head, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT, TEXT)
	for r in rows:
		y += TICK_FONT + 3.0
		draw_string(font, Vector2(box.position.x + 6.0, y), r, HORIZONTAL_ALIGNMENT_LEFT, -1, TICK_FONT, DIM)


func _nearest(xs: PackedFloat64Array, t: float) -> int:
	var best := -1
	var d := INF
	for i in xs.size():
		if absf(xs[i] - t) < d:
			d = absf(xs[i] - t)
			best = i
	return best


## Development: shows the hover box at the fraction `f` (0 to 1) of the plot width
## (UPSTREAM_CHART_HOVER screenshots).
func hover_at(f: float) -> void:
	_hover_fraction = clampf(f, 0.0, 1.0)
	queue_redraw()
