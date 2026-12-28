extends RefCounted
## The cases of the map layer "Avalanche danger" (danger_map.gd, danger_panel.gd); economy_window_checks.gd runs them in the game of the economy
## fixture, in English and in German. The levels are made up (`MadeLevels`), because the small package has no release terrain; the accessors have
## their own check (avalanche_checks.gd).

const DangerMap := preload("res://scripts/danger_map.gd")
const DangerPanel := preload("res://scripts/danger_panel.gd")
const Language := preload("res://scripts/language.gd")

const DataPaths := preload("res://scripts/data_paths.gd")

const LOW := 230.0  # greatest height of the folded panel, px

var cases  # economy_window_checks.gd
var main: Node


func _check(ok: bool, what: String) -> void:
	cases._check(ok, what)


func run(p_cases) -> void:
	cases = p_cases
	main = cases.main
	_figures()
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
	made.grid = Vector2i(main.terrain.grid_size())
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
	_check(_has(_words(layer), DangerPanel.EVENTS % [2, 3, 2]) and _has(_words(layer), DangerPanel.EVENTS_NOTE), "danger: the avalanches of the country")
	_check([-1, 0, 1, made.regions - 1].map(func(r): return layer.avalanches(r, MadeLevels.WORST)) == [2, 1, 0, 1], "danger: the avalanches of the regions")
	_check(layer.has_levels() and main.views.finding, "danger: the regions have no colour")
	# The colours fill the outlines of the regions, one texel of severity a region, and the lines stand over them.
	var material: ShaderMaterial = main.views.terrain_material
	_check(material.get_shader_parameter("has_find_areas") and material.get_shader_parameter("find_areas") != null, "danger: the map does not know the areas of the regions")
	_check(material.get_shader_parameter("find_units").get_width() == made.regions, "danger: colours for %d regions" % material.get_shader_parameter("find_units").get_width())
	_check(layer._outlines.visible and layer._outlines.mesh.get_aabb().size.z > made.grid.y - 1.5, "danger: no outlines of the regions")
	for r in made.regions:
		var middle: Vector2 = made.middle(r)
		var point: Vector3 = layer._drawing.points[r]
		_check(layer.region_at(middle) == r and Vector2(point.x, point.z).is_equal_approx(middle), "danger: region %d is not in its place" % r)
	_check(layer.region_at(Vector2(-3, 2)) == -1 and layer.region_at(Vector2.INF) == -1, "danger: a region beside the map")
	var button: Button = _button(layer, "Highest")
	_check(button != null, "danger: no way to the highest day")
	layer.set_day(20)
	button.pressed.emit()
	await main.get_tree().process_frame
	_check(layer.day == MadeLevels.WORST, "danger: the highest day is %d" % layer.day)
	# A click on the map opens the bulletin of the region under it.
	for r in [2, 0]:
		main.views.ground_clicked.emit(made.middle(r))
		await main.get_tree().process_frame
		await main.get_tree().process_frame
		_check(layer.region == r, "danger: a click on region %d opens region %d" % [r, layer.region])
	for r in made.regions:
		for d in [0, 10, MadeLevels.WORST, 59, 80]:
			layer.select(r)
			layer.set_day(d)
			var words := _words(layer)
			var why: Dictionary = made.avalanche_why(r, d)
			_check(_has(words, "No danger level on this day. The simulation gives them from November to April.") == why.is_empty(), "danger: region %d, day %d without a level" % [r, d])
			if not why.is_empty():
				var near: bool = made.near(r, d)
				_check(layer.between(r, d) == near and _has(words, DangerPanel.BETWEEN_NAME) == near and _has(words, DangerPanel.BETWEEN), "danger: 2 to 3, region %d, day %d" % [r, d])
				_check(_has(words, DangerPanel.BETWEEN_NAME if near else why["level_name"]) and _has(words, "Likely problem (simulated): %s" % why["problem_name"]) == (why["level"] > 1), "danger: the level of region %d, day %d" % [r, d])
				_check(_has(words, DangerPanel.where_text(why)) == (why["level"] > 1), "danger: where, region %d, day %d" % [r, d])
			_look(layer, "region %d, day %d" % [r, d])
	# "2 to 3": counted once, on a colour of its own, and gone in a game loaded after the season.
	for d in MadeLevels.DAYS:
		var shares: PackedInt32Array = layer.shares(d)
		_check(Array(shares).reduce(func(a, b): return a + b) == made.regions - layer.levels[d].count(0) and shares[2] == layer.marks[d].count(1), "danger: the shares of day %d" % d)
	var both: Array = range(MadeLevels.DAYS).filter(func(d): return made.near(0, d))
	_check(not both.is_empty() and layer.marked_days(0, 2) + layer.marked_days(0, 3) == both.size(), "danger: days at 2 to 3")
	for r in [0, -1]:
		layer.select(r)
		layer.set_day(both[0])
		await cases._walk(main, "danger, 2 to 3, region %d" % r)
	var colours: Image = material.get_shader_parameter("find_units").get_image()
	_check(absf(colours.get_pixel(0, 0).r - 0.55) < 0.01, "danger: the colour of 2 to 3 is %.2f" % colours.get_pixel(0, 0).r)
	made.loaded = true
	layer.levels.clear()
	layer.refresh()
	_check(layer.events.is_empty() and not _has(_words(layer), DangerPanel.EVENTS_NOTE), "danger: avalanches of a save without them")
	_check(not layer.has_marks() and _has(_words(layer), DangerPanel.NO_MARKS) and not _has(_words(layer), DangerPanel.BETWEEN) and not _has(_words(layer), DangerPanel.BETWEEN_KEY), "danger: marks in a loaded game")
	await cases._walk(main, "danger, loaded game")
	made.loaded = false
	layer.levels.clear()
	layer.refresh()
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
	_check(not material.get_shader_parameter("has_find_areas") and not layer._outlines.visible, "danger: the outlines stay on the map of another reading")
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
	# The panel says what the level does in this game: by the switches nothing, closures, damages or both.
	var long := [DangerPanel.NO_EFFECT, DangerPanel.NO_EFFECT_RELEASE, DangerPanel.NO_EFFECT_DAMAGE, DangerPanel.NO_EFFECT_BOTH]
	var short := [DangerPanel.IN_SHORT, DangerPanel.IN_SHORT_RELEASE, DangerPanel.IN_SHORT_DAMAGE, DangerPanel.IN_SHORT_BOTH]
	made.short = false
	layer.levels.clear()  # reads the season anew, without the line on the short history
	layer.refresh()
	for detailed in [false, true]:
		layer._content.detailed = detailed
		for effect in [1, 2, 3, 0]:
			made.release = effect & 1 != 0
			made.damage = effect & 2 != 0
			for r in [-1, 0]:
				layer.select(r)
				await cases._walk(main, "danger, effect %d, details %s, region %d" % [effect, detailed, r])
				var texts: Array = long if detailed else short
				_check(range(4).all(func(i): return _has(_words(layer), texts[i]) == (i == effect)), "danger: what the level does, effect %d, details %s" % [effect, detailed])
				_check(detailed or layer._panel.size.y <= LOW, "danger: the folded panel is %.0f px high, effect %d" % [layer._panel.size.y, effect])
	layer.select(-1)
	layer.set_quiet(true)
	_check(not layer._panel.visible, "danger: the panel stays while something is built")
	layer.set_quiet(false)
	layer.set_enabled(false)
	_check(not layer._drawing.visible and not layer._panel.visible, "danger: the layer stays")
	# A package from before the outlines: the colours follow the units.
	made.grid = Vector2i.ZERO
	_forget(layer)
	layer.set_enabled(true)
	await cases._walk(main, "danger, no outlines")
	_check(not material.get_shader_parameter("has_find_areas") and material.get_shader_parameter("find_units").get_width() == main.sim.unit_count(), "danger: a package without outlines")
	layer.set_enabled(false)
	# Back to the levels of the game.
	_forget(layer)
	layer.api = real
	main.transport._below = {}


