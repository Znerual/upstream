extends RefCounted
## The cases of the map layer "Avalanche danger" (danger_map.gd, danger_panel.gd); economy_window_checks.gd runs them in the game of the economy
## fixture, in English and in German. The levels are made up (`MadeLevels`), because the small package has no release terrain; the accessors have
## their own check (avalanche_checks.gd).

const DangerMap := preload("res://scripts/danger_map.gd")
const DangerPanel := preload("res://scripts/danger_panel.gd")
const Language := preload("res://scripts/language.gd")

const LOW := 230.0  # greatest height of the folded panel, px

var cases  # economy_window_checks.gd
var main: Node


func _check(ok: bool, what: String) -> void:
	cases._check(ok, what)


func run(p_cases) -> void:
	cases = p_cases
	main = cases.main
	var layer = main.danger
	main.weather.stop()  # the day of the layer follows the replay
	var real = layer.api
	var lines: Array = main.economy._read("transport").get("links", [])
	var made := MadeLevels.new(main.sim.unit_count(), lines.slice(0, 2).map(func(l): return l["id"]))
	if not layer.available():
		_check(layer._drawing == null and not main.views._overlays.any(func(o): return o["name"] == DangerMap.TITLE), "danger: a layer without the model")
		layer.set_enabled(true)
		layer.show_target("0:1")
		_check(not layer.enabled, "danger: a target opens a layer that is not there")
	layer.api = made
	layer.attach()
	_check(main.views._overlays.any(func(o): return o["name"] == DangerMap.TITLE), "danger: no entry in Map views")
	_check(made.read == 0, "danger: levels are read before the layer is on")
	main.transport._below = {lines[0]["id"]: true}
	main.transport.set_enabled(true)
	await cases._walk(main, "transport, below avalanche paths")
	_check("".join(main.transport.describe(main.transport._drawing.links[0])).contains(Language.text("Lies below avalanche paths")), "danger: the line below avalanche paths does not say so")
	layer.set_enabled(true)
	_check(layer._drawing.links.size() == 2, "danger: %d lines below avalanche paths" % layer._drawing.links.size())
	_check(not main.transport.enabled, "danger: the layer Transport stays on")
	# The panel opens low, so that the country below it stays in sight; the details are one click away.
	for r in [-1, 0, 1]:
		layer.select(r)
		await cases._walk(main, "danger, folded, region %d" % r)
		_check(layer._panel.size.y <= LOW, "danger: the folded panel of region %d is %.0f px high" % [r, layer._panel.size.y])
		_check(_has(_words(layer), DangerPanel.IN_SHORT) and _has(_words(layer), made.avalanche_disclaimer()), "danger: the folded panel of region %d does not say what the level is" % r)
	layer.select(-1)
	_button(layer, "Details").pressed.emit()
	await main.get_tree().process_frame
	await cases._walk(main, "danger, country")
	_look(layer, "country")
	_check(layer.day == MadeLevels.WORST, "danger: opens on day %d" % layer.day)
	_check(layer.has_levels() and main.views.finding, "danger: the regions have no colour")
	var texels: Texture2D = main.views.terrain_material.get_shader_parameter("find_units")
	_check(texels.get_image() == null or range(main.sim.unit_count()).all(func(u): return int(texels.get_image().get_pixel(u, 0).b) == made.unit_region(u) + 1), "danger: the map does not know the region of every unit")
	var button: Button = _button(layer, "Highest")
	_check(button != null, "danger: no way to the highest day")
	layer.set_day(20)
	button.pressed.emit()
	await main.get_tree().process_frame
	_check(layer.day == MadeLevels.WORST, "danger: the highest day is %d" % layer.day)
	# A click on the map opens the bulletin of the region under it.
	main.views.selected_unit = 3
	await main.get_tree().process_frame
	await main.get_tree().process_frame
	_check(layer.region == made.unit_region(3), "danger: a click opens region %d" % layer.region)
	main.views.selected_unit = -1
	for r in made.regions:
		for d in [0, 10, MadeLevels.WORST, 59, 80]:
			layer.select(r)
			layer.set_day(d)
			var words := _words(layer)
			var why: Dictionary = made.avalanche_why(r, d)
			_check(_has(words, "No danger level on this day. The simulation gives them from November to April.") == why.is_empty(), "danger: region %d, day %d without a level" % [r, d])
			if not why.is_empty():
				_check(_has(words, why["level_name"]) and _has(words, "Likely problem (simulated): %s" % why["problem_name"]) == (why["level"] > 1), "danger: the level of region %d, day %d" % [r, d])
				_check(_has(words, DangerPanel.where_text(why)) == (why["level"] > 1), "danger: where, region %d, day %d" % [r, d])
			_look(layer, "region %d, day %d" % [r, d])
	layer.select(1)
	layer.set_day(MadeLevels.WORST)
	await cases._walk(main, "danger, bulletin")
	# The other layer takes the panel, a target of the report brings this one back.
	main.transport.set_enabled(true)
	_check(not layer.enabled and not main.views.finding, "danger: stays beside the layer Transport")
	main.transport.set_enabled(false)
	main.explain.open_target("danger:1:%d" % MadeLevels.WORST)
	_check(layer.enabled and layer.region == 1 and layer.day == MadeLevels.WORST, "danger: a target leads to region %d, day %d" % [layer.region, layer.day])
	main.views.set_find(PackedFloat32Array([1.0]), PackedByteArray([0]), true, "Economy")
	_check(not layer.enabled and main.views.finding, "danger: two readings colour the map")
	main.views.set_find(PackedFloat32Array(), PackedByteArray(), false, "Economy")
	# A season without levels.
	made.summer = true
	layer.set_enabled(true)
	await cases._walk(main, "danger, summer")
	_check(_has(_words(layer), DangerPanel.NO_LEVELS) and not main.views.finding, "danger: a summer")
	_look(layer, "summer")
	# A save from before the model: nothing of the season played, then a season that begins without its snow.
	made.empty = true
	layer.refresh()
	_check(_has(_words(layer), DangerPanel.NO_HISTORY), "danger: a save without snow history")
	_look(layer, "no history")
	made.empty = false
	made.summer = false
	made.short = true
	layer.refresh()
	_check(_has(_words(layer), DangerPanel.SHORT_HISTORY), "danger: a season that begins without its snow")
	await cases._walk(main, "danger, short history")
	# With avalanches that close lines the panel no longer says that the model closes none.
	made.release = true
	layer.refresh()
	await cases._walk(main, "danger, release")
	_check(_has(_words(layer), DangerPanel.NO_EFFECT_RELEASE) and not _has(_words(layer), DangerPanel.NO_EFFECT), "danger: the panel in a game whose avalanches close lines")
	made.release = false
	layer.refresh()
	layer.set_quiet(true)
	_check(not layer._panel.visible, "danger: the panel stays while something is built")
	layer.set_quiet(false)
	layer.set_enabled(false)
	_check(not layer._drawing.visible and not layer._panel.visible, "danger: the layer stays")
	# Back to the levels of the game.
	layer.api = real
	layer.levels.clear()
	main.transport._below = {}


