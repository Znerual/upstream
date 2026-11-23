extends SceneTree
## Headless smoke test: loads the extension and the package, advances a few seasons and
## checks the values. Run:
##   godot --headless --path frontend -s res://scripts/smoke.gd

const DataPaths := preload("res://scripts/data_paths.gd")
const SEASONS := 8
## The campaign starts in spring of the first forcing year; the package has Penman-Monteith
## PET and karst.


func _fail(message: String) -> int:
	printerr("SMOKE FAIL: ", message)
	return 1


func _init() -> void:
	quit(_run())


func _run() -> int:
	var dir := DataPaths.package_dir()
	print("package: ", dir)
	var terrain := UpstreamTerrain.new()
	var err: String = terrain.load(dir)
	if err != "":
		return _fail("terrain: " + err)
	print("grid: ", terrain.grid_size(), " cell ", terrain.cell_m(), " m, area ", terrain.area_km2(), " km2")
	var mesh: ArrayMesh = terrain.terrain_mesh()
	if mesh == null or mesh.get_surface_count() != 1:
		return _fail("terrain mesh has no surface")
	var arrays := mesh.surface_get_arrays(0)
	var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	print("terrain vertices: ", vertices.size(), " aabb ", mesh.get_aabb())
	if vertices.size() != terrain.grid_size().x * terrain.grid_size().y * 6:
		return _fail("unexpected vertex count")
	var unit_ids: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV2]
	if unit_ids.size() != vertices.size():
		return _fail("terrain mesh has no unit attribute (UV2)")
	var river_arrays := terrain.river_mesh(0.3).surface_get_arrays(0)
	print("river vertices: ", river_arrays[Mesh.ARRAY_VERTEX].size())
	var river_units: PackedVector2Array = river_arrays[Mesh.ARRAY_TEX_UV2]
	if river_units.size() != river_arrays[Mesh.ARRAY_VERTEX].size():
		return _fail("river mesh has no unit attribute (UV2)")
	print("outline vertices: ", terrain.outline_mesh(0.2, 0.1).surface_get_arrays(0)[Mesh.ARRAY_VERTEX].size())

	var sim := UpstreamSim.new()
	err = sim.load(dir)
	if err != "":
		return _fail("simulation: " + err)
	var units: int = sim.unit_count()
	var spin: Dictionary = sim.spinup()
	print("PET: ", sim.pet_method(), ", parameters: ", sim.params_source(), ", units: ", units,
		", groundwater: ", sim.has_groundwater(), ", outlet unit ", sim.outlet_unit(), ", start ", sim.current_date())
	print("spin-up: ", spin)
	if not spin["converged"]:
		return _fail("spin-up did not converge")
	if sim.pet_method() != "Penman-Monteith":
		return _fail("PET method is " + sim.pet_method())
	if sim.current_season() != "Spring":
		return _fail("campaign does not start in spring")
	# Rivers before the first season come from the spun-up state: all finite, the outlet
	# carries the most water.
	var start_flow: PackedFloat32Array = sim.unit_outflow()
	var outlet_flow: float = start_flow[sim.outlet_unit()]
	for q in start_flow:
		if is_nan(q) or q < 0.0 or q > outlet_flow + 1e-3:
			return _fail("river flow before the first season is implausible")
	if outlet_flow <= 0.0:
		return _fail("no river flow in the spun-up state")
	if sim.unit_spring().size() != units:
		return _fail("spring discharge has the wrong size")
	var spring_top := 0.0
	for q in sim.unit_spring():
		spring_top = maxf(spring_top, q)
	if sim.has_karst() and spring_top <= 0.0:
		return _fail("karst without any spring discharge")
	print("start state: outlet %.1f m3/s, largest spring %.3f m3/s" % [outlet_flow, spring_top])
	for v in unit_ids:
		if v.x >= units:
			return _fail("terrain mesh refers to unit %d of %d" % [v.x, units])
	if sim.unit_snow().size() != units or sim.unit_soil().size() != units or sim.unit_outflow().size() != units:
		return _fail("per-unit arrays have the wrong size")
	if sim.has_groundwater() and sim.unit_head().size() != units:
		return _fail("groundwater head has the wrong size")
	for i in SEASONS:
		var label := "%s %d" % [sim.current_season(), sim.current_year()]
		if not sim.advance_season():
			return _fail("advance_season returned false at " + label)
		var s: Dictionary = sim.last_season()
		print("%-12s P %6.1f (rain %5.1f snow %5.1f melt %5.1f rech %4.1f)  ET %6.1f  Q sim %6.1f  Q obs %6.1f mm (%5.1f / %5.1f m3/s) | snow %6.1f mm  soil %6.1f mm  head %5.2f m  balance %s mm | next %s" % [
			label, s["precipitation"], s["rain"], s["snowfall"], s["melt"], s["recharge"],
			s["evapotranspiration"], s["discharge"], s["observed_discharge"],
			s["mean_discharge"], s["mean_observed"], sim.catchment_snow(), sim.catchment_soil(),
			sim.catchment_head(), String.num_scientific(s["balance_error"]), sim.current_date()])
		if s["precipitation"] <= 0.0 or s["discharge"] < 0.0 or sim.daily_discharge().size() != s["days"]:
			return _fail("implausible season values at " + label)
		if absf(s["rain"] + s["snowfall"] - s["precipitation"]) > 1e-3 or s["melt"] < 0.0 or s["recharge"] < 0.0:
			return _fail("rain, snowfall, melt or recharge inconsistent at " + label)
		if sim.unit_spring().size() != units:
			return _fail("spring discharge has the wrong size at " + label)
		if absf(s["balance_error"]) > 1e-6:
			return _fail("water balance does not close at " + label)
		var flow: PackedFloat32Array = sim.unit_outflow()
		if absf(flow[sim.outlet_unit()] - s["mean_discharge"]) > 1e-3:
			return _fail("outlet outflow differs from the discharge series at " + label)
	var views_error := _check_views(sim, terrain)
	if views_error != "":
		return _fail(views_error)
	print("SMOKE OK")
	return 0