## The texts quote the figures of the table in the documentation, the only place to quote from.
func _figures() -> void:
	var table := {}
	for line in FileAccess.get_file_as_string(DataPaths.root_dir().path_join("docs/modules/avalanche.md")).get_slice("### Figures the views may quote", 1).split("\n"):
		if line.begins_with("### "):
			break
		var cells := line.replace("*", "").split("|")
		if cells.size() == 5:
			table[cells[1].strip_edges()] = [cells[2].strip_edges(), cells[3].strip_edges()]
	var same: Array = table.get("Region days with the same level", ["", ""])
	var high: Array = table.get("Region days at level 4", ["", ""])
	var unseen: Array = table.get("January to April 2024, never used before: region days with the same level", ["", ""])
	var found: Array = table.get("January to April 2024: days at level 4 of the bulletins, and those of them that the model finds", ["", ""])
	var later: Array = table.get("Winter 2024/25, never used before: region days with the same level", ["", ""])
	var later_high: Array = table.get("Winter 2024/25: region days at level 3 or 4", ["", ""])
	var later_found: Array = table.get("Winter 2024/25: days at level 4 of the bulletins, and those of them that the model finds", ["", ""])
	var later_four: Array = table.get("Winter 2024/25: region days at level 4", ["", ""])
	var last: Array = table.get("Winter 2025/26, never used before: region days with the same level", ["", ""])
	var last_high: Array = table.get("Winter 2025/26: region days at level 3 or 4", ["", ""])
	var last_four: Array = table.get("Winter 2025/26: region days at level 4", ["", ""])
	var last_found: Array = table.get("Winter 2025/26: days at level 4 of the bulletins, and those of them that the model finds", ["", ""])
	var near: Array = table.get("Winter 2025/26: days shown as 2 to 3, and level 2; level 3; another level in the bulletins on them", ["", ""])
	if "" in [same[0], unseen[0], later[0], last[0], near[0], near[1]] or [high, found, later_high, later_found, later_four, last_high, last_four, last_found].any(func(row): return "" in row):
		_check(false, "danger: the table of the figures has other rows: %s" % [table.keys()])
		return
	var share := "about %.0f %% of days" % float(same[0])
	for text in [DangerPanel.SKILL, DangerPanel.IN_SHORT, DangerPanel.IN_SHORT_RELEASE, DangerPanel.IN_SHORT_DAMAGE, DangerPanel.IN_SHORT_BOTH]:
		_check(text.contains(share), "danger: \"%s\" does not say %s" % [text, share])
	for part in ["about %.0f %% of the days" % float(unseen[0]), "only %s of the %s days at level 4" % found]:
		_check(DangerPanel.UNSEEN.contains(part), "danger: the details do not say \"%s\"" % part)
	for part in ["about %.0f %% of the days" % float(later[0]), "%s of the %s days at level 4" % later_found, "on %s of the days of the regions against %s." % later_high]:
		_check(DangerPanel.UNSEEN_LATER.contains(part), "danger: the details do not say \"%s\"" % part)
	var rules := FileAccess.get_file_as_string(DataPaths.root_dir().path_join("regions/common/explain.toml"))
	_check(rules.count(share) == 4, "danger: the page Why does not say %s" % share)
	for part in ["about %.0f %% of the days" % float(last[0]), "on %s of them, against %s in" % last_high, "%s of the %s days at level 4" % last_found]:
		_check(DangerPanel.UNSEEN_LAST.contains(part), "danger: the details do not say \"%s\"" % part)
	for part in ["on %s of the days of the regions against %s in" % high, "on %s against %s, and" % later_four, "on %s against %s." % last_four]:
		_check(DangerPanel.HIGH_SHARE.contains(part), "danger: the details do not say \"%s\"" % part)
	var great: Array = table.get("Avalanches in South Tyrol, never used before: winters compared; greatest winters with less than half of the recorded number", ["", ""])
	var north: Array = table.get("Avalanches in Norway, never used before: winters compared; greatest winters with less than half of the recorded number", ["", ""])
	for part in ["19 winters in South Tyrol", "33 winters in Norway", "six of the seven greatest winters in South Tyrol", "two of the seven in Norway"]:
		_check(DangerPanel.EVENTS_NOTE.contains(part) and great == ["19", "6 of 7"] and north == ["33", "2 of 7"], "danger: the details do not say \"%s\"" % part)
	for part in ["level 2 on %s of" % near[1].get_slice(";", 0), "level 3 on%s and" % near[1].get_slice(";", 1), "another level on%s." % near[1].get_slice(";", 2)]:
		_check(DangerPanel.BETWEEN.contains(part), "danger: the details do not say \"%s\"" % part)


