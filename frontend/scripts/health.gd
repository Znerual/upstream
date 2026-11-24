extends Node3D
## Public health in the front end: the epidemic markers of the Health map view and the Health
## window (epidemic status under the fog of knowledge, the measures, the health research and the
## border health checks with the neighbours). All figures come from the Rust extension
## (`UpstreamSim.health_markers`, `UpstreamActions.health_status`); the rules are in Rust
## (`sim/upstream-godot/src/health_view.rs`, `actions/health.rs`).

const Style := preload("res://scripts/style.gd")
const VIEW := "health"
const MARKER_COLOR := Color(0.86, 0.12, 0.14)
const RING_COLOR := Color(1.0, 0.97, 0.95)
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const GOOD := Style.INK
const BAD := Style.ALERT
const WARN := Style.CAUTION

var sim  # UpstreamSim
var api  # UpstreamActions or null
var views  # views.gd
var _key := ""


func setup(p_sim, p_api, p_views) -> void:
	sim = p_sim
	api = p_api
	views = p_views
	name = "HealthMarkers"
	refresh()


func _process(_delta: float) -> void:
	# Rebuild the markers when the view or the season changes.
	var key := "%s|%s" % [views.current, str(sim.current_date())]
	if key != _key:
		refresh()


## Epidemic markers: a red cross on a light disc above every marked unit, shown in the Health
## view only.
func refresh() -> void:
	_key = "%s|%s" % [views.current, str(sim.current_date())]
	for child in get_children():
		child.queue_free()
	if views.current != VIEW:
		return
	var bar := BoxMesh.new()
	bar.size = Vector3(1.9, 0.35, 0.55)
	var disc := CylinderMesh.new()
	disc.top_radius = 1.45
	disc.bottom_radius = 1.45
	disc.height = 0.2
	var red := StandardMaterial3D.new()
	red.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	red.albedo_color = MARKER_COLOR
	var light := StandardMaterial3D.new()
	light.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	light.albedo_color = RING_COLOR
	for m in sim.health_markers():
		var root := Node3D.new()
		root.position = Vector3(m["x"], m["y"] + 2.4, m["z"])
		root.name = "Epidemic%d" % m["unit"]
		add_child(root)
		var back := MeshInstance3D.new()
		back.mesh = disc
		back.material_override = light
		root.add_child(back)
		for angle in [0.0, 90.0]:
			var arm := MeshInstance3D.new()
			arm.mesh = bar
			arm.material_override = red
			arm.position = Vector3(0.0, 0.2, 0.0)
			arm.rotation_degrees = Vector3(0.0, angle, 0.0)
			root.add_child(arm)


func _label(parent: Control, text: String, font_size := 13, color := TEXT, wrap := true) -> Label:
	var label := Label.new()
	# Headings (16 px and up) are set in the headline serif (style.gd type scale).
	if font_size >= 16:
		label.add_theme_font_override("font", Style.font("serif_bold"))
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	if wrap:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size = Vector2(100, 0)
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