## Map views: locked views with their requirement, unlocking through nodes and stations, and
## the frame of a view (texture of the display grid, uncertainty, source kinds).
func _check_views(sim: UpstreamSim, terrain: UpstreamTerrain) -> String:
	var ids: PackedStringArray = sim.view_ids()
	if not ("terrain" in ids and "groundwater" in ids and "geology" in ids):
		return "view table lacks terrain, groundwater or geology"
	var cells: int = terrain.grid_size().x * terrain.grid_size().y
	var geology: Dictionary = sim.view_info("geology")
	if geology["level"] != 0 or not str(geology["needs"]).begins_with("needs: "):
		return "geology is not locked with a requirement: " + str(geology)
	var gw: Dictionary = sim.view_info("groundwater")
	if gw["level"] != 1 or gw["max_level"] != 4:
		return "groundwater without knowledge should be at level 1 of 4: " + str(gw)
	var frame: Dictionary = sim.view_frame("groundwater")
	if (frame["cells"] as PackedFloat32Array).size() != cells * 4:
		return "groundwater frame has the wrong size"
	if not (frame["unit_value"] as PackedFloat32Array).size() == sim.unit_count():
		return "frame has no per-unit values"
	for v in frame["unit_value"]:
		if not is_nan(v):
			return "groundwater level 1 leaks numbers"
	if sim.add_station("groundwater_well", 2) == "":
		return "a well was placed without the node that unlocks it"
	if sim.grant_node("groundwater_wells") != "" or sim.add_station("groundwater_well", 2) != "":
		return "cannot place a well after granting its node"
	sim.advance_season()
	gw = sim.view_info("groundwater")
	if gw["level"] != 2:
		return "a well should give level 2: " + str(gw)
	frame = sim.view_frame("groundwater")
	var counts: PackedInt64Array = frame["counts"]
	if counts[0] != 1 or counts[1] != sim.unit_count() - 1:
		return "expected one measured and the rest estimated units: " + str(counts)
	var inspect: Dictionary = sim.view_inspect("groundwater", 2)
	if not str(inspect["source"]).begins_with("measured by station"):
		return "inspector source: " + str(inspect["source"])
	if sim.grant_node("nmhs") != "" or sim.grant_node("geophysics") != "":
		return "cannot grant nodes"
	if sim.view_info("geology")["level"] != 2:
		return "geology should be at level 2"
	var classes: Array = sim.view_frame("geology")["legend"]["classes"]
	if classes.is_empty():
		return "geology legend has no classes"
	print("views: groundwater level ", gw["level"], ", ", frame["statement"], ", geology classes ", classes.size())
	return ""
