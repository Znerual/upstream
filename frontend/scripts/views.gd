extends Node
## Map views: the selector with locked views and detail levels, the legend with the
## measured / estimated / unknown key, the inspector of a clicked unit, station markers and
## lake surfaces. Colours and uncertainty come from the Rust extension (`UpstreamSim`:
## `view_info`, `view_frame`, `view_inspect`, `stations`, `lake_surfaces`); this script is UI
## glue and holds no hydrology.
##
## Environment variables for automated runs:
##   UPSTREAM_VIEW=ID      view shown at start (terrain, rivers, snow, soil, geology,
##                         groundwater, lakes, springs, frost, quality)
##   UPSTREAM_INSPECT=N    unit shown in the inspector at start
##   UPSTREAM_INSPECT_SITE=town:N or works:N   settlement or industrial site shown in the inspector
##
## Focus (`set_focus`, docs/ui-design.md "Attention"): the units a story is about, or the unit
## in the inspector, stay in full colour with an ink outline while the rest of the map fades and
## desaturates (terrain and river shaders); a callout with a leader line names the place.
##   UPSTREAM_FOCUS_UNITS=a,b  focus these units at start (screenshots)
##
## Foreign units (a country package with stretches abroad, `owners.csv`) are simulated, not
## governed: the map draws them greyed out and hatched (`foreign_units` of the terrain shader) and
## the inspector names the neighbour they belong to (`set_owners`).
## The knowledge of the player is set up by the extension (UPSTREAM_DEV_PRESET, see
## sim/upstream-godot/src/views_godot.rs).

## The unit under the mouse changed (-1: none); hud.gd shows it in the status line.
signal hover_changed(unit: int)
## Order of the layers under "Over the map": the weather, what follows from it, then the lines of the country.
const OVERLAYS := ["Weather of the season", "Avalanche danger", "Transport"]

## The regions in colour (`set_find`) changed; `by`: who colours the map ("search", "Economy").
signal find_changed(by: String)
## A click on the ground, in display-grid cells; infinite beside the map.
signal ground_clicked(at: Vector2)

const Style := preload("res://scripts/style.gd")
const DataPaths := preload("res://scripts/data_paths.gd")
const Chart := preload("res://scripts/chart.gd")
const PANEL_BG := Style.PAPER_PANEL
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const LOCKED_TEXT := Style.INK_3
const FOREIGN_TEXT := Style.INK_2
const KIND_COLORS := {
	"measured": Style.INK,
	"estimated": Style.INK_2,
	"model estimate": Style.INK_2,
	"not known": Style.INK_3,
}

var sim
var terrain
var camera: Camera3D
var terrain_material: ShaderMaterial
var river_material: ShaderMaterial
var current := "terrain"
var selected_unit := -1
var sites  # settlements and industry (sites.gd) or null
var selected_site := {}  # {kind, index} of the clicked settlement or industrial site
## Owner of every unit: the neighbour's display name for a foreign unit, "" for the player's.
var owners := PackedStringArray()

var _ids: PackedStringArray
var _selector: VBoxContainer
var _buttons := {}
var _legend_panel: PanelContainer
var _legend_title: Label
var _legend_level: Label
var _legend_statement: Label
var _legend_body: VBoxContainer
var _inspector_kicker: Label
var _inspector_title: Label
var _inspector_deck: Label
var _inspector_lead: VBoxContainer  # the main value of the view: label, figure, source badge
var _inspector_rows: VBoxContainer
var _inspector_source: Label
var _markers: Node3D
var _lakes: Node3D
var _press_position := Vector2.ZERO
var layout  # layout.gd
var _locked_box: VBoxContainer
var _locked_toggle: Button
var _locked_open := false
## Classes a legend shows before it folds the rest (LEGEND_CLASSES - 2 then, and the fold).
const LEGEND_CLASSES := 12
var _legend_all := false
## Progressive disclosure of the views (docs/ui-design.md, section 9): the core views stand in the
## list from the start; the other open views wait behind "More views" until opened, except a view
## the research just opened, which stands in the list marked new until it is looked at once.
const CORE_VIEWS := ["terrain", "rivers", "water_use", "lakes", "groundwater", "quality"]
## Technical terms behind the plain inspector labels, shown as the tooltip of the label
## ("view:Label"): the inspector speaks to the player, the tooltip to the expert.
const GLOSSARY := {
	"ecology:Status": "Ecological status after the EU Water Framework Directive (high, good, moderate, poor, bad), estimated from the pressures the model computes; the worst element sets the class (one out, all out). Not a biological survey.",
	"ecology:Limited by": "The quality element with the worst class, which sets the status of the reach.",
	"ecology:Pressures together": "Combined pressure index: barriers, impounded, residual-flow and peaking reaches, built-up and farmed land beside the river, straightened length and built banks (NGP 2021 survey, CORINE), weighted by a proportional-odds regression on the reported status of half of the rivers. Where it exists it sets the class in place of the single surveyed pressures.",
	"ecology:Fish passage": "Continuity: impassable transverse structures (weirs, dams, steps) in the fish regions, weighted by region, per km of fish river (NGP 2021 survey).",
	"ecology:Peaking flows": "Hydropeaking: ratio of peak to base flow below storage plants; good up to 1:3 (QZV Oekologie OG 2010, section 13).",
	"ecology:Impounded river": "Impoundment: share of the fish river held back above weirs (NGP 2021 survey).",
	"ecology:Water left below weirs": "Residual flow below diversions against the minimum of the QZV Oekologie OG 2010, section 13.",
	"ecology:Natural flow rhythm": "Flow regime: mean, low, high flow and day-to-day variability against a run without water use and reservoirs (IAHRIS ratio indices).",
	"ecology:Silt": "Fine sediment: suspended sediment above the reference with the fields under grass.",
	"ecology:Floodplain": "Floodplain index: 0.60 with all banks diked, 1 with all floodplains reconnected.",
	"ecology:Water temperature": "Season maximum of the daily water temperature against the limit of the fish region (QZV Oekologie OG Anlage H1): upper trout zone = epirhithral, lower trout zone = metarhithral, grayling zone = hyporhithral, barbel zone = epipotamal, bream zone = metapotamal.",
	"geology:Rock": "Lithology: the dominant rock group of the unit (geological map 1:500,000).",
	"geology:Karst": "Karst share: the part of the unit on soluble rock (limestone, dolomite, gypsum) that drains through caves to springs.",
	"geology:Aquifer": "Hydraulic conductivity (the speed of water through the rock at a unit gradient) and specific yield (the share of the rock volume that drains under gravity).",
	"groundwater:Rock": "Lithology: the dominant rock group of the unit (geological map 1:500,000).",
	"groundwater:Karst": "Karst share: the part of the unit on soluble rock (limestone, dolomite, gypsum) that drains through caves to springs.",
	"groundwater:Aquifer": "Hydraulic conductivity (the speed of water through the rock at a unit gradient) and specific yield (the share of the rock volume that drains under gravity).",
	"ecology:Nutrients": "Season mean nitrate-N and total phosphorus against the good/moderate boundaries.",
}
var _more_open := false
var _known_open := {}  # views that were open (not locked) before: id -> true
var _seen := {}  # views selected at least once
var _new_views := {}  # views opened by research during the game, not looked at yet
var _legend_hidden := false
var glance := Callable()  # (box, unit): adds the state of a region to its inspector (analysis.gd)
var finding := false  # a search for regions colours the map (set_find)
var _find_by := "search"  # who colours it
var _legend_wanted := false
var _hover_position := Vector2(-1, -1)
var _hover_dirty := false
var hover_unit := -1
## Units in focus (set_focus); empty for none.
var focus_units := PackedInt32Array()
var _focus_caption := ["", ""]  # kicker and line of the callout
var _focus_amount := 0.0
var _focus_tween: Tween
var _callout: Callout
var _unit_bytes := PackedByteArray()  # unit.u16 of the package (focus outline and callout)
var _unit_grid := Vector2i.ZERO
var _unit_sums := PackedVector3Array()  # per unit: sum of x, sum of z and number of map cells
## Layers drawn over every view (the weather of the season, weather.gd): {name, tooltip, is_on, toggled,
## extra}, listed under the views as check boxes.
var _overlays: Array[Dictionary] = []


