extends Node3D
## Energy in the front end: the plant symbols of the Hydropower map view and the Energy window
## (the electricity mix of the season, hydropower and its rivers, emissions and the energy laws).
## All figures come from the Rust extension (`UpstreamSim.hydro_markers`,
## `UpstreamActions.energy_status`); the rules are in `sim/upstream-game/src/energy.rs`,
## `sim/upstream-godot/src/hydro.rs` and `docs/modules/hydropower.md`.

const Language := preload("res://scripts/language.gd")
const Style := preload("res://scripts/style.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const Chart := preload("res://scripts/chart.gd")
const Regions := preload("res://scripts/energy_regions.gd")
const VIEW := "hydropower"
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const WARN := Style.CAUTION
const SEASONS := ["winter", "spring", "summer", "autumn"]
const WARM := [1, 2, 3]  # seasons that can have days for cooling
## Symbol colours by the class of `hydro_views::class_of`: ink for a working plant, the caution
## colour for a stressed river, the faint ink for a plant not yet running.
const CLASS_COLORS := [Style.INK, Style.INK, Style.CAUTION, Style.CAUTION, Style.INK_3, Style.INK, Style.INK]

var sim  # UpstreamSim
var api  # UpstreamActions or null
var views  # views.gd
var regions := Regions.new()  # federal states and borders
var _key := ""
var _labels: Array[Label3D] = []  # plant names handed to the map label placement (sites.gd)


func setup(p_sim, p_api, p_views, layout) -> void:
	sim = p_sim
	api = p_api
	views = p_views
	name = "PlantSymbols"
	regions.setup(api, views, layout)
	refresh()


func _process(_delta: float) -> void:
	# Rebuild the symbols when the view or the season changes.
	var key := "%s|%s" % [views.current, str(sim.current_date())]
	if key != _key:
		refresh()


## Plant symbols in the Hydropower view: an ink disc on a paper ring, its radius growing with the
## square root of the capacity; storage plants carry a second ring; the largest plants are named.
func refresh() -> void:
	var key := "%s|%s" % [views.current, str(sim.current_date())]
	if key != _key:
		regions.refresh()
	_key = key
	var sites = views.sites
	for label in _labels:
		if sites != null and is_instance_valid(label):
			sites.remove_map_label(label)
	_labels.clear()
	for child in get_children():
		child.queue_free()
	if views.current != VIEW:
		return
	var markers: Array = sim.hydro_markers()
	Language.add_place_names(markers.map(func(m): return str(m["name"])))
	var largest: Array = markers.duplicate()
	largest.sort_custom(func(a, b): return a["mw"] > b["mw"])
	# The largest plants are named, but a plant close to a larger named one stays unnamed, so the
	# labels of a dense valley (the Tyrol and Vorarlberg groups) do not overprint each other. The
	# gap scales with the map, as the labels keep their size on screen.
	var lo := Vector2(INF, INF)
	var hi := Vector2(-INF, -INF)
	for m in markers:
		lo = Vector2(minf(lo.x, m["x"]), minf(lo.y, m["z"]))
		hi = Vector2(maxf(hi.x, m["x"]), maxf(hi.y, m["z"]))
	var gap := Vector2(0.14, 0.05) * maxf(hi.x - lo.x, hi.y - lo.y)
	var named := {}
	var spots: Array[Vector2] = []
	for m in largest:
		if spots.size() >= 12:
			break
		var at := Vector2(m["x"], m["z"])
		var apart := true
		for s in spots:
			if absf(s.x - at.x) < gap.x and absf(s.y - at.y) < gap.y:
				apart = false
				break
		if apart:
			spots.append(at)
			named[m["name"] + str(m["unit"])] = true
	var paper := StandardMaterial3D.new()
	paper.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	paper.albedo_color = Style.PAPER
	for m in markers:
		var r := clampf(0.45 * sqrt(float(m["mw"])), 0.9, 7.0)
		var ink := StandardMaterial3D.new()
		ink.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		ink.albedo_color = CLASS_COLORS[clampi(int(m["class"]), 0, CLASS_COLORS.size() - 1)]
		var root := Node3D.new()
		root.position = Vector3(m["x"], m["y"] + 1.6, m["z"])
		root.name = "Plant%d_%d" % [m["unit"], get_child_count()]
		add_child(root)
		root.add_child(_disc(r + 0.35, 0.12, paper))
		var core := _disc(r, 0.2, ink)
		core.position.y = 0.06
		root.add_child(core)
		if int(m["class"]) in [1, 3]:
			# Storage plants: a paper ring inside the ink disc.
			var ring := _disc(0.55 * r, 0.24, paper)
			ring.position.y = 0.08
			root.add_child(ring)
			var dot := _disc(0.3 * r, 0.28, ink)
			dot.position.y = 0.1
			root.add_child(dot)
		if named.has(m["name"] + str(m["unit"])):
			var label := Label3D.new()
			label.text = Style.units("%s %.0f MW" % [m["name"], m["mw"]])
			# Hand lettering on a paper halo, as the place names of the map (sites.gd).
			label.font = Style.font("hand_bold")
			label.font_size = 26
			label.fixed_size = true
			label.pixel_size = 0.0009
			label.modulate = Style.INK
			label.outline_modulate = Color(Style.PAPER, 0.92)
			label.outline_size = 8
			label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
			label.no_depth_test = true
			label.render_priority = 20
			label.outline_render_priority = 19
			label.position = Vector3(0.0, r + 1.8, 0.0)
			root.add_child(label)
			if sites != null:
				# Placed with the place names: a plant name gives way to none but a hovered site, and
				# hides where it would overprint a placed label (the dense Alpine valleys).
				sites.add_map_label(label, 1e8 + float(m["mw"]))
				label.font = Style.font("hand_bold")
				_labels.append(label)


func _disc(radius: float, height: float, material: Material) -> MeshInstance3D:
	var mesh := CylinderMesh.new()
	mesh.top_radius = radius
	mesh.bottom_radius = radius
	mesh.height = height
	mesh.radial_segments = 24
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	return node


func _label(parent: Control, text: String, font_size := 13, color := TEXT, wrap := true) -> Label:
	return Style.label_sized(parent, text, font_size, color, wrap)


func _row(parent: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	return row


func _cell(row: Control, text: String, width: float, color := TEXT) -> Label:
	var l := _label(row, text, 12, color, false)
	l.custom_minimum_size = Vector2(width, 0)
	return l


## Whether the energy section belongs in the season report: the player moved the mix or the
## rivers (a carbon price, a hydropower law, own plants, the programme). The historic state of the
## rivers below the plants is not news (progressive disclosure: a passive season says nothing
## about energy); it is in the Hydropower view and the Energy window.
static func matters(e: Dictionary) -> bool:
	if not e.get("available", false) or not e.has("mix"):
		return false
	var m: Dictionary = e["mix"]
	var h: Dictionary = e.get("hydro", {})
	return absf(m["power"] - m["power_base"]) > 0.005 or m["carbon_price"] > 0.0 \
		or h.get("player", 0.0) > 0.0 or h.get("loss_share", 0.0) > 0.0 \
		or e.get("programme_gwh_year", 0.0) > 0.0 \
		or e.get("park_wind_gwh", 0.0) + e.get("park_solar_gwh", 0.0) > 0.0


## Briefs of the energy section of the season report: [kicker, headline, deck].
static func briefs(e: Dictionary) -> Array:
	var out := []
	if not matters(e):
		return out
	var m: Dictionary = e["mix"]
	var h: Dictionary = e.get("hydro", {})
	var delta: float = m["power"] - m["power_base"]
	out.append(["ENERGY", "Power plants emitted %.2f Mt CO2" % m["power"],
		"%+.2f Mt against the path without your energy policy; hydropower gave %.0f GWh of %.0f GWh consumed." % [delta, m["hydro"], m["demand"]]])
	if h.get("river_stress", 0.0) >= 0.2:
		out.append(["RIVERS", "Rivers below the plants under strain",
			"%.0f %% of the days at diversions and storage plants left too little water or too much peaking." % (100.0 * h["river_stress"])])
	if h.get("loss_share", 0.0) > 0.0:
		out.append(["HYDROPOWER", "The hydropower laws cost %.1f %% of the output" % (100.0 * h["loss_share"]),
			"Residual flow and the peaking limit keep the rivers alive; the utilities count the loss."])
	return out


## Briefs of the season report on the ecological status: one when reaches improved and one
## when reaches declined in the last season (nothing otherwise): [kicker, headline, deck, worse,
## units].
static func river_briefs(eco: Dictionary) -> Array:
	var out := []
	if not eco.get("available", false):
		return out
	var up: PackedInt64Array = eco.get("improved", PackedInt64Array())
	var down: PackedInt64Array = eco.get("declined", PackedInt64Array())
	var good := "%.0f %% of your river length is now in good or better ecological status." % (100.0 * eco.get("good_share", 0.0))
	if not down.is_empty():
		out.append(["RIVERS", "The status of %d reach%s fell" % [down.size(), "" if down.size() == 1 else "es"], good + " The Ecology view names what limits each reach.", true, down])
	if not up.is_empty():
		out.append(["RIVERS", "The status of %d reach%s rose" % [up.size(), "" if up.size() == 1 else "es"], good, false, up])
	return out


## Rivers section of the Energy window: the ecological status of the player's rivers over the
## seasons (share of the river length in good or better, moderate, poor or bad status).
func _rivers(body: VBoxContainer) -> void:
	var eco: Dictionary = api.ecology_status()
	if not eco.get("available", false):
		return
	body.add_child(HSeparator.new())
	_label(body, "Rivers", 15)
	if not eco.has("good_share"):
		_label(body, "The ecological status is scored once a season has passed.", 12, DIM_TEXT)
		return
	var start: float = eco["start_good_share"]
	var since := "" if start < 0.0 else " (%+.0f points since the first year)" % (100.0 * (eco["good_share"] - start))
	_label(body, "%.0f %% of your river length is in good or better ecological status%s; the Ecology view shows each reach and what limits it. Residual flow, the peaking limit, fish passes and reconnected floodplains raise it, water use, new plants and warming lower it." % [100.0 * eco["good_share"], since], 12, TEXT)
	var h: Dictionary = eco["history"]
	if h["t"].size() >= 2:
		var chart := Chart.new("Year", "River length by ecological status", "% of the length", 140.0)
		chart.add_line(h["t"], h["good"], Style.SERIES_MODEL, "Good or better", 2.0)
		chart.add_line(h["t"], h["moderate"], Style.SERIES_COMPARE, "Moderate", 1.5)
		chart.add_line(h["t"], h["poor"], Style.SERIES_WARM, "Poor or bad", 2.0)
		chart.end_labels = true
		body.add_child(chart)


## Fills the Energy window. `panels` is action_panels.gd.
func fill(panels, body: VBoxContainer) -> void:
	if api == null:
		_label(body, "Energy needs the player actions of the package.", 12, DIM_TEXT)
		return
	var e: Dictionary = api.energy_status()
	if not e.get("available", false):
		_label(body, "This region has no energy record.", 12, DIM_TEXT)
		return
	_label(body, "Hydropower comes from the simulated rivers; wind, solar, biomass, thermal plants and imports fill the rest of the consumption. Thermal plants and imports take up what hydropower and the wind and solar programme do not deliver. The national inventory counts the emissions of the thermal plants, not those of the imports.", 12, DIM_TEXT)
	if not e.has("mix"):
		_label(body, "The mix is computed when the first season has been played.", 12, DIM_TEXT)
		return
	var m: Dictionary = e["mix"]
	var h: Dictionary = e.get("hydro", {})
	_label(body, "Last season (%s %d)" % [SEASONS[int(m["season"])], m["year"]], 15)
	var rows := [
		["Consumption", m["demand"], "domestic consumption with the energy sector and the losses"],
		["Hydropower", m["hydro"], "simulated; %.0f GWh without your hydropower decisions" % m["hydro_ref"]],
		["Wind and solar", m["wind_solar"], ("with %.0f GWh a year from your programme" % e.get("programme_gwh_year", 0.0)) if e.get("programme_gwh_year", 0.0) >= 0.5 else ""],
		["of it your wind parks", e.get("park_wind_gwh", 0.0), "%.0f MW" % e.get("park_wind_mw", 0.0)],
		["of it your solar parks", e.get("park_solar_gwh", 0.0), "%.0f MW" % e.get("park_solar_mw", 0.0)],
		["Biomass and waste", m["biomass"], ""],
		["Thermal plants", m["thermal"], "coal and lignite %.0f %%, gas %.0f %% of the fuel" % [100.0 * m["coal_share"], 100.0 * m["gas_share"]]],
		["Net imports", m["net_imports"], "the country exported" if m["net_imports"] <= -0.5 else ""],
	]
	var idle := PackedStringArray()
	for r in rows:
		if r[0].begins_with("of it") and absf(r[1]) < 0.05:
			continue
		if r[0] != "Consumption" and not r[0].begins_with("of it") and absf(r[1]) < 0.5:
			idle.append(str(r[0]).to_lower())
			continue
		var row := _row(body)
		_cell(row, r[0], 200)
		_cell(row, "%.0f GWh" % r[1], 110)
		_cell(row, r[2], 420, DIM_TEXT)
		if r[0] == "Consumption" and int(m["season"]) in WARM:
			var cooling := _row(body)
			_cell(cooling, "of it cooling on hot days", 200)
			ClassMark.add(cooling, "hot_day_demand")
	var price := "no carbon price" if m["carbon_price"] <= 0.0 else "carbon price %.0f EUR per tonne" % m["carbon_price"]
	if not idle.is_empty():
		_label(body, "Nothing this season from %s." % " or ".join(idle), 11, DIM_TEXT)
	var imports := "; imports carried %.2f Mt abroad" % m["import_mt"] if m["import_mt"] >= 0.005 else ""
	_label(body, "Power plants emitted %.2f Mt CO2 (%.2f Mt without your energy policy)%s. Electricity costs %.0f %% of the reference price (%s); renewables covered %.0f %% of the consumption." % [
		m["power"], m["power_base"], imports, 100.0 * m["price_index"], price, 100.0 * m["renewable_share"]], 12, TEXT)
	if not h.is_empty():
		# Only the parts that delivered: a map without plants does not list four zeros.
		var parts := PackedStringArray()
		for p in [["the plants of this map", h["package"]], ["small hydropower", h["small"]], ["the rest of the country", h["rest"]], ["your plants", h["player"]]]:
			if p[1] >= 0.5:
				parts.append("%s %.0f GWh" % p)
		var text := ""
		if parts.size() > 1:
			text = "Hydropower %.0f GWh: %s." % [h["national"], ", ".join(parts)]
		if h["loss_share"] >= 0.0005:
			text += " The hydropower laws cost %.1f %% of the output." % (100.0 * h["loss_share"])
		if h["package"] + h["player"] >= 0.5:
			text += " %.0f %% of the days at diversions and storage plants left their river in poor state." % (100.0 * h["river_stress"])
		if text != "":
			_label(body, text.strip_edges(), 12, DIM_TEXT)
	var hist: Dictionary = e["history"]
	if hist["t"].size() >= 2:
		var chart := Chart.new("Year", "Electricity by source", "GWh per season", 170.0)
		chart.add_line(hist["t"], hist["demand"], Style.INK, "Consumption", 1.5)
		chart.add_line(hist["t"], hist["hydro"], Style.SERIES_MODEL, "Hydropower", 2.0)
		chart.add_line(hist["t"], hist["thermal"], Style.SERIES_WARM, "Thermal plants", 2.0)
		chart.add_line(hist["t"], hist["wind_solar"], Style.SERIES_EXTRA, "Wind and solar", 2.0)
		chart.add_line(hist["t"], hist["net_imports"], Style.SERIES_COMPARE, "Net imports", 1.5)
		chart.end_labels = true
		body.add_child(chart)
		var em := Chart.new("Year", "Emissions of the power plants", "Mt CO2 per season", 130.0)
		em.add_line(hist["t"], hist["power_base_mt"], Style.SERIES_COMPARE, "Without your energy policy", 1.5)
		em.add_line(hist["t"], hist["power_mt"], Style.SERIES_PLAYER, "With your policy", 2.0)
		em.end_labels = true
		body.add_child(em)
	regions.fill(panels, body)
	_label(body, "The energy laws (carbon price, residual flow, peaking limit, wind and solar programme) are in the Law window, section Energy and hydropower; new plants, upgrades and pumped storage are build tools.", 11, DIM_TEXT)
	_rivers(body)
