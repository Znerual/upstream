extends Node
## Weather on the map during the season playback (docs/modules/weather-map.md): after Next season the
## days of the season just simulated play on the map for a few seconds, drawn in ink over every view by
## the terrain shader (`shaders/weather.gdshaderinc`): rain as falling pen hatching, snowfall as ink
## asterisks, clouds as pale washes, strong wind as drifting pen strokes. Storm days (a flash flood, a
## debris flow, the wettest day) slow down and show their hours; flash floods and hazards are marked
## where they happen. A small panel at the top of the map names the day and its weather; Skip goes
## straight to the season summary. The layer is switched on and off in the view list ("Weather of the
## season"), and the last season can be played again from there.
##
## Data: `UpstreamSim.season_weather()` and `season_weather_hours(day)` (sim `weather_api.rs`,
## `weather_map.rs`). The weather is what the player sees from the ground; numbers (the precipitation
## chart) appear only with rain stations, as in the season report.
##
## Environment variables for automated runs:
##   UPSTREAM_WEATHER=0|1      switch the layer off or on (default on; automated runs play nothing)
##   UPSTREAM_WEATHER_DAY=F    screenshots: after the seasons show the last season's weather at day F
##                             (days from its start, a fraction is the time of day)
##   UPSTREAM_WEATHER_TIME=S   screenshots: seconds of pen motion (default 4)

signal finished

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Chart := preload("res://scripts/chart.gd")
const Audio := preload("res://scripts/audio.gd")

## Seconds a day plays, and a storm day hour by hour.
const DAY_SECONDS := 0.1
const SLOW_DAY_SECONDS := 3.2
## Fade of the layer at the start and the end, seconds.
const FADE_SECONDS := 0.6
## How long a marked event stays on the map, seconds.
const EVENT_SECONDS := 2.6
## Station types that measure precipitation (the precipitation chart needs one; hud.gd RAIN_STATIONS).
const RAIN_STATIONS := ["rain_gauge", "weather_station", "weather_radar", "satellite_precipitation"]
const EVENT_NAMES := {
	"flash_flood": "Flash flood",
	"debris_flow": "Debris flow",
	"avalanche": "Avalanche",
	"ice_jam": "Ice jam",
}

var sim
var camera: Camera3D
var terrain_material: ShaderMaterial
var layout
var views
## The layer is drawn during the playback (the view list toggles it).
var enabled := true
var playing := false

var _data := {}
var _starts := PackedFloat64Array()  # playback second at which each day starts
var _durations := PackedFloat64Array()
var _slow := {}  # day -> true
var _hours := {}  # slow day -> Texture2DArray
var _elapsed := 0.0
var _total := 0.0
var _time := 0.0  # seconds of pen motion
var _frozen := false
var _ending := -1.0  # seconds into the fade-out, -1 while playing
var _day := -1
var _cloud_drift := Vector2.ZERO
var _last_position := 0.0
var _triggered := {}  # event index -> playback second it appeared
var _announce := false  # a season just played: `finished` hands over to its summary

var _panel: PanelContainer
var _kicker: Label
var _headline: Label
var _dateline: Label
var _progress: Progress
var _chart: Chart
var _chart_toggle: Button
var _marks: Marks


## Thin ink line of the season: the days played, the storm days as ticks, the events as red dots.
class Progress:
	extends Control

	var fraction := 0.0
	var ticks := PackedFloat32Array()
	var dots := PackedFloat32Array()

	func _init() -> void:
		custom_minimum_size = Vector2(0, 10)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		var y := size.y * 0.5
		draw_line(Vector2(0, y), Vector2(size.x, y), Style.RULE, 1.0, true)
		draw_line(Vector2(0, y), Vector2(size.x * fraction, y), Style.INK, 2.0, true)
		for t in ticks:
			draw_line(Vector2(size.x * t, y - 4), Vector2(size.x * t, y + 4), Style.INK_2, 1.0, true)
		for t in dots:
			draw_circle(Vector2(size.x * t, y), 2.6, Style.ALERT)