## Population of a town over the table years (the shared chart, chart.gd): thousands from 10,000
## people, the table years as dots and the year of the map marked.
static func population_chart(years: PackedInt32Array, values: PackedFloat64Array, year: int) -> Control:
	var high := 0.0
	for v in values:
		high = maxf(high, v)
	var thousands := high >= 10000.0
	var chart := Chart.new("Year", "Population", "thousands" if thousands else "people", 150.0)
	var xs := PackedFloat64Array()
	var ys := PackedFloat64Array()
	for i in mini(years.size(), values.size()):
		xs.append(float(years[i]))
		ys.append(values[i] / 1000.0 if thousands else values[i])
	chart.add_line(xs, ys, Chart.SERIES_BLUE, "", 2.0, true)
	chart.add_marker(float(year), "map %d" % year)
	chart.end_labels = true
	return chart


## Soil loss of a unit per season played (the shared chart): the estimate of the soil-loss equation
## in t/ha, and the capacity its reservoir has left when it has one (reservoir surveys); null before
## two seasons are played.
static func sediment_chart(h: Dictionary) -> Control:
	if h.is_empty() or h["years"].size() < 2:
		return null
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", Style.SPACE_2)
	var loss := Chart.new("Year", "Soil loss per season", "t/ha", 140.0)
	loss.title = "Soil eroded on the land (estimate)"
	loss.add_line(h["years"], h["soil_loss_t_ha"], Chart.SERIES_MODEL, "", 2.0, true)
	loss.end_labels = true
	box.add_child(loss)
	var capacity: PackedFloat64Array = h["capacity"]
	if capacity.size() == h["years"].size():
		var left := PackedFloat64Array()
		for c in capacity:
			left.append(100.0 * c)
		var res := Chart.new("Year", "Reservoir capacity left", "% of the original", 140.0)
		res.title = "Reservoir filling with sediment"
		res.add_line(h["years"], left, Chart.SERIES_MODEL, "", 2.0, true)
		res.end_labels = true
		box.add_child(res)
	return box


## Emissions of the peat soils of a unit per season played (the shared chart), t CO2e a year;
## null before two seasons or where the unit has no peat.
static func peat_chart(h: Dictionary) -> Control:
	if h.is_empty() or h["years"].size() < 2:
		return null
	var high := 0.0
	for v in h["t_co2e"]:
		high = maxf(high, v)
	if high < 1.0:
		return null
	var chart := Chart.new("Year", "Emissions of the peat soils", "t CO2 equivalent per year", 140.0)
	chart.title = "Peat soils (IPCC factors)"
	chart.add_line(h["years"], h["t_co2e"], Chart.SERIES_MODEL, "", 2.0, true)
	chart.end_labels = true
	return chart


## Water the managed-recharge works of a unit put into the aquifer per season played, thousand
## m3: one line per kind of work that has delivered; null before two seasons or without works.
static func recharge_chart(h: Dictionary) -> Control:
	if h.is_empty() or h["years"].size() < 2:
		return null
	var series := [
		["basin", "Basins", Chart.SERIES_MODEL],
		["injection", "Injection", Chart.SERIES_WARM],
		["bank", "Bank filtrate", Chart.SERIES_EXTRA],
	]
	var chart := Chart.new("Year", "Water put into the aquifer", "thousand m3 per season", 140.0)
	chart.title = "Managed recharge"
	var any := false
	for s in series:
		var high := 0.0
		for v in h[s[0]]:
			high = maxf(high, v)
		if high > 0.0:
			chart.add_line(h["years"], h[s[0]], s[2], s[1], 2.0, true)
			any = true
	if not any:
		return null
	chart.end_labels = true
	return chart


## The day of the season's highest hourly peak of a unit with the hourly step: the flow at the
## unit outlet hour by hour against the day's mean, and the storm-water basins' inflow and
## throttled outflow where the unit has them; null for units without the hourly step.
static func flash_chart(h: Dictionary) -> Control:
	if h.is_empty():
		return null
	var mean := PackedFloat64Array()
	for i in h["hours"].size():
		mean.append(h["daily"])
	var chart := Chart.new("Hour of " + str(h["date"]), "Flow at the unit outlet", "m3/s", 140.0)
	chart.title = "Highest hourly peak of the season"
	chart.add_line(h["hours"], h["flow"], Chart.SERIES_MODEL, "Hourly flow", 2.0, true)
	chart.add_line(h["hours"], mean, Chart.SERIES_COMPARE, "Daily mean (the daily model)", 1.5)
	var storm := 0.0
	for v in h["storm_in"]:
		storm = maxf(storm, v)
	if storm > 0.0:
		chart.add_line(h["hours"], h["storm_in"], Chart.SERIES_WARM, "Town runoff into the basins", 1.5)
		chart.add_line(h["hours"], h["storm_out"], Chart.SERIES_EXTRA, "Throttled outflow", 1.5)
	chart.end_labels = true
	return chart


## Hatched swatch of the legend key.
class Swatch:
	extends Control

	var color := Color.WHITE
	var hatch := 0.0

	func _init(p_color: Color, p_hatch: float) -> void:
		color = p_color
		hatch = p_hatch
		custom_minimum_size = Vector2(26, 14)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		clip_contents = true

	func _draw() -> void:
		draw_rect(Rect2(Vector2.ZERO, size), color)
		if hatch > 0.0:
			var dark := color * 0.6
			dark.a = 1.0
			var x := -size.y
			while x < size.x:
				draw_line(Vector2(x, size.y), Vector2(x + size.y, 0), dark, 1.0 + hatch)
				x += 6.0
		draw_rect(Rect2(Vector2.ZERO, size), Style.RULE, false, 1.0)