## What the panel says in every state.
func _look(layer, state: String) -> void:
	var words := _words(layer)
	for text in [layer.api.avalanche_disclaimer(), DangerPanel.SKILL, DangerPanel.NO_EFFECT]:
		_check(_has(words, text), "danger, %s: \"%s\" is missing" % [state, text])


func _button(layer, name: String) -> Button:
	return layer._content._body.find_child(name, true, false)


func _words(layer) -> PackedStringArray:
	var out := PackedStringArray()
	for l in layer._content._body.find_children("*", "Label", true, false):
		if not l.is_queued_for_deletion():
			out.append(l.atr(l.text))
	return out


func _has(words: PackedStringArray, text: String) -> bool:
	var want := Language.text(text).replace("\u00a0", " ")
	return Array(words).any(func(w: String): return w.replace("\u00a0", " ") == want)


## Made-up levels with the accessors of avalanche_view_api.rs: a winter of 90 days with a storm around the day `WORST`, the first of three at level 4. Region 2 has no level
## before day 15, as in a November that begins inside a season.
class MadeLevels:
	extends RefCounted

	const DAYS := 90
	const WORST := 41
	const PROBLEMS := [
		["none", "No main problem", "The snow holds well on most steep slopes."],
		["wind_slab", "Wind slab", "Wind moved loose snow over the ridges and laid it down as a slab on the sheltered slopes."],
		["old_snow", "Old snow", "A weak layer inside the older snow can still break."],
		["new_snow", "New snow", "Much snow fell in a short time and has not yet bonded with the snow below."],
	]
	const SIDES := ["North", "East", "South", "West"]
	const NAMES := ["Low danger", "Moderate danger", "Considerable danger", "High danger"]

	var regions := 4
	var summer := false
	var empty := false
	var short := false
	var release := false
	var read := 0
	var _units := 0
	var _links := []
	var _region_of := PackedInt32Array()  # region by unit, for a real map; else blocks of units

	func _init(units: int, links: Array, region_of := PackedInt32Array(), count := 4) -> void:
		_units = units
		_links = links
		_region_of = region_of
		regions = count

	func unit_region(u: int) -> int:
		return _region_of[u] if not _region_of.is_empty() else u * regions / _units

	func outcome() -> Dictionary:
		return {"season": "Winter"}

	func avalanches_close_lines() -> bool:
		return release

	func avalanche_on() -> bool:
		return true

	func avalanche_disclaimer() -> String:
		return "Simulated by the game, not an official avalanche bulletin."

	func avalanche_level_names() -> PackedStringArray:
		return PackedStringArray(NAMES)

	func avalanche_regions() -> Array:
		var out := []
		for r in regions:
			var units := PackedInt64Array(range(_units).filter(func(u): return unit_region(u) == r))
			out.append({"id": "XX-%02d" % r, "name": "Region %d" % (r + 1), "units": units, "share": PackedFloat64Array()})
		return out

	func avalanche_unit_regions() -> PackedInt32Array:
		return PackedInt32Array(range(_units).map(unit_region))

	func _level(r: int, d: int) -> int:
		if summer or (r == 2 and d < 15):
			return 0
		var storm := 3.4 * exp(-pow((d - WORST) / 5.0, 2.0)) + 1.8 * exp(-pow((d - 12.0 - 3 * (r % 5)) / 6.0, 2.0))
		if d >= WORST and d < WORST + 3 and r % 3 != 2:
			return 4
		return clampi(int(1.0 + storm * (1.0 - 0.12 * (r % 4)) + 0.6 * sin(d * 0.3 + r)), 1, 3)

	func avalanche_season() -> Dictionary:
		read += 1
		if empty:
			return {}
		var days := PackedInt32Array()
		var highest := PackedByteArray()
		for r in regions:
			var line: Array = range(DAYS).map(func(d): return _level(r, d))
			highest.append(line.max())
			for l in 4:
				days.append(line.count(l + 1))
		return {"year": 2031, "season": 2 if summer else 0, "days": DAYS, "short_history": short, "start": "2031-06-01" if summer else "2030-12-01", "highest": highest, "level_days": days}

	func avalanche_levels(d: int) -> PackedByteArray:
		return PackedByteArray(range(regions).map(func(r): return _level(r, d)))

	func avalanche_why(r: int, d: int) -> Dictionary:
		var level := _level(r, d)
		if level == 0:
			return {}
		var p: Array = PROBLEMS[level - 1]
		var a := (r + d) % 4
		var snow := 14.0 * (level - 1)
		return {"level": level, "level_name": NAMES[level - 1], "problem": p[0], "problem_name": p[1], "problem_text": p[2],
			"from_m": 2000.0 if r % 2 == 0 else 2500.0, "to_m": 2500.0 if r % 2 == 0 else -1.0, "aspect": a, "aspect_name": SIDES[a],
			"snow_1d_mm": snow * 0.5, "snow_3d_mm": snow, "drift_3d_mm": 0.4 * level, "rain_mm": 0.0, "air_c": -8.2, "wind_ms": 4.0 * level,
			"depth_m": 1.4, "wet_percent": 0.1, "note": avalanche_disclaimer()}

	func avalanche_links() -> Array:
		return _links.map(func(id): return {"link": id, "units": PackedInt64Array([0]), "km2": PackedFloat64Array([1.0])})