## Swatch of the weather key: the mark the map draws for rain, heavy rain, snowfall, cloud or wind.
class KeySwatch:
	extends Control

	var kind := ""

	func _init(p_kind: String) -> void:
		kind = p_kind
		custom_minimum_size = Vector2(26, 14)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		clip_contents = true

	func _draw() -> void:
		var w := size.x
		var h := size.y
		match kind:
			"rain", "heavy":
				draw_rect(Rect2(Vector2.ZERO, size), Color(Style.WEATHER_RAIN, 0.07))
				var x := -h
				while x < w:
					draw_line(Vector2(x + h * 0.36, 1), Vector2(x, h - 1), Style.WEATHER_RAIN, 1.0, true)
					x += 5.0
				if kind == "heavy":
					var y := 1.0
					while y < h + w:
						draw_line(Vector2(0, y), Vector2(w, y - w * 0.55), Color(Style.WEATHER_RAIN, 0.8), 1.0, true)
						y += 6.0
			"snow":
				draw_rect(Rect2(Vector2.ZERO, size), Color(Style.WEATHER_SNOW_WASH, 0.6))
				for c in [Vector2(6, 4), Vector2(15, 10), Vector2(22, 4)]:
					for k in 3:
						var a := float(k) * PI / 3.0 + 0.3
						var d := Vector2(cos(a), sin(a)) * 2.6
						draw_line(c - d, c + d, Style.WEATHER_SNOW, 1.0, true)
			"cloud":
				draw_rect(Rect2(Vector2.ZERO, size), Color(Style.WEATHER_CLOUD, 0.2))
				draw_rect(Rect2(Vector2.ZERO, size), Color(Style.WEATHER_CLOUD, 0.45), false, 1.5)
			"wind":
				var points := PackedVector2Array()
				for i in 9:
					var t := float(i) / 8.0
					points.append(Vector2(3 + t * (w - 6), h * 0.55 - sin(t * PI) * 3.0))
				draw_polyline(points, Style.WEATHER_WIND, 1.2, true)
		draw_rect(Rect2(Vector2.ZERO, size), Style.RULE, false, 1.0)


## Marks of the events on the map: a ring in alert ink around the place and a label, fading out.
class Marks:
	extends Control

	var camera: Camera3D
	var sim
	## [{x, z, alpha, label}]
	var items: Array = []
	var _font: Font

	func _init() -> void:
		set_anchors_preset(Control.PRESET_FULL_RECT)
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		_font = Style.kicker_font()

	func _draw() -> void:
		for item in items:
			var a: float = item["alpha"]
			if a <= 0.01:
				continue
			var x: float = item["x"]
			var z: float = item["z"]
			if not (is_finite(x) and is_finite(z)):
				continue
			var h: float = sim.ground_height(x, z)
			var at := Vector3(x, h if is_finite(h) else 0.0, z)
			if camera.is_position_behind(at):
				continue
			var p := camera.unproject_position(at)
			# A point on the camera plane projects to infinity: no ring for it.
			if not (is_finite(p.x) and is_finite(p.y)):
				continue
			# A ring drawn by hand: the radius wavers a little and the stroke overshoots its start.
			var ring := PackedVector2Array()
			for i in 34:
				var t := float(i) / 30.0 * TAU
				ring.append(p + Vector2(cos(t), sin(t)) * (15.0 + 1.2 * sin(t * 3.0 + x)))
			draw_polyline(ring, Color(Style.ALERT, a), 2.0, true)
			draw_circle(p, 3.0, Color(Style.ALERT, a))
			var text := Language.text(item["label"])
			var extent := _font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 12)
			var box := Rect2(p + Vector2(20, -28), extent + Vector2(10, 6))
			draw_rect(box, Color(Style.PAPER, 0.92 * a))
			draw_rect(box, Color(Style.ALERT, a), false, 1.0)
			draw_string(_font, box.position + Vector2(5, extent.y), text, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Color(Style.INK, a))