## Callout of the focus on the map: an ink dot on the place, a leader line and a paper label with
## a kicker and one line, kept inside the free map area.
class Callout:
	extends Control

	var anchor := Vector2.ZERO
	var _box: PanelContainer
	var _kicker: Label
	var _line: Label

	func _init() -> void:
		set_anchors_preset(Control.PRESET_FULL_RECT)
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		_box = PanelContainer.new()
		_box.add_theme_stylebox_override("panel", Style.panel_box(Style.PAPER, Style.SPACE_2, true, Style.INK))
		_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
		add_child(_box)
		var v := VBoxContainer.new()
		v.add_theme_constant_override("separation", 0)
		_box.add_child(v)
		_kicker = Style.text(v, "", "kicker")
		_line = Style.text(v, "", "data")

	func set_text(kicker: String, line: String) -> void:
		_kicker.text = Style.units(kicker.to_upper())
		_kicker.visible = kicker != ""
		_line.text = Style.units(line)
		_box.reset_size()

	## Puts the label up and to the right of the place (flipped near the edges of `free`).
	func place(p_anchor: Vector2, free: Rect2) -> void:
		anchor = p_anchor
		var box_size := _box.get_combined_minimum_size()
		var pos := anchor + Vector2(28, -box_size.y - 26)
		if pos.x + box_size.x > free.end.x - 8:
			pos.x = anchor.x - 28 - box_size.x
		if pos.y < free.position.y + 8:
			pos.y = anchor.y + 26
		_box.position = pos
		_box.size = box_size
		queue_redraw()

	func _draw() -> void:
		var r := Rect2(_box.position, _box.size)
		var target := Vector2(clampf(anchor.x, r.position.x, r.end.x), r.end.y if anchor.y > r.end.y else r.position.y)
		draw_line(anchor, target, Style.INK, 1.5, true)
		draw_circle(anchor, 4.5, Style.PAPER)
		draw_circle(anchor, 3.5, Style.INK)


func setup(p_sim, p_terrain, p_camera: Camera3D, p_terrain_material: ShaderMaterial, p_river_material: ShaderMaterial, p_layout) -> void:
	layout = p_layout
	sim = p_sim
	terrain = p_terrain
	camera = p_camera
	terrain_material = p_terrain_material
	river_material = p_river_material
	_ids = sim.view_ids()
	var wanted := OS.get_environment("UPSTREAM_VIEW")
	if wanted != "" and wanted in _ids:
		current = wanted
	var unit_text := OS.get_environment("UPSTREAM_INSPECT")
	if unit_text != "":
		selected_unit = int(unit_text)
	_markers = Node3D.new()
	_markers.name = "StationMarkers"
	add_child(_markers)
	_lakes = Node3D.new()
	_lakes.name = "LakeSurfaces"
	add_child(_lakes)
	_build_ui()
	var notes := CanvasLayer.new()
	notes.layer = Style.LAYER_MAP_NOTES
	add_child(notes)
	_callout = Callout.new()
	_callout.visible = false
	notes.add_child(_callout)
	_load_unit_cells()
	if selected_unit >= 0:
		layout.show_page("Inspector")
		_focus_selection()
	refresh()
	var wanted_focus := OS.get_environment("UPSTREAM_FOCUS_UNITS")
	if wanted_focus != "":
		set_focus(PackedInt32Array(Array(wanted_focus.split(",", false)).map(func(x): return int(x))))


## Sets the owner of every unit (`UpstreamActions.unit_owners`, or the neighbour ids of
## `UpstreamSim.unit_owner_ids` without player actions): foreign units are greyed out and hatched
## on the map and named in the inspector.
func set_owners(names: PackedStringArray) -> void:
	owners = names
	var foreign := 0
	var image := Image.create(maxi(names.size(), 1), 1, false, Image.FORMAT_RF)
	for u in names.size():
		if names[u] != "":
			image.set_pixel(u, 0, Color.RED)  # data: the unit is foreign / in focus
			foreign += 1
	terrain_material.set_shader_parameter("foreign_units", ImageTexture.create_from_image(image))
	terrain_material.set_shader_parameter("has_foreign", foreign > 0)
	_refresh_inspector()


## Display name of the neighbour that owns `unit`, "" for the player's own units.
func owner_of(unit: int) -> String:
	return owners[unit] if unit >= 0 and unit < owners.size() else ""


## Line on a foreign unit for the inspector and the hover texts.
static func foreign_note(country: String) -> String:
	return "%s: simulated, not governed. Its water, towns and rivers run in the model, but you cannot build, legislate or spend there, and it does not count in your budget, approval or national figures." % country


func _add_owner_banner(unit: int) -> void:
	var country := owner_of(unit)
	if country == "":
		return
	var banner := _label(_inspector_rows, foreign_note(country), 12, FOREIGN_TEXT, true)
	banner.custom_minimum_size = Vector2(240, 0)


func _label(parent: Control, text: String, font_size := 13, color := TEXT, wrap := false) -> Label:
	# The type roles of the design system (style.gd): headings in the handwriting, text in the sans.
	return Style.label_sized(parent, text, font_size, color, wrap)


func _build_ui() -> void:
	# Map view selector: the left dock (layout.gd); locked views are folded below the others.
	_selector = layout.left_body
	# Legend: bottom centre of the map area.
	var legend: Array = layout.add_region_panel(true, 480, 0.5)
	_legend_panel = legend[0]
	var legend_box: VBoxContainer = legend[1]
	_legend_level = Style.text(legend_box, "", "kicker")
	_legend_title = Style.text(legend_box, "", "title")
	_legend_statement = Style.text(legend_box, "", "small", true)
	_legend_body = VBoxContainer.new()
	legend_box.add_child(_legend_body)
	# Inspector: third tab of the right dock.
	# Inspector: third tab of the right dock. Kicker (view and unit), the place as headline, a deck
	# line, the main value of the view as a figure with its source badge, then a ruled table.
	var inspector: VBoxContainer = layout.add_page("Inspector")
	inspector.add_theme_constant_override("separation", Style.SPACE_1)
	_inspector_kicker = Style.text(inspector, "", "kicker")
	_inspector_title = Style.text(inspector, "Inspector", "headline", true)
	_inspector_deck = Style.text(inspector, "", "small", true)
	Style.rule(inspector, Style.HAIRLINE, Style.INK)
	_inspector_lead = VBoxContainer.new()
	_inspector_lead.add_theme_constant_override("separation", 0)
	inspector.add_child(_inspector_lead)
	_inspector_rows = VBoxContainer.new()
	_inspector_rows.add_theme_constant_override("separation", 0)
	inspector.add_child(_inspector_rows)
	_inspector_source = Style.text(inspector, "", "caption", true)


