extends SceneTree
## Checks of the shared chart (chart.gd) and of every chart the game builds with it. Prints CHARTS OK.
##   godot --headless --path frontend -s res://scripts/chart_checks.gd
##
## - Every `Chart.new(` in the scripts passes the x-axis label, the y-axis label and the unit (a chart
##   created without them fails here; one that enters the tree without them prints CHART FAIL, which
##   frontend/check.sh catches in every run).
## - The charts of the game, built by the functions the panels use (town population, temperature,
##   emissions, preview), have their labels and a y range that shows their data.
## - The scales: round ticks, zero shown when the series crosses or approaches it and not forced
##   for a narrow band, time ticks in years or months, dates in years.

const Chart := preload("res://scripts/chart.gd")
const Views := preload("res://scripts/views.gd")
const ClimatePanel := preload("res://scripts/climate_panel.gd")
const ActionPanels := preload("res://scripts/action_panels.gd")
const Style := preload("res://scripts/style.gd")

var failures := PackedStringArray()


func _init() -> void:
	_check_constructors()
	_check_scales()
	_check_game_charts()
	_check_zoom()
	if failures.is_empty():
		print("CHARTS OK")
		quit(0)
	else:
		printerr("CHARTS FAIL:\n" + "\n".join(failures))
		quit(1)