func _row(parent: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	return row


func _cell(row: Control, text: String, width: float, color := TEXT, size := 12) -> Label:
	var l := _label(row, text, size, color, false)
	l.custom_minimum_size = Vector2(width, 0)
	l.clip_text = true
	return l


func _button(parent: Control, text: String, callback: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.add_theme_font_size_override("font_size", 12)
	b.pressed.connect(callback)
	parent.add_child(b)
	return b


func _heading(body: VBoxContainer, text: String) -> void:
	body.add_child(HSeparator.new())
	_label(body, text, 15, TEXT, false)


## Fills the Health window. `panels` is action_panels.gd (law window, refresh).
func fill(panels, body: VBoxContainer) -> void:
	if api == null:
		_label(body, "Public health needs the player actions of the package.", 12, DIM_TEXT)
		return
	var h: Dictionary = api.health_status()
	if h.is_empty():
		_label(body, "No campaign is loaded.", 12, DIM_TEXT)
		return
	_label(body, "Cholera spreads only when infected people arrive and the water or the hygiene fails. What you know depends on health surveillance: with it the cases of a season are known in that season; without it only the deaths, one season late.", 12, DIM_TEXT)

	_heading(body, "Situation")
	if h["declared"]:
		_label(body, "Cholera epidemic declared %d seasons ago; %.1f deaths per 100,000 reported since." % [h["seasons"], h["deaths_seen_per_100k"]], 13, BAD)
	else:
		_label(body, "No cholera epidemic is known.", 13, GOOD)
	var cases: float = h["cases_per_100k"]
	var deaths: float = h["deaths_per_100k"]
	if h["surveillance"]:
		_label(body, "Last season: %s cases and %s deaths per 100,000 (declaration at %.0f cases)." % [
			_rate(cases), _rate(deaths), h["epidemic_cases_per_100k"]], 12, TEXT)
	else:
		var registry := "Registry: no cholera deaths reported in the season before last." if deaths <= 0.0 else "Registry: %s cholera deaths per 100,000 in the season before last." % _rate(deaths)
		_label(body, "%s An epidemic is noticed at %.1f deaths per 100,000. Cases are not known without health surveillance." % [
			registry, h["notice_deaths_per_100k"]], 12, TEXT)
	var map_row := _row(body)
	_button(map_row, "Show the Health map", func():
		views.select_view(VIEW)
		refresh())

	_heading(body, "Measures")
	if h["law_id"] != "":
		_label(body, "Public-health law in force: %s. With the compliance reached, people meet %.0f %% of the waterborne pathogens they would meet without it. Change it in the Law window." % [
			api.policy_level_text(h["law_id"], h["law_level"]), 100.0 * h["exposure_multiplier"]], 12, TEXT)
	var law_row := _row(body)
	_button(law_row, "Open the Law window", func(): panels.open_window("law"))
	_label(body, "Healthcare: %.0f %% of the severe cases get effective treatment%s." % [
		100.0 * h["care_level"], " (oral rehydration)" if h["rehydration"] else ""], 12, TEXT)
	_label(body, "Disinfection: build a drinking-water treatment plant (Plant tool) where the supply is untreated; the simplest plant only chlorinates. People on their own wells are not reached.", 12, DIM_TEXT)

	_heading(body, "Health research")
	var wanted: PackedStringArray = h["nodes"]
	for e in panels.api.research_list():
		if not (e["id"] in wanted):
			continue
		var row := _row(body)
		_cell(row, e["name"], 300, TEXT)
		_cell(row, panels.controller.meur(e["cost_meur"]), 72, DIM_TEXT)
		var id: String = e["id"]
		if e["owned"]:
			_cell(row, "researched", 260, GOOD)
		elif e["in_progress"]:
			_cell(row, "in progress, %d seasons left" % e["seasons_left"], 260, WARN)
		elif e["planned"]:
			_button(row, "Queued (cancel)", func():
				api.unplan_research(id)
				panels.refresh())
		elif e["blocked"] != "":
			# Same wording as the research window: the year, or the missing prerequisite.
			var blocked: String = e["blocked"]
			var why := "not before %d" % e["earliest_year"] if blocked.begins_with("does not exist") else blocked
			var l := _cell(row, why, 260, DIM_TEXT, 11)
			l.tooltip_text = blocked
			l.mouse_filter = Control.MOUSE_FILTER_STOP
		else:
			_button(row, "Buy", func():
				var err: String = api.plan_research(id)
				if err != "":
					push_warning(err)
				panels.refresh())

	_heading(body, "Border health checks (treaty)")
	if h["treaty"] == "":
		_label(body, "The rules have no health-checks treaty.", 12, DIM_TEXT)
		return
	_label(body, "Screening at the border catches most imported cases from a neighbour. A proposal is answered at the end of the turn.", 12, DIM_TEXT)
	var head := _row(body)
	_cell(head, "Neighbour", 150, DIM_TEXT)
	_cell(head, "Cholera risk", 90, DIM_TEXT)
	_cell(head, "Now", 150, DIM_TEXT)
	_cell(head, "Treaty", 260, DIM_TEXT)
	for n in h["neighbours"]:
		var row := _row(body)
		_cell(row, n["name"], 150, TEXT)
		# Risk 0..1 of the country table as a bar (chance and size of outbreaks there).
		var risk: ProgressBar = panels._meter(n["risk"], 1.0, WARN, 90)
		risk.tooltip_text = "Cholera risk of %s: %.0f on a scale of 0 to 100 (chance and size of its outbreaks)." % [n["name"], 100.0 * n["risk"]]
		risk.mouse_filter = Control.MOUSE_FILTER_STOP
		row.add_child(risk)
		var outbreak: int = n["outbreak_seasons"]
		_cell(row, "outbreak (%d seasons)" % outbreak if outbreak > 0 else "no outbreak", 150, BAD if outbreak > 0 else DIM_TEXT)
		var nid: String = n["id"]
		if n["screening"] > 0.0:
			_cell(row, "in force, catches %.0f %%" % (100.0 * n["screening"]), 260, GOOD)
		elif n["proposed"]:
			_button(row, "Proposed (cancel)", func():
				api.unplan_health_checks(nid)
				panels.refresh())
		else:
			_button(row, "Propose", func():
				var err: String = api.plan_health_checks(nid)
				if err != "":
					push_warning(err)
				panels.refresh())


func _rate(v: float) -> String:
	if v < 0.0:
		return "not reported"
	return "%.1f" % v