func setup(p_sim, p_camera: Camera3D, p_terrain_material: ShaderMaterial, p_layout, p_views) -> void:
	sim = p_sim
	camera = p_camera
	terrain_material = p_terrain_material
	layout = p_layout
	views = p_views
	enabled = OS.get_environment("UPSTREAM_WEATHER") != "0"
	terrain_material.set_shader_parameter("weather_on", false)
	terrain_material.set_shader_parameter("weather_rain_ink", Style.WEATHER_RAIN)
	terrain_material.set_shader_parameter("weather_snow_ink", Style.WEATHER_SNOW)
	terrain_material.set_shader_parameter("weather_snow_wash", Style.WEATHER_SNOW_WASH)
	terrain_material.set_shader_parameter("weather_cloud_wash", Style.WEATHER_CLOUD)
	terrain_material.set_shader_parameter("weather_wind_ink", Style.WEATHER_WIND)
	_build_panel()
	var notes := CanvasLayer.new()
	notes.layer = Style.LAYER_MAP_NOTES
	add_child(notes)
	_marks = Marks.new()
	_marks.camera = camera
	_marks.sim = sim
	notes.add_child(_marks)
	views.add_overlay("Weather of the season",
		"Plays the weather of each season on the map after Next season: rain, snowfall, clouds and strong wind, storms hour by hour, flash floods where they happen. Drawn from the weather of the simulation; the wind direction is drawn from the prevailing winds, not measured.",
		func() -> bool: return enabled, set_enabled, _replay_button)


## Switches the layer on or off (the view list); off stops a playback in progress.
func set_enabled(on: bool) -> void:
	enabled = on
	if not on and playing:
		_finish()


func _replay_button(parent: Control) -> void:
	var replay := Button.new()
	replay.theme_type_variation = "LinkLikeButton"
	replay.text = "Replay"
	replay.tooltip_text = "Play the weather of the last season again."
	replay.focus_mode = Control.FOCUS_NONE
	replay.disabled = not sim.has_report()
	replay.pressed.connect(func():
		if enabled:
			start(false))
	parent.add_child(replay)


## Whether a season played now would be shown: on, interactive (automated runs play nothing).
func wanted() -> bool:
	return enabled and OS.get_environment("UPSTREAM_SEASONS") == "" and OS.get_environment("UPSTREAM_SCREENSHOT") == ""


## Starts the playback of the last season; false when there is nothing to play (then nothing
## changes). `after_season`: a season just played, `finished` follows the playback (Skip or its
## end) so that the summary comes after it; a replay ends without it.
func start(after_season := true) -> bool:
	if not enabled:
		return false
	_stop_silently()
	_announce = after_season
	_data = sim.season_weather()
	if _data.is_empty() or int(_data["days"]) == 0:
		return false
	_upload()
	var days: int = _data["days"]
	_slow.clear()
	for d in _data["slow_days"]:
		_slow[d] = true
	_starts.resize(days)
	_durations.resize(days)
	var t := 0.0
	for d in days:
		_starts[d] = t
		_durations[d] = SLOW_DAY_SECONDS if _slow.has(d) else DAY_SECONDS
		t += _durations[d]
	_total = t
	_hours.clear()
	for d in _slow:
		_hours[d] = _hour_texture(d)
	_elapsed = 0.0
	_ending = -1.0
	_day = -1
	_triggered.clear()
	_cloud_drift = Vector2.ZERO
	_last_position = 0.0
	_frozen = false
	playing = true
	views.clear_focus()
	_fill_panel()
	_panel.visible = true
	terrain_material.set_shader_parameter("weather_on", true)
	set_process(true)
	_apply(0.0)
	return true


## Shows the last season's weather frozen at `day` (days from its start; screenshots).
func freeze(day: float, seconds := 4.0) -> bool:
	if not start(false):
		return false
	_frozen = true
	_time = seconds
	var days: int = _data["days"]
	var d := clampi(int(floor(day)), 0, days - 1)
	_elapsed = _starts[d] + clampf(day - float(d), 0.0, 0.999) * _durations[d]
	_apply(1.0)
	return true