func _expect(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


## Arguments of the call whose opening parenthesis is at `open` in `text`, split at top-level commas.
func _arguments(text: String, open: int) -> PackedStringArray:
	var out := PackedStringArray()
	var depth := 0
	var in_string := false
	var current := ""
	for i in range(open + 1, text.length()):
		var c := text[i]
		if in_string:
			current += c
			if c == "\"" and text[i - 1] != "\\":
				in_string = false
			continue
		if c == "\"":
			in_string = true
			current += c
		elif c in ["(", "[", "{"]:
			depth += 1
			current += c
		elif c in [")", "]", "}"]:
			if depth == 0:
				if current.strip_edges() != "":
					out.append(current.strip_edges())
				return out
			depth -= 1
			current += c
		elif c == "," and depth == 0:
			out.append(current.strip_edges())
			current = ""
		else:
			current += c
	return out


func _check_constructors() -> void:
	var calls := 0
	for file in DirAccess.get_files_at("res://scripts"):
		if not file.ends_with(".gd") or file == "chart_checks.gd":
			continue
		var text := FileAccess.get_file_as_string("res://scripts".path_join(file))
		var at := text.find("Chart.new(")
		while at >= 0:
			calls += 1
			var args := _arguments(text, at + "Chart.new".length())
			var line := text.substr(0, at).count("\n") + 1
			if args.size() < 3:
				failures.append("%s:%d: Chart.new without the x label, y label and unit" % [file, line])
			else:
				for k in 3:
					if args[k] == "\"\"" or args[k] == "''":
						failures.append("%s:%d: Chart.new with an empty %s" % [file, line, ["x label", "y label", "unit"][k]])
			at = text.find("Chart.new(", at + 1)
	_expect(calls >= 4, "only %d Chart.new calls found in the scripts" % calls)
	# Every chart of the game opens enlarged and zoomable on a click: no script turns that off.
	for file in DirAccess.get_files_at("res://scripts"):
		if not file.ends_with(".gd") or file in ["chart.gd", "chart_checks.gd", "theme_checks.gd"]:
			continue
		var lines := FileAccess.get_file_as_string("res://scripts".path_join(file)).split("\n")
		for i in lines.size():
			if "enlargeable = false" in lines[i] or "zoomable = false" in lines[i]:
				failures.append("%s:%d: a chart that does not enlarge or zoom: %s" % [file, i + 1, lines[i].strip_edges()])
	# Units are typeset on the chart axes (m3 -> m³).
	var units := Chart.new("Year", "Discharge", "m3/s")
	_expect(units.y_title() == "Discharge (m³/s)", "the y-axis title keeps the ASCII unit: %s" % units.y_title())
	var figures: String = Style.units("4975 people, 21336 served, 0.12345 mg, 1234567 m3 +- 3; in 1952 2034 m3, record to 2023, 1990 m")
	_expect(figures == "4,975 people, 21,336 served, 0.12345 mg, 1,234,567 m³ ± 3; in 1952 2,034 m³, record to 2023, 1,990 m", "figures are not grouped or typeset: %s" % figures)
	units.free()
	# Annual series tick whole years also over a short span.
	var years := Chart.time_ticks(2019.0, 2020.0, 400.0, true)
	_expect(years.all(func(t): return t[1].is_valid_int()), "annual ticks with months: %s" % [years])
	# The guard itself: a chart without labels reports them.
	var bare := Chart.new()
	_expect(bare.label_problems().size() == 3, "a chart without labels is not reported: %s" % bare.label_problems())
	bare.free()


func _check_scales() -> void:
	# A narrow band far from zero is not stretched to zero.
	var r := Chart.value_range(8.1, 9.2, 5)
	_expect(not r["zero"] and r["low"] >= 8.0 and r["high"] <= 9.5, "narrow band: %s" % r)
	# A series that comes within its spread of zero starts at zero.
	r = Chart.value_range(2.0, 10.0, 5)
	_expect(r["zero"] and r["low"] == 0.0 and r["high"] >= 10.0, "near zero: %s" % r)
	# A series crossing zero shows it.
	r = Chart.value_range(-0.3, 1.2, 5)
	_expect(r["zero"] and r["low"] <= -0.3 and r["high"] >= 1.2, "crossing zero: %s" % r)
	# Negative values close to zero end at zero.
	r = Chart.value_range(-10.0, -3.0, 5)
	_expect(r["zero"] and r["high"] == 0.0, "negative near zero: %s" % r)
	# Round steps.
	for case in [[0.0, 7.3, 2.0], [0.0, 0.73, 0.2], [100.0, 130.0, 10.0], [0.0, 23.0, 10.0]]:
		r = Chart.value_range(case[0], case[1], 5)
		_expect(is_equal_approx(r["step"], case[2]), "step of %s to %s: %s, expected %s" % [case[0], case[1], r["step"], case[2]])
	_expect(Chart.format_value(2.5, 0.5) == "2.5", "format 2.5")
	_expect(Chart.format_value(0.25, 0.25) == "0.25", "format 0.25")
	_expect(Chart.format_value(25000.0, 5000.0) == "25,000", "format 25,000: %s" % Chart.format_value(25000.0, 5000.0))
	# A logarithmic axis: ticks inside the range, a few of them, whatever the span.
	for case in [[70.0, 295.0], [96.0, 106.0], [3.0, 9000.0]]:
		r = Chart.log_range(case[0], case[1], 6)
		var marks := Chart.tick_values(r)
		_expect(r["low"] < case[0] and r["high"] > case[1] and marks.size() >= 2 and marks.size() <= 6 and marks[0] >= r["low"] and marks[-1] <= r["high"], "logarithmic axis of %s: %s" % [case, r])
	# Time: dates in years, year ticks for decades, month ticks for a season.
	_expect(is_equal_approx(Chart.year_of_date("1951-01-01"), 1951.0), "1 January in years")
	_expect(absf(Chart.year_of_date("1951-07-02") - 1951.5) < 0.003, "2 July in years")
	var ticks := Chart.time_ticks(1950.0, 2100.0, 600.0)
	_expect(ticks.size() >= 4 and ticks.size() <= 9 and ticks[-1][1] == "2100" and int(ticks[0][0]) % 10 == 0, "year ticks: %s" % [ticks])
	ticks = Chart.time_ticks(Chart.year_of_date("1951-03-01"), Chart.year_of_date("1951-05-31"), 400.0)
	_expect(ticks.size() == 3 and ticks[0][1] == "Mar 1951" and ticks[1][1] == "Apr", "month ticks: %s" % [ticks])


func _check_chart(name: String, chart: Control) -> void:
	_expect(chart.label_problems().is_empty(), "%s: %s" % [name, chart.label_problems()])
	_expect(chart.has_data(), "%s: no data" % name)
	chart.size = Vector2(420, chart.custom_minimum_size.y)
	var r: Dictionary = chart.y_range()
	_expect(r["high"] > r["low"], "%s: empty y range %s" % [name, r])
	chart.free()


func _check_game_charts() -> void:
	# Town population: thousands from 10,000 people, the axis not forced to zero for slow growth.
	var years := PackedInt32Array([1951, 1961, 1971, 1981, 1991, 2001, 2011, 2023])
	var people := PackedFloat64Array([21000, 21500, 22300, 22800, 23100, 23900, 24600, 25300])
	var town: Control = Views.population_chart(years, people, 1991)
	_expect(town.y_unit == "thousands", "town population unit: %s" % town.y_unit)
	town.size = Vector2(420, 132)
	_expect(not town.y_range()["zero"], "town population of 21,000 to 25,300 is stretched to zero")
	_check_chart("town population", town)
	var village: Control = Views.population_chart(years, PackedFloat64Array([120, 150, 210, 260, 300, 330, 350, 380]), 1951)
	_expect(village.y_unit == "people", "village population unit: %s" % village.y_unit)
	_check_chart("village population", village)
	var t_years := PackedFloat32Array([1950, 1980, 2000, 2023])
	var temp := PackedFloat32Array([0.3, 0.4, 0.9, 1.3])
	var plume := {"ok": true, "years": PackedFloat32Array([2023, 2050, 2100]), "low": PackedFloat32Array([1.3, 1.7, 2.2]),
		"central": PackedFloat32Array([1.3, 2.0, 2.8]), "high": PackedFloat32Array([1.3, 2.3, 3.5])}
	_check_chart("global temperature", ClimatePanel.temperature_chart(t_years, temp, plume, {}, 2100.0, 2024.0))
	_check_chart("emissions", ClimatePanel.emissions_chart(t_years, PackedFloat32Array([60, 80, 85, 70]), PackedFloat32Array([60, 80, 90, 92])))
	var band := {"p05": 1.0, "p25": 2.0, "p50": 2.5, "p75": 3.0, "p95": 4.0}
	var series := {"label": "Outlet discharge", "unit": "m³/s", "without": [band, band], "with": [band, band]}
	_check_chart("preview", ActionPanels.preview_chart(series, ["Summer 1950", "Autumn 1950"], 112.0, false))


## Enlarge and zoom: the copy keeps labels and series; the zoom stays inside the data, the y range
## follows the values in view, zooming out past the whole range ends the zoom; categories do not zoom.
func _check_zoom() -> void:
	var c := Chart.new("Year", "Discharge", "m3/s", 200.0)
	c.add_line([1950.0, 1960.0, 1970.0, 1980.0], [1.0, 2.0, 50.0, 3.0], Chart.SERIES_MODEL, "Outlet")
	c.size = Vector2(400, 200)
	var full: Vector2 = c.full_x_extent()
	c.zoom_at(1951.0, 0.1)
	var r: Vector2 = c._x_extent()
	_expect(c.zoomed(), "zoom: zoom_at did not zoom")
	_expect(r.x >= full.x - 1e-9 and r.y <= full.y + 1e-9 and absf((r.y - r.x) - 0.1 * (full.y - full.x)) < 1e-6, "zoom: range %s outside the data or of the wrong span" % r)
	_expect(float(c.y_range()["high"]) < 10.0, "zoom: the y range does not follow the values in view (%s)" % c.y_range())
	c.zoom_at(1951.0, 100.0)
	_expect(not c.zoomed(), "zoom: zooming out past the whole range keeps the zoom")
	c.zoom_at(1975.0, 0.5)
	c.reset_zoom()
	_expect(not c.zoomed(), "zoom: reset_zoom keeps the zoom")
	var big = c.copy(400.0)
	_expect(big.y_title() == c.y_title() and big.x_label == c.x_label and big.series.size() == 1, "enlarge: the copy lost labels or series")
	big.free()
	c.free()
	var boxes := Chart.new("Season ahead", "Discharge", "m3/s", 120.0)
	boxes.x_categories = PackedStringArray(["MAM", "JJA"])
	boxes.zoom_at(0.0, 0.5)
	_expect(not boxes.zoomed(), "zoom: a box chart with categories zoomed")
	boxes.free()