## Updates everything that depends on the player's knowledge or the season.
func refresh() -> void:
	_refresh_selector()
	var info: Dictionary = sim.view_info(current)
	if info.is_empty() or info["locked"]:
		current = "terrain"
	_apply_frame()
	_apply_ice()
	_refresh_markers()
	_refresh_lakes()
	if sites != null:
		sites.refresh()
	_refresh_inspector()


## Connects the settlement and industry layer (sites.gd); opens the inspector on the site named
## by UPSTREAM_INSPECT_SITE.
func attach_sites(p_sites) -> void:
	sites = p_sites
	var wanted := OS.get_environment("UPSTREAM_INSPECT_SITE")
	if wanted != "" and ":" in wanted:
		var parts := wanted.split(":")
		select_site({"kind": parts[0], "index": int(parts[1])})
	else:
		sites.refresh()


func select_view(id: String) -> void:
	if id in _ids:
		current = id
		_seen[id] = true
		_new_views.erase(id)
		refresh()


## What a save keeps of the map views: the one shown, and which are new to the player.
func save_state() -> Dictionary:
	return {"current": current, "known": _known_open, "seen": _seen, "new": _new_views}


func restore_state(state: Dictionary) -> void:
	_known_open = state.get("known", {})
	_seen = state.get("seen", {})
	_new_views = state.get("new", {})
	var id: String = state.get("current", current)
	if id in _ids:
		current = id
	refresh()


func _pips(level: int, max_level: int) -> String:
	var text := ""
	for i in max_level:
		text += "■" if i < level else "□"
	return text


func _refresh_selector() -> void:
	for child in _selector.get_children():
		_selector.remove_child(child)
		child.queue_free()
	_buttons.clear()
	var group := ButtonGroup.new()
	var locked: Array[String] = []
	var more: Array[String] = []
	var first_fill := _known_open.is_empty()
	for id in _ids:
		var info: Dictionary = sim.view_info(id)
		# A view whose layer the package lacks (no towns, no glaciers, ...) is not offered.
		if info.is_empty() or (not info.get("available", true) and id != current):
			continue
		if info["locked"]:
			locked.append(id)
			continue
		# A view opened since the start of the game is news until it is looked at.
		if not _known_open.has(id):
			_known_open[id] = true
			if not first_fill and not id in CORE_VIEWS:
				_new_views[id] = true
		if id in CORE_VIEWS or id == current or _new_views.has(id):
			_add_view_row(_selector, id, info, group, _new_views.has(id))
		else:
			more.append(id)
	if not more.is_empty():
		var more_toggle := Button.new()
		more_toggle.theme_type_variation = "QuietButton"
		more_toggle.alignment = HORIZONTAL_ALIGNMENT_LEFT
		more_toggle.add_theme_font_size_override("font_size", 13)
		more_toggle.focus_mode = Control.FOCUS_NONE
		more_toggle.tooltip_text = "The other map views your knowledge allows: snow, soil, springs, land cover, ecology and more."
		more_toggle.text = "%s More views (%d)" % ["▾" if _more_open else "▸", more.size()]
		_selector.add_child(more_toggle)
		var more_box := VBoxContainer.new()
		more_box.add_theme_constant_override("separation", 3)
		more_box.visible = _more_open
		_selector.add_child(more_box)
		var n := more.size()
		more_toggle.pressed.connect(func():
			_more_open = not _more_open
			more_box.visible = _more_open
			more_toggle.text = "%s More views (%d)" % ["▾" if _more_open else "▸", n])
		for id in more:
			_add_view_row(more_box, id, sim.view_info(id), group)
	_add_overlays()
	if locked.is_empty():
		return
	_locked_toggle = Button.new()
	_locked_toggle.flat = true
	_locked_toggle.alignment = HORIZONTAL_ALIGNMENT_LEFT
	_locked_toggle.add_theme_font_size_override("font_size", 12)
	_locked_toggle.add_theme_color_override("font_color", DIM_TEXT)
	_locked_toggle.focus_mode = Control.FOCUS_NONE
	_locked_toggle.tooltip_text = "Views that need research, stations or knowledge you do not have yet."
	_selector.add_child(_locked_toggle)
	_locked_box = VBoxContainer.new()
	_locked_box.add_theme_constant_override("separation", 3)
	_locked_box.visible = _locked_open
	_selector.add_child(_locked_box)
	var count := locked.size()
	_locked_toggle.text = Style.units("%s Locked views (%d)" % ["▾" if _locked_open else "▸", count])
	_locked_toggle.pressed.connect(func():
		_locked_open = not _locked_open
		_locked_box.visible = _locked_open
		_locked_toggle.text = "%s Locked views (%d)" % ["▾" if _locked_open else "▸", count])
	for id in locked:
		_add_view_row(_locked_box, id, sim.view_info(id), group)


## Adds a layer over every view to the view list: a check box `name` (state from `is_on`, changes to
## `toggled(bool)`); `extra(row)` may add controls to its row.
func add_overlay(name: String, tooltip: String, is_on: Callable, toggled: Callable, extra := Callable()) -> void:
	_overlays.append({"name": name, "tooltip": tooltip, "is_on": is_on, "toggled": toggled, "extra": extra})
	_overlays.sort_custom(func(a, b): return OVERLAYS.find(a["name"]) < OVERLAYS.find(b["name"]))
	_refresh_selector()


func _add_overlays() -> void:
	if _overlays.is_empty():
		return
	Style.rule(_selector, Style.HAIRLINE, Style.RULE)
	Style.text(_selector, "Over the map", "kicker")
	for o in _overlays:
		var row := HBoxContainer.new()
		_selector.add_child(row)
		var box := CheckBox.new()
		box.text = o["name"]
		box.tooltip_text = o["tooltip"]
		box.focus_mode = Control.FOCUS_NONE
		box.add_theme_font_size_override("font_size", 13)
		box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		box.button_pressed = o["is_on"].call()
		box.toggled.connect(o["toggled"])
		row.add_child(box)
		if o["extra"].is_valid():
			o["extra"].call(row)