## Ends the playback at once without the summary (a new season starts).
func stop() -> void:
	if playing:
		_stop_silently()


func _stop_silently() -> void:
	playing = false
	Audio.on_weather_end()
	set_process(false)
	terrain_material.set_shader_parameter("weather_on", false)
	if _panel != null:
		_panel.visible = false
	if _marks != null:
		_marks.items = []
		_marks.queue_redraw()


## Ends the playback and hands over to the summary.
func _finish() -> void:
	_stop_silently()
	if _announce:
		_announce = false
		finished.emit()


func _process(delta: float) -> void:
	if not playing:
		return
	if _frozen:
		return
	_time += delta
	if _ending >= 0.0:
		_ending += delta
		_apply(1.0 - clampf(_ending / FADE_SECONDS, 0.0, 1.0))
		if _ending >= FADE_SECONDS:
			_finish()
		return
	_elapsed = minf(_elapsed + delta, _total)
	_apply(clampf(_elapsed / FADE_SECONDS, 0.0, 1.0))
	if _elapsed >= _total:
		_ending = 0.0


## Day index and position (days from the season start) at playback second `t`.
func _position(t: float) -> Vector2:
	var days := _starts.size()
	var d := days - 1
	for i in days:
		if t < _starts[i] + _durations[i]:
			d = i
			break
	var f := clampf((t - _starts[d]) / maxf(_durations[d], 1e-6), 0.0, 1.0)
	return Vector2(d, float(d) + f)


func _apply(strength: float) -> void:
	var pos := _position(_elapsed)
	var day := int(pos.x)
	var at := pos.y
	var days: int = _data["days"]
	var winds: PackedVector2Array = _data["wind_to"]
	var s := clampf(at - 0.5, 0.0, float(days - 1))
	var d0 := int(floor(s))
	var d1 := mini(d0 + 1, days - 1)
	var m := terrain_material
	m.set_shader_parameter("weather_day", at)
	m.set_shader_parameter("weather_wind_a", winds[d0])
	m.set_shader_parameter("weather_wind_b", winds[d1])
	var wind := winds[d0].lerp(winds[d1], smoothstep(0.25, 0.75, s - d0))
	_cloud_drift += wind * float(_data["drift_cells"]) * (at - _last_position)
	_last_position = at
	m.set_shader_parameter("weather_cloud_drift", _cloud_drift)
	m.set_shader_parameter("weather_time", _time)
	m.set_shader_parameter("weather_strength", strength)
	var vp := camera.get_viewport().get_visible_rect().size
	m.set_shader_parameter("weather_px", camera.size / maxf(vp.y, 1.0))
	var hour_mix := 0.0
	var frac := at - float(day)
	if _slow.has(day):
		hour_mix = minf(smoothstep(0.0, 0.08, frac), 1.0 - smoothstep(0.92, 1.0, frac))
		m.set_shader_parameter("weather_hours", _hours[day])
		m.set_shader_parameter("weather_hour", frac * 24.0)
	m.set_shader_parameter("weather_hour_mix", hour_mix)
	if day != _day:
		_day = day
		_show_day(day)
	if _slow.has(day):
		_dateline.text = Style.units("%s, %02d:00 · the storm hour by hour" % [_date_text(day), int(frac * 24.0)])
	_progress.fraction = clampf(_elapsed / maxf(_total, 1e-6), 0.0, 1.0)
	_progress.queue_redraw()
	_update_marks(at)


func _upload() -> void:
	var w: int = _data["width"]
	var h: int = _data["height"]
	var days: int = _data["days"]
	var fields: PackedFloat32Array = _data["fields"]
	var images: Array[Image] = []
	var per_day := w * h * 4
	for d in days:
		var slice := fields.slice(d * per_day, (d + 1) * per_day)
		images.append(Image.create_from_data(w, h, false, Image.FORMAT_RGBAF, slice.to_byte_array()))
	var layers := Texture2DArray.new()
	layers.create_from_images(images)
	var m := terrain_material
	m.set_shader_parameter("weather_days", layers)
	m.set_shader_parameter("weather_day_count", days)
	m.set_shader_parameter("weather_texels", Vector2(w, h))
	m.set_shader_parameter("weather_texel_cells", float(_data["texel_cells"]))
	m.set_shader_parameter("weather_drift_cells", float(_data["drift_cells"]))
	# A placeholder for the hours until a storm day comes.
	m.set_shader_parameter("weather_hours", layers)


