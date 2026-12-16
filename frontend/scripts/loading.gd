extends CanvasLayer
## Loading screen: the package name and the real progress of the load, which runs on a worker
## thread in Rust (`UpstreamSim.start_load` or `UpstreamActions.start_load`;
## `sim/upstream-godot/src/load_thread.rs`, `load_progress.rs`). The screen polls
## `load_progress()` once per frame and shows the stages (reading the tables, building the basin,
## spin-up cycles, landscape layers), a bar with the overall fraction, the detail of the running
## stage and the seconds of the finished ones; the last stage, drawing the map, runs on the main
## thread after the load (main.gd).
##
## The frame rate is capped while the screen is up, so that drawing it takes no time from the
## load. Screenshots: UPSTREAM_LOADING_SHOTS=DIR saves DIR/loading-<n>-<stage>.png at the start of
## every stage and in the middle of the flood record.

const Style := preload("res://scripts/style.gd")
const BG := Style.PAPER
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const ACCENT := Style.INK
const DONE := Style.INK_2
const TODO := Style.RULE
const LOADING_FPS := 20
const MAP_STAGE := "Drawing the map"

var _bar_fill: ColorRect
var _bar_back: ColorRect
var _percent: Label
var _detail: Label
var _elapsed: Label
var _compute: Label
var _rows: VBoxContainer
var _stage_rows: Array = []  # [dot, label, seconds] per stage
var _fraction := 0.0
var _old_fps := 0
var _shots_dir := ""
var _shot_count := 0
var _shot_keys := {}
var _map_started_ms := 0


## Builds the screen for the package in `dir` titled `title`.
func setup(title: String, dir: String) -> void:
	layer = 100
	_old_fps = Engine.max_fps
	Engine.max_fps = LOADING_FPS
	_shots_dir = OS.get_environment("UPSTREAM_LOADING_SHOTS")
	var back := ColorRect.new()
	back.color = BG
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(back)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(centre)
	var box := VBoxContainer.new()
	box.custom_minimum_size = Vector2(520, 0)
	box.add_theme_constant_override("separation", 6)
	centre.add_child(box)
	Style.text(box, "Upstream", "kicker")
	Style.text(box, title, "display")
	_label(box, _package_line(dir), 13, DIM_TEXT)
	# Where the model computes ("Computing on the CPU", "..., previews on <adapter>"), once chosen.
	_compute = _label(box, "", 13, DIM_TEXT)
	var gap := Control.new()
	gap.custom_minimum_size = Vector2(0, 14)
	box.add_child(gap)
	# The bar: a track with a fill whose width is the fraction.
	_bar_back = ColorRect.new()
	_bar_back.color = TODO
	_bar_back.custom_minimum_size = Vector2(520, 8)
	box.add_child(_bar_back)
	_bar_fill = ColorRect.new()
	_bar_fill.color = ACCENT
	_bar_fill.size = Vector2(0, 8)
	_bar_back.add_child(_bar_fill)
	var line := HBoxContainer.new()
	box.add_child(line)
	_percent = _label(line, "0 %", 13, TEXT)
	_percent.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_elapsed = _label(line, "", 13, DIM_TEXT)
	_detail = _label(box, "Starting", 13, DIM_TEXT)
	_detail.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_detail.custom_minimum_size = Vector2(520, 36)
	_rows = VBoxContainer.new()
	_rows.add_theme_constant_override("separation", 3)
	box.add_child(_rows)


## A line on the package: number of units and days of the record (from `basin.json`).
static func _package_line(dir: String) -> String:
	var path := dir.path_join("basin.json")
	var info = JSON.parse_string(FileAccess.get_file_as_string(path)) if FileAccess.file_exists(path) else null
	if info is Dictionary and info.has("units"):
		return "%d unit catchments, weather %s to %s" % [int(info["units"]), str(info.get("first_date", "?")).left(4), str(info.get("last_date", "?")).left(4)]
	return dir.get_file()


func _label(parent: Control, text: String, font_size: int, color: Color) -> Label:
	# The type roles of the design system (style.gd): headings in the handwriting, text in the sans.
	return Style.label_sized(parent, text, font_size, color)


func _build_rows(labels: PackedStringArray) -> void:
	var all := Array(labels)
	all.append(MAP_STAGE)
	for text in all:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 10)
		_rows.add_child(row)
		var dot := ColorRect.new()
		dot.custom_minimum_size = Vector2(9, 9)
		dot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		dot.color = TODO
		row.add_child(dot)
		var stage_label := _label(row, text, 14, DIM_TEXT)
		stage_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var secs := _label(row, "", 13, DIM_TEXT)
		_stage_rows.append([dot, stage_label, secs])