## The layer reads levels and outlines anew.
func _forget(layer) -> void:
	layer.levels.clear()
	layer._outlines.free()
	layer._outlines = null
	layer._areas = null
	layer._area_texture = null
	layer._middles.clear()


## What the panel says in every state.
func _look(layer, state: String) -> void:
	var words := _words(layer)
	for text in [layer.api.avalanche_disclaimer(), DangerPanel.SKILL, DangerPanel.UNSEEN, DangerPanel.UNSEEN_LATER, DangerPanel.UNSEEN_LAST, DangerPanel.HIGH_SHARE, DangerPanel.NO_EFFECT]:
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
	var loaded := false  # from a save, which holds no marks "2 to 3"
	var release := false
	var damage := false
	var grid := Vector2i.ZERO  # the regions are strips of it from west to east; empty: a package without outlines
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

	## Two avalanches on the worst day, in the first and the last unit, and one the day after; none in a save from before them.
	func avalanche_events() -> Dictionary:
		if loaded or summer or empty:
			return {"on": false, "days": PackedInt32Array(), "units": PackedInt32Array()}
		return {"on": true, "days": PackedInt32Array([WORST, WORST, WORST + 1]), "units": PackedInt32Array([0, _units - 1, 0])}

	func avalanches_damage_works() -> bool:
		return damage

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

	func middle(r: int) -> Vector2:
		return Vector2(floorf((r + 0.5) * grid.x / regions) + 0.5, floorf(grid.y / 2.0) + 0.5)

	func avalanche_region_areas(width: int, height: int, scale: int) -> Dictionary:
		if grid == Vector2i.ZERO:
			return {}
		var row := PackedByteArray(range(width * scale).map(func(x): return x * regions / (width * scale) + 1))
		var texels := PackedByteArray()
		for y in height * scale:
			texels.append_array(row)
		return {"texels": texels, "middles": PackedVector2Array(range(regions).map(middle))}

	func avalanche_region_lines() -> Array:
		return range(1, regions).map(func(r): return {"a": r - 1, "b": r, "outer": false,
			"points": PackedVector2Array([Vector2(float(r) * grid.x / regions, 0.0), Vector2(float(r) * grid.x / regions, grid.y)])})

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

	func near(r: int, d: int) -> bool:
		return _level(r, d) in [2, 3] and (r + d) % 3 == 0

	func avalanche_between(d: int) -> PackedByteArray:
		return PackedByteArray() if loaded else PackedByteArray(range(regions).map(func(r): return int(near(r, d))))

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