func _hour_texture(day: int) -> Texture2DArray:
	var w: int = _data["width"]
	var h: int = _data["height"]
	var values: PackedFloat32Array = sim.season_weather_hours(day)
	var images: Array[Image] = []
	for k in 24:
		var slice := values.slice(k * w * h, (k + 1) * w * h)
		images.append(Image.create_from_data(w, h, false, Image.FORMAT_RF, slice.to_byte_array()))
	var layers := Texture2DArray.new()
	layers.create_from_images(images)
	return layers


# ---------------------------------------------------------------------------------------------
# Panel
# ---------------------------------------------------------------------------------------------

func _build_panel() -> void:
	var made: Array = layout.add_region_panel(false, 420, 0.5)
	_panel = made[0]
	var box: VBoxContainer = made[1]
	box.add_theme_constant_override("separation", 2)
	_kicker = Style.text(box, "", "kicker")
	_headline = Style.text(box, "", "title", true)
	_dateline = Style.text(box, "", "small")
	_progress = Progress.new()
	box.add_child(_progress)
	var key := HFlowContainer.new()
	key.add_theme_constant_override("h_separation", 6)
	key.add_theme_constant_override("v_separation", 2)
	box.add_child(key)
	for entry in [["rain", "rain"], ["heavy", "heavy rain"], ["snow", "snowfall"], ["cloud", "cloud"], ["wind", "strong wind"]]:
		key.add_child(KeySwatch.new(entry[0]))
		Style.text(key, entry[1], "small")
	var bottom := HBoxContainer.new()
	bottom.add_theme_constant_override("separation", Style.SPACE_3)
	box.add_child(bottom)
	_chart_toggle = Button.new()
	_chart_toggle.theme_type_variation = "LinkLikeButton"
	_chart_toggle.focus_mode = Control.FOCUS_NONE
	_chart_toggle.pressed.connect(func():
		_chart.visible = not _chart.visible
		_chart_toggle.text = _chart_toggle_text())
	bottom.add_child(_chart_toggle)
	var skip := Button.new()
	skip.theme_type_variation = "LinkLikeButton"
	skip.text = "Skip to the season report"
	skip.focus_mode = Control.FOCUS_NONE
	skip.tooltip_text = "Ends the weather of the season; the weather layer can be switched off in the view list."
	skip.pressed.connect(_finish)
	bottom.add_child(skip)
	_chart = Chart.new("Date", "Precipitation, mean of the land", "mm per day", 110.0)
	_chart.title = "Rain and snow of the season (rain gauges)"
	_chart.visible = false
	box.add_child(_chart)
	_panel.visible = false


func _chart_toggle_text() -> String:
	return ("▾ " if _chart.visible else "▸ ") + "Rain and snow of the season"


func _rain_measured() -> bool:
	for s in sim.stations():
		if s["type"] in RAIN_STATIONS and not s["failed"]:
			return true
	return false


func _fill_panel() -> void:
	_kicker.text = Style.units("%s %d · the weather of the season" % [_data["season"], _data["year"]]).to_upper()
	var days: int = _data["days"]
	var ticks := PackedFloat32Array()
	for d in _slow:
		ticks.append((_starts[d] + 0.5 * _durations[d]) / _total)
	_progress.ticks = ticks
	var dots := PackedFloat32Array()
	for e in _data["events"]:
		dots.append(_event_second(e) / _total)
	_progress.dots = dots
	# Numbers only with rain gauges, as the season report.
	var measured := _rain_measured()
	_chart_toggle.visible = measured
	_chart.visible = _chart.visible and measured
	_chart_toggle.text = _chart_toggle_text()
	if measured:
		_chart.clear_series()
		var xs := PackedFloat64Array()
		var total := PackedFloat64Array()
		var snow := PackedFloat64Array()
		var rain: PackedFloat32Array = _data["rain"]
		var snowfall: PackedFloat32Array = _data["snow"]
		var dates: PackedStringArray = _data["dates"]
		for d in days:
			xs.append(Chart.year_of_date(dates[0], d + 0.5))
			total.append(rain[d] + snowfall[d])
			snow.append(snowfall[d])
		_chart.add_line(xs, total, Chart.SERIES_MODEL, "Rain and snow", 1.5)
		_chart.add_line(xs, snow, Chart.SERIES_COMPARE, "Of it snow", 1.2)


