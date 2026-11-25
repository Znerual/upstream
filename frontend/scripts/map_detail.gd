extends CanvasLayer
## Map detail: the choice between packages of the same map at different unit sizes (the country at
## 10 km and at 5 km units, docs/modules/country.md, "Unit size"). The finer package draws and
## simulates four times the units and needs about four times the memory; the coarser one is for
## weaker machines.
##
## Variants of a package are the package folders next to it whose display terrain covers the same
## map (`terrain.json`: projection, origin, size and cell of the display grid). When the package
## the game starts with has variants, the variant is chosen by, in this order:
##   1. UPSTREAM_MAP_DETAIL=coarse|fine (the fewest or the most units; `ask` shows the choice);
##   2. the remembered choice (`user://settings.cfg`, section `map`, key `detail`), set by the
##      start screen with "Remember" and by the About window ("Map detail");
##   3. else the package the game was started with (the 10 km country stays the default); the start
##      screen of this script opens with UPSTREAM_MAP_DETAIL=ask.
## A hardware rule (the adapter detection of the GPU core) can later fill in step 3's default.

const Style := preload("res://scripts/style.gd")
const SETTINGS := "user://settings.cfg"
const ENV_VAR := "UPSTREAM_MAP_DETAIL"

signal chosen(dir: String)

var _remember: CheckBox


## The packages of the same map as `dir` (itself included), one per unit count, sorted from the fewest
## units to the most; each a dictionary {dir, units, unit_km, weather_gb}. A package without variants
## gives one.
static func variants(dir: String) -> Array:
	var own := _terrain_key(dir)
	var out := [_describe(dir)]
	var parent := dir.simplify_path().get_base_dir()
	if own == "" or not DirAccess.dir_exists_absolute(parent):
		return out
	for name in DirAccess.get_directories_at(parent):
		var other := parent.path_join(name).simplify_path()
		if other == dir.simplify_path() or not FileAccess.file_exists(other.path_join("basin.json")):
			continue
		if _terrain_key(other) == own:
			out.append(_describe(other))
	out.sort_custom(func(a, b): return a["units"] < b["units"] or (a["units"] == b["units"] and a["dir"] < b["dir"]))
	# One package per unit size: copies of a package (an older export, a link) are left out, the package
	# the game was started with first.
	var kept := []
	for v in out:
		var same: Array = kept.filter(func(k): return k["units"] == v["units"])
		if same.is_empty():
			kept.append(v)
		elif v["dir"] == dir.simplify_path():
			kept[kept.find(same[0])] = v
	return kept


## Projection, origin, size and cell of the display grid: equal for packages of the same map.
static func _terrain_key(dir: String) -> String:
	var path := dir.path_join("terrain.json")
	var t = JSON.parse_string(FileAccess.get_file_as_string(path)) if FileAccess.file_exists(path) else null
	if not (t is Dictionary):
		return ""
	return "%s|%s|%s|%s|%s|%s" % [t.get("crs"), t.get("origin_x"), t.get("origin_y"), t.get("width"),
		t.get("height"), t.get("cell_m")]


## Units, their typical size (the side of a square of the mean unit area) and the weather record
## in memory (the forcing file) of a package.
static func _describe(dir: String) -> Dictionary:
	var basin = JSON.parse_string(FileAccess.get_file_as_string(dir.path_join("basin.json"))) if FileAccess.file_exists(dir.path_join("basin.json")) else null
	var units := int(basin.get("units", 0)) if basin is Dictionary else 0
	var area := 0.0
	var t = JSON.parse_string(FileAccess.get_file_as_string(dir.path_join("terrain.json"))) if FileAccess.file_exists(dir.path_join("terrain.json")) else null
	if t is Dictionary:
		for b in t.get("bands", []):
			area += float(b.get("area_km2", 0.0))
	var forcing := FileAccess.open(dir.path_join("forcing.f32"), FileAccess.READ)
	var bytes := forcing.get_length() if forcing != null else 0
	return {
		"dir": dir.simplify_path(),
		"units": units,
		"unit_km": sqrt(area / units) if units > 0 and area > 0.0 else 0.0,
		"weather_gb": bytes / 1.0e9,
	}