## Shows one progress dictionary (`load_progress()`).
func show_progress(p: Dictionary) -> void:
	if _stage_rows.is_empty():
		_build_rows(p["labels"])
	var current: int = p["stage_index"]
	var seconds: Dictionary = p["stage_seconds"]
	for i in _stage_rows.size():
		var row: Array = _stage_rows[i]
		var label: Label = row[1]
		var state := "done" if i < current else ("now" if i == current else "todo")
		row[0].color = DONE if state == "done" else (ACCENT if state == "now" else TODO)
		label.add_theme_color_override("font_color", TEXT if state == "now" else (DIM_TEXT if state == "done" else Style.INK_3))
		row[2].text = "%.1f s" % seconds[label.text] if seconds.has(label.text) else ""
	_set_fraction(p["fraction"])
	_detail.text = p["detail"] if p["detail"] != "" else p["label"]
	_compute.text = p.get("compute", "")
	_elapsed.text = "%.0f s" % p["elapsed_s"]


func _set_fraction(f: float) -> void:
	_fraction = maxf(_fraction, clampf(f, 0.0, 1.0))
	var width := maxf(_bar_back.size.x, _bar_back.custom_minimum_size.x)
	_bar_fill.size = Vector2(width * _fraction, _bar_back.custom_minimum_size.y)
	_percent.text = "%d %%" % int(100.0 * _fraction)


## Polls `loader` (an `UpstreamSim` or `UpstreamActions` whose `start_load` has run) every frame
## until its thread has finished, then installs the result with `finish_load`. Returns "" or the
## error (`show_error` puts it on the screen).
func run(loader: Object) -> String:
	while true:
		var p: Dictionary = loader.load_progress()
		show_progress(p)
		await _maybe_shot(p)
		if p["finished"]:
			break
		await get_tree().process_frame
	return loader.finish_load()


## The last stage: the map is built on the main thread (main.gd); the screen shows it and draws
## twice before the work blocks the frame.
func start_map() -> void:
	_map_started_ms = Time.get_ticks_msec()
	if not _stage_rows.is_empty():
		var last: Array = _stage_rows[_stage_rows.size() - 1]
		for i in _stage_rows.size() - 1:
			_stage_rows[i][0].color = DONE
			_stage_rows[i][1].add_theme_color_override("font_color", DIM_TEXT)
		last[0].color = ACCENT
		last[1].add_theme_color_override("font_color", TEXT)
	_detail.text = "terrain, rivers, towns and the panels"
	_set_fraction(1.0)
	await get_tree().process_frame
	await get_tree().process_frame
	await _maybe_shot({"stage": "map", "stage_index": _stage_rows.size() - 1, "fraction": 1.0, "finished": true})


## Milliseconds the map took since `start_map`.
func map_ms() -> int:
	return Time.get_ticks_msec() - _map_started_ms if _map_started_ms > 0 else 0


func show_error(text: String) -> void:
	_detail.text = "The package could not be loaded: " + text
	_detail.add_theme_color_override("font_color", Style.ALERT)


## A save that could not be loaded: why, and the way back to the start screen.
func show_save_error(text: String) -> void:
	_detail.text = "The save could not be loaded: " + text
	_detail.add_theme_color_override("font_color", Style.ALERT)
	var back := Button.new()
	back.text = "Back to the start screen"
	back.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	back.pressed.connect(func():
		Engine.max_fps = _old_fps
		get_tree().reload_current_scene())
	Style.gap(_rows.get_parent(), Style.SPACE_3)
	_rows.get_parent().add_child(back)


## Removes the screen and restores the frame rate.
func close() -> void:
	Engine.max_fps = _old_fps
	queue_free()


## Screenshots of the stages (UPSTREAM_LOADING_SHOTS): the first frame of every stage and the
## flood record once the bar is past half.
func _maybe_shot(p: Dictionary) -> void:
	if _shots_dir == "":
		return
	var key: String = p["stage"]
	if p["stage"] == "floodrecord" and p["fraction"] > 0.5:
		key = "floodrecord-half"
	if _shot_keys.has(key) or p.get("finished", false) and key != "map":
		return
	_shot_keys[key] = true
	await RenderingServer.frame_post_draw
	_shot_count += 1
	var path := _shots_dir.path_join("loading-%d-%s.png" % [_shot_count, key])
	DirAccess.make_dir_recursive_absolute(_shots_dir)
	var image := get_viewport().get_texture().get_image()
	print("loading screenshot %s (%s)" % [path, error_string(image.save_png(path))])