func _add_view_row(parent: Control, id: String, info: Dictionary, group: ButtonGroup, is_new := false) -> void:
	var row := VBoxContainer.new()
	row.add_theme_constant_override("separation", 0)
	parent.add_child(row)
	var line := HBoxContainer.new()
	row.add_child(line)
	var button := Button.new()
	button.text = Style.units(info["name"])
	button.toggle_mode = true
	button.button_group = group
	button.button_pressed = id == current
	button.disabled = info["locked"]
	button.alignment = HORIZONTAL_ALIGNMENT_LEFT
	button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	button.clip_text = true
	button.theme_type_variation = "QuietButton"
	button.tooltip_text = _tooltip(info)
	button.pressed.connect(select_view.bind(id))
	line.add_child(button)
	if is_new:
		var tag := Style.text(line, "new", "kicker")
		tag.tooltip_text = "Opened by your research: look at it once to file it under More views."
		tag.mouse_filter = Control.MOUSE_FILTER_STOP
	var pips := _label(line, _pips(info["level"], info["max_level"]), 11, LOCKED_TEXT if info["locked"] else DIM_TEXT)
	# A fixed width keeps the view buttons aligned whatever the number of levels.
	pips.custom_minimum_size = Vector2(36, 0)
	pips.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	pips.tooltip_text = _tooltip(info)
	pips.mouse_filter = Control.MOUSE_FILTER_STOP
	if info["locked"]:
		_label(row, "  " + info["needs"], 12, LOCKED_TEXT, true)
	_buttons[id] = button


func _tooltip(info: Dictionary) -> String:
	var text: String = info["description"]
	if info["locked"]:
		return "%s\nLocked: %s" % [text, info["needs"]]
	text += "\nDetail level %d of %d: %s\n%s" % [info["level"], info["max_level"], info["level_name"], info["level_note"]]
	if info["needs"] != "":
		text += "\nNext level %s" % info["needs"]
	return text


func _apply_frame() -> void:
	var info: Dictionary = sim.view_info(current)
	var frame: Dictionary = sim.view_frame(current)
	var width: int = frame["width"]
	var height: int = frame["height"]
	var cells := Image.create_from_data(width, height, false, Image.FORMAT_RGBAF, (frame["cells"] as PackedFloat32Array).to_byte_array())
	terrain_material.set_shader_parameter("view_cells", ImageTexture.create_from_image(cells))
	var palette: PackedFloat32Array = frame["palette"]
	if palette.size() == 256 * 3:
		var image := Image.create_from_data(256, 1, false, Image.FORMAT_RGBF, palette.to_byte_array())
		terrain_material.set_shader_parameter("palette", ImageTexture.create_from_image(image))
	# The ramp of the design palette (style.gd VIEW_RAMPS) for both the map and the legend.
	var legend: Dictionary = (frame["legend"] as Dictionary).duplicate()
	var ramp: PackedColorArray = Style.view_ramp(current, legend["ramp"])
	legend["ramp"] = ramp
	frame["legend"] = legend
	var mode := 0
	if current == "snow" and frame["level"] == 1:
		mode = 3
	elif info["categorical"]:
		mode = 2
	elif ramp.size() == 3:
		mode = 1
		terrain_material.set_shader_parameter("ramp_low", ramp[0])
		terrain_material.set_shader_parameter("ramp_mid", ramp[1])
		terrain_material.set_shader_parameter("ramp_high", ramp[2])
	terrain_material.set_shader_parameter("mode", mode)
	terrain_material.set_shader_parameter("selected_unit", selected_unit)
	_apply_rivers(frame)
	_fill_legend(info, frame, mode)


## Glacier ice of the current model state on the plain terrain (`UpstreamSim.ice_cover`): ice is
## visible from the ground, so every view draws it where it shows the terrain itself.
func _apply_ice() -> void:
	var ice: PackedFloat32Array = sim.ice_cover()
	var size := Vector2i(terrain.grid_size())
	if ice.size() != size.x * size.y or ice.is_empty():
		terrain_material.set_shader_parameter("has_ice", false)
		return
	var image := Image.create_from_data(size.x, size.y, false, Image.FORMAT_RF, ice.to_byte_array())
	terrain_material.set_shader_parameter("ice_cells", ImageTexture.create_from_image(image))
	terrain_material.set_shader_parameter("has_ice", true)


## River width and colour follow the flow only where the rivers view has values; elsewhere
## all reaches get the same neutral flow so that no true flow shows.
func _neutral_flow() -> float:
	return 3.0


func _apply_rivers(frame: Dictionary) -> void:
	var units: int = sim.unit_count()
	var flow := PackedFloat32Array()
	flow.resize(units)
	var show_values: bool = current == "rivers" and frame["level"] >= 2
	var values: PackedFloat32Array = frame["unit_value"]
	var kinds: PackedInt64Array = frame["unit_kind"]
	for u in units:
		var neutral := _neutral_flow()
		if show_values and kinds[u] >= 2 and not is_nan(values[u]):
			flow[u] = values[u]
		else:
			flow[u] = neutral
	var image := Image.create_from_data(units, 1, false, Image.FORMAT_RF, flow.to_byte_array())
	river_material.set_shader_parameter("unit_flow", ImageTexture.create_from_image(image))


## Shows or hides the legend (the build panel uses its place).
func set_legend_visible(shown: bool) -> void:
	_legend_hidden = not shown
	if _legend_panel != null:
		_legend_panel.visible = shown and _legend_wanted and not finding