## Short name of a variant: "5 km units".
static func label(v: Dictionary) -> String:
	return "%d km units" % roundi(v["unit_km"]) if v["unit_km"] > 0.0 else "%d units" % v["units"]


## One line on a variant for the player.
static func summary(v: Dictionary) -> String:
	return "%s unit catchments of about %d km; %.1f GB of weather in memory" % [Style.grouped(v["units"]), roundi(v["unit_km"]), v["weather_gb"]]


## "coarse", "fine" or "" (not chosen): the environment, else the remembered choice.
static func wanted() -> String:
	var env := OS.get_environment(ENV_VAR)
	if env != "":
		return "" if env == "ask" else env
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS) == OK:
		return str(cfg.get_value("map", "detail", ""))
	return ""


## Remembers `detail` ("coarse" or "fine") for the next starts.
static func remember(detail: String) -> void:
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value("map", "detail", detail)
	cfg.save(SETTINGS)


## The variant of `detail` among `list` (sorted by units).
static func pick(list: Array, detail: String) -> String:
	if list.is_empty() or not (detail in ["coarse", "fine"]):
		return ""
	return list[0]["dir"] if detail == "coarse" else list[-1]["dir"]


## "coarse" or "fine" for the package `dir` among `list`.
static func detail_of(list: Array, dir: String) -> String:
	return "coarse" if list.is_empty() or list[0]["dir"] == dir.simplify_path() else "fine"


## Whether this run may ask the player (not an automated run).
static func interactive() -> bool:
	if OS.get_environment(ENV_VAR) == "ask":
		return true
	for name in ["UPSTREAM_SCREENSHOT", "UPSTREAM_SEASONS", "UPSTREAM_THEME_CHECK"]:
		if OS.get_environment(name) != "":
			return false
	return DisplayServer.get_name() != "headless"


## The package to load for `dir`: the variant of the wanted detail, `dir` itself when it has no
## variants or nothing is wanted ("" when the player has to choose on the start screen).
static func resolve(dir: String) -> String:
	var list := variants(dir)
	if list.size() < 2:
		return dir
	var picked := pick(list, wanted())
	if picked != "":
		return picked
	# Without a choice the package the game was started with plays (the 10 km country stays the
	# default); the start screen opens only when asked for (UPSTREAM_MAP_DETAIL=ask).
	return "" if OS.get_environment(ENV_VAR) == "ask" else dir


## Builds the start screen for the variants of `list`; emits `chosen` with the package folder.
func setup(title: String, list: Array) -> void:
	layer = Style.LAYER_LOADING
	var back := ColorRect.new()
	back.color = Style.PAPER
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(back)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(centre)
	var box := VBoxContainer.new()
	box.custom_minimum_size = Vector2(560, 0)
	box.add_theme_constant_override("separation", Style.SPACE_2)
	centre.add_child(box)
	Style.text(box, "Upstream", "kicker")
	Style.text(box, title, "display")
	Style.text(box, "Map detail", "title")
	Style.text(box, "This map comes in more than one detail. Finer units show smaller rivers, towns and valleys on their own, but take longer to load and to play each season and need more memory. Choose the coarser map on a laptop or an older computer.", "small", true)
	Style.gap(box, Style.SPACE_2)
	for v in list:
		var card := PanelContainer.new()
		card.add_theme_stylebox_override("panel", Style.ink_box(Style.PAPER_PANEL, Style.INK_3, 1.2, 0, Style.SPACE_3))
		box.add_child(card)
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", Style.SPACE_3)
		card.add_child(row)
		var text := VBoxContainer.new()
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(text)
		Style.text(text, label(v), "title")
		Style.text(text, summary(v), "small", true)
		var play := Button.new()
		play.text = "Play"
		play.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var dir: String = v["dir"]
		var detail := detail_of(list, dir)
		play.pressed.connect(func(): _choose(dir, detail))
		row.add_child(play)
	_remember = CheckBox.new()
	_remember.text = "Remember my choice (change it later in About this map)"
	_remember.button_pressed = true
	box.add_child(_remember)


func _choose(dir: String, detail: String) -> void:
	if _remember.button_pressed:
		remember(detail)
	chosen.emit(dir)
	queue_free()