## Playback second of an event: its hour on a slow day, else the middle of its day.
func _event_second(e: Dictionary) -> float:
	var d: int = e["day"]
	var hour: int = e["hour"]
	var f := (float(hour) + 0.5) / 24.0 if hour >= 0 and _slow.has(d) else 0.5
	return _starts[d] + f * _durations[d]


func _date_text(day: int) -> String:
	var dates: PackedStringArray = _data["dates"]
	var parts := dates[day].split("-")
	if parts.size() != 3:
		return dates[day]
	return "%d %s %s" % [int(parts[2]), Chart.MONTHS[clampi(int(parts[1]) - 1, 0, 11)], parts[0]]


func _show_day(day: int) -> void:
	Audio.on_weather_day(_data, day, _slow.has(day))
	_headline.text = Style.units(headline(day))
	_dateline.text = Style.units(_date_text(day))
	if _chart.visible:
		var dates: PackedStringArray = _data["dates"]
		_chart.markers.clear()
		_chart.add_marker(Chart.year_of_date(dates[0], day + 0.5), "")
		_chart.queue_redraw()


## Words for the weather of a day (the headline of the panel), from the means of the land, the wettest
## unit and the events of the day.
func headline(day: int) -> String:
	for e in _data["events"]:
		if int(e["day"]) == day:
			return EVENT_NAMES.get(e["kind"], "Storm")
	var rain: float = _data["rain"][day]
	var snow: float = _data["snow"][day]
	var wettest: float = _data["max"][day]
	var cloud: float = _data["cloud"][day]
	var wind: float = _data["wind"][day]
	var text := ""
	if wettest >= 40.0:
		text = "Heavy snowfall in places" if snow > rain else "Storm: heavy rain in places"
	elif snow >= 3.0 and snow > rain:
		text = "Snowfall"
	elif rain >= 8.0:
		text = "Rain across the land"
	elif rain + snow >= 1.5:
		text = "Snow showers" if snow > rain else "Showers"
	elif cloud >= 0.75:
		text = "Overcast"
	elif cloud >= 0.4:
		text = "Clouds and sun"
	else:
		text = "Fair weather"
	if wind >= 4.0:
		text = "Dry and windy" if text == "Fair weather" else text + ", windy"
	return text


func _update_marks(at: float) -> void:
	var events: Array = _data["events"]
	var items: Array = []
	for i in events.size():
		var e: Dictionary = events[i]
		var due := _event_second(e)
		if _elapsed + 1e-6 < due:
			continue
		if not _triggered.has(i):
			_triggered[i] = _elapsed if not _frozen else due
			Audio.on_weather_event(e["kind"])
		var age := _elapsed - float(_triggered[i])
		var alpha := 1.0 - smoothstep(EVENT_SECONDS * 0.6, EVENT_SECONDS, age)
		alpha *= smoothstep(0.0, 0.25, age + 0.05)
		if alpha <= 0.01:
			continue
		var unit: int = e["unit"]
		var place: String = views._place_title(unit) if views != null else "Unit %d" % unit
		items.append({"x": e["x"], "z": e["z"], "alpha": alpha,
			"label": Style.units("%s · %s" % [EVENT_NAMES.get(e["kind"], e["kind"]), place]).to_upper()})
	_marks.items = items
	_marks.queue_redraw()