func _fill_legend(info: Dictionary, frame: Dictionary, mode: int) -> void:
	var legend: Dictionary = frame["legend"]
	_legend_title.text = Style.units(legend["title"])
	if info["level"] > 0:
		_legend_level.text = Style.units(("Map view · detail %d of %d: %s" % [info["level"], info["max_level"], info["level_name"]]).to_upper())
	else:
		_legend_level.text = ""
	var statement: String = frame["statement"]
	if info["needs"] != "":
		statement += ("  " if statement != "" else "") + "Next level " + info["needs"] + "."
	_legend_statement.text = Style.units(statement)
	var history: Control = sites.history_control() if sites != null else null
	for child in _legend_body.get_children():
		_legend_body.remove_child(child)
		if child != history:
			child.queue_free()
	var ramp: PackedColorArray = legend["ramp"]
	if mode == 1 and ramp.size() == 3 and info["source"] in ["stations", "model", "static"]:
		var gradient := Gradient.new()
		gradient.colors = ramp
		gradient.offsets = PackedFloat32Array([0.0, 0.5, 1.0])
		var texture := GradientTexture1D.new()
		texture.gradient = gradient
		texture.width = 256
		var bar := TextureRect.new()
		bar.texture = texture
		bar.custom_minimum_size = Vector2(0, 12)
		bar.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		bar.stretch_mode = TextureRect.STRETCH_SCALE
		_legend_body.add_child(bar)
		var ends := HBoxContainer.new()
		_legend_body.add_child(ends)
		var low := _label(ends, legend["low"], 12)
		low.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_label(ends, legend["high"], 12)
	var classes: Array = legend["classes"]
	if mode == 2:
		var flow := HFlowContainer.new()
		flow.add_theme_constant_override("h_separation", 12)
		flow.add_theme_constant_override("v_separation", 2)
		_legend_body.add_child(flow)
		# A map of many classes (the geology of a country: 40 rock groups) shows the first ones and
		# folds the rest, so the legend does not cover the map.
		var shown := classes.size() if _legend_all or classes.size() <= LEGEND_CLASSES else LEGEND_CLASSES - 2
		for entry in classes.slice(0, shown):
			var row := HBoxContainer.new()
			flow.add_child(row)
			row.add_child(Swatch.new(Style.class_color(entry["color"]), 0.0))
			_label(row, entry["name"], 11).translation_context = current
		if classes.size() > LEGEND_CLASSES:
			var fold := Button.new()
			fold.flat = true
			fold.alignment = HORIZONTAL_ALIGNMENT_LEFT
			fold.focus_mode = Control.FOCUS_NONE
			fold.add_theme_font_size_override("font_size", 12)
			fold.text = "▾ Fewer classes" if _legend_all else "▸ All %d classes" % classes.size()
			fold.pressed.connect(func():
				_legend_all = not _legend_all
				_apply_frame.call_deferred())
			_legend_body.add_child(fold)
	# Key: the view's own key, else measured, estimated, unknown.
	var own_key: Array = legend.get("key", [])
	if not own_key.is_empty():
		var key := HFlowContainer.new()
		key.add_theme_constant_override("h_separation", 6)
		_legend_body.add_child(key)
		var mid: Color = ramp[1] if ramp.size() == 3 else Style.INK_3
		for entry in own_key:
			var hatch := float(entry["hatch"])
			key.add_child(Swatch.new(mid.lerp(Style.PAPER_DEEP, 0.6 * hatch), hatch))
			_label(key, entry["label"], 12)
	elif info["source"] in ["stations", "model", "qualitative"]:
		var key := HFlowContainer.new()
		key.add_theme_constant_override("h_separation", 6)
		_legend_body.add_child(key)
		var mid: Color = ramp[1] if ramp.size() == 3 else Style.INK_3
		key.add_child(Swatch.new(mid, 0.0))
		_label(key, "measured", 12)
		key.add_child(Swatch.new(mid.lerp(Style.PAPER_DEEP, 0.5), 0.8))
		_label(key, "estimated (hatching grows with the uncertainty)", 12)
		key.add_child(Swatch.new(Style.UNKNOWN, 1.0))
		_label(key, "unknown", 12)
	# The history control of the settlements and industry (sites.gd) in the water use view.
	if history != null and current == "water_use":
		_legend_body.add_child(history)
	_legend_wanted = info["level"] > 0 and current != "terrain"
	_legend_panel.visible = _legend_wanted and not _legend_hidden


func _refresh_markers() -> void:
	for child in _markers.get_children():
		child.queue_free()
	var shape := CylinderMesh.new()
	shape.top_radius = 0.0
	shape.bottom_radius = 0.5
	shape.height = 1.5
	for s in sim.stations():
		if s["unit"] < 0:
			continue
		var marker := MeshInstance3D.new()
		marker.mesh = shape
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.albedo_color = Style.ALERT if s["failed"] else Style.INK
		marker.material_override = material
		marker.position = Vector3(s["x"], s["y"] + 1.2, s["z"])
		marker.name = "Station%d" % s["id"]
		_markers.add_child(marker)


func _refresh_lakes() -> void:
	for child in _lakes.get_children():
		child.queue_free()
	for lake in sim.lake_surfaces():
		var disc := MeshInstance3D.new()
		var mesh := CylinderMesh.new()
		mesh.top_radius = lake["radius"]
		mesh.bottom_radius = lake["radius"]
		mesh.height = 0.15
		disc.mesh = mesh
		var material := StandardMaterial3D.new()
		material.albedo_color = Color(Style.RAMP_WATER[1], 0.9)
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		disc.material_override = material
		disc.position = Vector3(lake["x"], lake["y"] + 0.3, lake["z"])
		_lakes.add_child(disc)


func _refresh_inspector() -> void:
	for box in [_inspector_rows, _inspector_lead]:
		for child in box.get_children():
			box.remove_child(child)
			child.queue_free()
	terrain_material.set_shader_parameter("selected_unit", selected_unit)
	if not selected_site.is_empty() and sites != null:
		_refresh_site_inspector()
		return
	if selected_unit < 0:
		_inspector_kicker.text = "INSPECTOR"
		_inspector_title.text = "Nothing selected"
		_inspector_deck.text = "Click a unit, a town or a factory on the map."
		_inspector_source.text = ""
		return
	var info: Dictionary = sim.view_inspect(current, selected_unit)
	if info.is_empty():
		return
	var rows: Array = info["rows"]
	_inspector_kicker.text = Style.units(("%s · unit %d" % [info["title"], selected_unit]).to_upper())
	_inspector_title.text = Style.units(place_title(selected_unit))
	# The first row describes the unit (number, area, elevation): the deck under the headline.
	var first := 0
	_inspector_deck.text = ""
	if not rows.is_empty() and rows[0][0] == "Unit":
		# "3, 18 km2, mean elevation 845 m": the number is in the kicker already.
		var described := _plain(rows[0][1])
		var comma := described.find(", ")
		_inspector_deck.text = Style.units(described.substr(comma + 2) if comma > 0 and described.left(comma).is_valid_int() else described)
		first = 1
	_add_owner_banner(selected_unit)
	# The value of the view leads, as a figure with its source; terrain has none.
	if rows.size() > first and current != "terrain":
		_add_lead(_inspector_lead, rows[first][0], rows[first][1], info["kind"])
		first += 1
	_add_rows(rows.slice(first))
	if current == "sediment":
		var chart := sediment_chart(sim.sediment_history(selected_unit))
		if chart != null:
			Style.gap(_inspector_rows, Style.SPACE_2)
			_inspector_rows.add_child(chart)
	elif current == "wetlands":
		var peat := peat_chart(sim.peat_history(selected_unit))
		if peat != null:
			Style.gap(_inspector_rows, Style.SPACE_2)
			_inspector_rows.add_child(peat)
	elif current == "groundwater":
		var mar := recharge_chart(sim.recharge_history(selected_unit))
		if mar != null:
			Style.gap(_inspector_rows, Style.SPACE_2)
			_inspector_rows.add_child(mar)
	elif current == "rivers":
		var flash := flash_chart(sim.flash_day(selected_unit))
		if flash != null:
			Style.gap(_inspector_rows, Style.SPACE_2)
			_inspector_rows.add_child(flash)
	_inspector_source.text = Style.units("Source: " + _plain(info["source"]))
	if glance.is_valid():
		glance.call(_inspector_rows, selected_unit)


## Headline of a unit: its largest settlement (the inspector of the map names places, not
## numbers), else "Unit N"; a foreign unit adds its country.
func place_title(unit: int) -> String:
	var place: String = sites.place_of(unit) if sites != null else ""
	var title := "Unit %d" % unit
	if place.begins_with("near "):
		title += " " + place
	elif place != "":
		title = place
	if owner_of(unit) != "":
		title += ", %s" % owner_of(unit)
	return title


## Text for display: the plus-minus sign instead of "+-".
static func _plain(text: String) -> String:
	return text.replace(" +- ", " ± ").replace("+-", "±")


## The main value of the view: kicker with its name, the value as a figure (the uncertainty and
## any note after it in small type) and a badge with its source kind.
## Gives an inspector label the technical term behind it (GLOSSARY) as its tooltip.
func _explain(label: Control, name: String) -> void:
	var tip: String = GLOSSARY.get("%s:%s" % [current, name], "")
	if tip != "":
		label.tooltip_text = Style.units(tip)
		label.mouse_filter = Control.MOUSE_FILTER_STOP
		label.mouse_default_cursor_shape = Control.CURSOR_HELP


func _add_lead(parent: Control, name: String, value: String, kind: String) -> void:
	Style.gap(parent, Style.SPACE_1)
	_explain(Style.text(parent, name, "kicker"), name)
	var v := _plain(value)
	var main := v
	var rest := ""
	var paren := v.find(" (")
	if paren > 0:
		rest = v.substr(paren + 1)
		main = v.substr(0, paren)
	var pm := main.find(" ±")
	if pm > 0:
		rest = (main.substr(pm + 1) + " " + rest).strip_edges()
		main = main.substr(0, pm)
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", Style.SPACE_2)
	parent.add_child(line)
	# Numbers stay in the readable face; a long value in a smaller size.
	var figure := Style.text(line, main, "figure", true)
	if main.length() > 18:
		figure.add_theme_font_size_override("font_size", 19)
	figure.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var badge := _badge(kind)
	if badge != null:
		badge.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		line.add_child(badge)
	if rest != "":
		Style.text(parent, rest, "small", true)
	Style.gap(parent, Style.SPACE_2)


## Source badge of a value: measured is printed solid, an estimate outlined, unknown faint.
static func _badge(kind: String) -> Control:
	var words := {"measured": "MEASURED", "estimated": "ESTIMATE", "model estimate": "MODEL", "not known": "NOT KNOWN"}
	if not words.has(kind):
		return null
	var panel := PanelContainer.new()
	var color := Style.PAPER
	var box: StyleBox
	if kind == "measured":
		box = Style.ink_box(Style.INK, Style.INK, 1.0, Style.InkBox.Edge.ALL, 3, true)
	else:
		color = Style.INK_2 if kind != "not known" else Style.INK_3
		box = Style.ink_box(Color.TRANSPARENT, color, 1.0, Style.InkBox.Edge.ALL, 3)
	box.content_margin_left = 6
	box.content_margin_right = 6
	panel.add_theme_stylebox_override("panel", box)
	Style.text(panel, words[kind], "kicker", false, color)
	return panel


## Ruled table of [name, value] rows.
func _add_rows(rows: Array) -> void:
	for pair in rows:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", Style.SPACE_2)
		_inspector_rows.add_child(row)
		var name_label := Style.text(row, pair[0], "label")
		name_label.custom_minimum_size = Vector2(118, 0)
		_explain(name_label, pair[0])
		name_label.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		Style.text(row, _plain(str(pair[1])), "body", true)
		Style.rule(_inspector_rows)


## A settlement or an industrial site: its register data, then what the active view shows of
## the unit it belongs to (the river at the discharge point for industry), with its source and
## uncertainty, so the player sees only what the view allows.
func _refresh_site_inspector() -> void:
	var site: Dictionary = sites.describe(selected_site)
	if site["title"] == "":
		return
	var rows: Array = site["rows"]
	var unit: int = site["unit"]
	var first := 0
	var kind := "Site"
	if not rows.is_empty() and rows[0][0] == "Kind":
		kind = str(rows[0][1])
		first = 1
	_inspector_kicker.text = Style.units(("%s · unit %d" % [kind, unit]).to_upper())
	_inspector_title.text = Style.units(site["title"])
	_inspector_deck.text = ""
	_add_owner_banner(unit)
	if rows.size() > first:
		_add_lead(_inspector_lead, rows[first][0], str(rows[first][1]), "")
		first += 1
	_add_rows(rows.slice(first))
	if site.has("sparkline"):
		var line: Dictionary = site["sparkline"]
		_inspector_rows.add_child(population_chart(line["years"], line["values"], line["year"]))
	var source := "Source: " + _plain(str(site["source"]))
	var view_info: Dictionary = sim.view_info(current)
	if unit >= 0 and current != "terrain" and not view_info.is_empty() and not view_info["locked"]:
		var unit_info: Dictionary = sim.view_inspect(current, unit)
		if not unit_info.is_empty():
			Style.gap(_inspector_rows, Style.SPACE_3)
			Style.text(_inspector_rows, "%s · unit %d" % [view_info["name"], unit], "kicker")
			Style.rule(_inspector_rows, Style.HAIRLINE, Style.INK)
			_add_rows(unit_info["rows"])
			source += "\n%s: %s" % [view_info["name"], _plain(unit_info["source"])]
	_inspector_source.text = Style.units(source)


## Opens the inspector on a settlement or industrial site (`{kind, index}` from sites.gd).
func select_site(hit: Dictionary) -> void:
	selected_site = hit
	if sites != null:
		sites.select(hit)
	if not hit.is_empty() and sites != null:
		selected_unit = sites.describe(hit)["unit"]
		layout.show_page("Inspector")
	terrain_material.set_shader_parameter("selected_unit", selected_unit)
	_focus_selection()
	_refresh_inspector()


func select_unit(unit: int) -> void:
	selected_site = {}
	if sites != null:
		sites.select({})
	selected_unit = unit
	if unit >= 0:
		layout.show_page("Inspector")
	_focus_selection()
	_refresh_inspector()


# ---------------------------------------------------------------------------------------------
# Focus
# ---------------------------------------------------------------------------------------------

## Puts `units` in focus (empty: none): the rest of the map fades by `strength` (style.gd
## FOCUS_DIM for a story, less for the selected unit), the focus units get an ink outline, and
## with a `line` a callout names the place. The fade runs once, when the focus changes.
func set_focus(units: PackedInt32Array, kicker := "", line := "", strength := Style.FOCUS_DIM) -> void:
	focus_units = units
	_focus_caption = [kicker, line]
	var n: int = sim.unit_count()
	var image := Image.create(maxi(n, 1), 1, false, Image.FORMAT_RF)
	for u in units:
		if u >= 0 and u < n:
			image.set_pixel(u, 0, Color.RED)  # data: the unit is foreign / in focus
	var texture := ImageTexture.create_from_image(image)
	for m in [terrain_material, river_material]:
		m.set_shader_parameter("focus_units", texture)
		m.set_shader_parameter("has_focus", not units.is_empty())
	var target := 0.0 if units.is_empty() else strength
	if _focus_tween != null:
		_focus_tween.kill()
	if OS.get_environment("UPSTREAM_SCREENSHOT") != "" or units.is_empty():
		_set_focus_amount(target)
	else:
		_set_focus_amount(0.0)
		_focus_tween = create_tween()
		_focus_tween.tween_method(_set_focus_amount, 0.0, target, 0.35).set_trans(Tween.TRANS_SINE)
	_callout.set_text(kicker, line)
	_callout.visible = not units.is_empty() and line != ""


## The search for regions (analysis.gd) colours the map: `severity` per unit (0: no match, else to 1) and
## `unknown` 1 where the value is not known. While it is on, a selected unit gets its outline only, so the
## found regions stay in colour, and the legend of the view gives way. The Economy window (economy.gd) colours the
## states in the same way: `by` names who colours the map, with a `ramp` of its own; the last one wins, and only
## that one can end it (`find_changed` tells the others). A `ramp` of four colours is a scale of four steps, and
## `groups` the region that a unit counts to (from 0, below 0 none): a thin line runs between two of them (danger_map.gd).
func set_find(severity: PackedFloat32Array, unknown: PackedByteArray, on: bool, by := "search", ramp: Array = Style.RAMP_FIND, areas: Texture2D = null) -> void:
	if not on and by != _find_by:
		return
	var was := finding
	finding = on
	_find_by = by
	for i in ramp.size():
		terrain_material.set_shader_parameter(["find_low", "find_mid", "find_high", "find_top"][i], ramp[i])
	terrain_material.set_shader_parameter("find_steps", ramp.size() == 4)
	terrain_material.set_shader_parameter("has_find", on)
	terrain_material.set_shader_parameter("find_areas", areas)
	terrain_material.set_shader_parameter("has_find_areas", areas != null)
	if on:
		var image := Image.create(maxi(severity.size(), 1), 1, false, Image.FORMAT_RGBF)
		for u in severity.size():
			image.set_pixel(u, 0, Color(severity[u], float(unknown[u]), 0.0))  # ink: data
		terrain_material.set_shader_parameter("find_units", ImageTexture.create_from_image(image))
	if was != on:
		_focus_selection()
		_legend_panel.visible = _legend_wanted and not _legend_hidden and not finding
	find_changed.emit(by)


func clear_focus() -> void:
	set_focus(PackedInt32Array())


func _set_focus_amount(amount: float) -> void:
	_focus_amount = amount
	terrain_material.set_shader_parameter("focus_dim", amount)
	river_material.set_shader_parameter("focus_dim", amount)


## The selected unit is the focus while nothing else is (a light fade, no callout).
func _focus_selection() -> void:
	if selected_unit >= 0 and not finding:
		set_focus(PackedInt32Array([selected_unit]), "", "", Style.FOCUS_DIM * 0.55)
	else:
		clear_focus()


## The unit of every display cell (`unit.u16` of the package) for the focus outline.
func _load_unit_cells() -> void:
	var grid := Vector2i(terrain.grid_size())
	var bytes := FileAccess.get_file_as_bytes(DataPaths.package_dir().path_join("unit.u16"))
	if bytes.size() != grid.x * grid.y * 2:
		return
	_unit_bytes = bytes
	_unit_grid = grid
	var image := Image.create_from_data(grid.x, grid.y, false, Image.FORMAT_RG8, bytes)
	terrain_material.set_shader_parameter("unit_cells", ImageTexture.create_from_image(image))
	terrain_material.set_shader_parameter("has_unit_cells", true)


## Middle of the display cells of `units` on the ground (sampled on a coarse lattice for large
## grids); `Vector3(INF, ...)` when unknown.
func focus_point(units: PackedInt32Array) -> Vector3:
	if _unit_bytes.is_empty() or units.is_empty():
		return Vector3(INF, INF, INF)
	if _unit_sums.is_empty():
		_sum_units()
	var sum := Vector2.ZERO
	var count := 0.0
	for u in units:
		if u >= 0 and u < _unit_sums.size():
			sum += Vector2(_unit_sums[u].x, _unit_sums[u].y)
			count += _unit_sums[u].z
	if count == 0.0:
		return Vector3(INF, INF, INF)
	var c := sum / count
	return Vector3(c.x, sim.ground_height(c.x, c.y), c.y)


## One pass over the map for the middle of every unit.
func _sum_units() -> void:
	_unit_sums.resize(sim.unit_count())
	var stride := maxi(1, int(sqrt(float(_unit_grid.x * _unit_grid.y) / 400000.0)))
	for z in range(0, _unit_grid.y, stride):
		for x in range(0, _unit_grid.x, stride):
			var u := _unit_bytes.decode_u16((z * _unit_grid.x + x) * 2)
			if u < _unit_sums.size():
				_unit_sums[u] += Vector3(x + 0.5, z + 0.5, 1.0)


func _process(_delta: float) -> void:
	if _hover_dirty:
		_hover_dirty = false
		var unit := _pick(_hover_position) if _hover_position.x >= 0.0 else -1
		if unit != hover_unit:
			hover_unit = unit
			hover_changed.emit(unit)
	if _callout != null and _callout.visible and camera != null:
		# The callout points at the first unit of the focus (the worst or largest one).
		var p := focus_point(focus_units.slice(0, 1))
		if p.is_finite() and not camera.is_position_behind(p):
			_callout.place(camera.unproject_position(p), layout.free_rect())


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion and (event as InputEventMouseMotion).button_mask == 0:
		_hover_position = (event as InputEventMouseMotion).position
		_hover_dirty = true
		return
	if camera == null or not event is InputEventMouseButton:
		return
	var button := event as InputEventMouseButton
	if button.button_index != MOUSE_BUTTON_LEFT:
		return
	if button.pressed:
		_press_position = button.position
	elif button.position.distance_to(_press_position) < 5.0:
		var ground := _ground_point(button.position)
		var hit: Dictionary = sites.pick(ground) if sites != null and ground.is_finite() else {}
		if not hit.is_empty():
			select_site(hit)
		else:
			select_unit(_pick(button.position))
		ground_clicked.emit(Vector2(ground.x, ground.z))


## Point of the terrain surface under a screen position (marches the camera ray down);
## `Vector3(INF, INF, INF)` when the ray misses.
func _ground_point(screen: Vector2) -> Vector3:
	var origin := camera.project_ray_origin(screen)
	var direction := camera.project_ray_normal(screen)
	# A wide view has its camera far back: start above the highest ground.
	var t := maxf(0.0, (origin.y - 80.0) / maxf(-direction.y, 0.01))
	var step := 0.4
	var end := t + 700.0
	while t < end:
		var p := origin + direction * t
		if p.y <= terrain_height(p.x, p.z):
			return p
		t += step
	return Vector3(INF, INF, INF)


## Unit under a screen position.
func _pick(screen: Vector2) -> int:
	var p := _ground_point(screen)
	if not p.is_finite():
		return -1
	return sim.unit_at_cell(int(floor(p.x)), int(floor(p.z)))


func terrain_height(x: float, z: float) -> float:
	return sim.ground_height(x, z)
