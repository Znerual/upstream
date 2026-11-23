extends SceneTree
## Headless smoke test: loads the extension and the package, advances a few seasons and
## checks the values. Run:
##   godot --headless --path frontend -s res://scripts/smoke.gd

const DataPaths := preload("res://scripts/data_paths.gd")
const SEASONS := 8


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
	err = sim.load(dir, DataPaths.LATITUDE_DEG)
	if err != "":
		return _fail("simulation: " + err)
	var units: int = sim.unit_count()
	var spin: Dictionary = sim.spinup()
	print("PET: ", sim.pet_method(), ", parameters: ", sim.params_source(), ", units: ", units,
		", groundwater: ", sim.has_groundwater(), ", outlet unit ", sim.outlet_unit(), ", start ", sim.current_date())
	print("spin-up: ", spin)
	if not spin["converged"]:
		return _fail("spin-up did not converge")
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
		print("%-12s P %6.1f  ET %6.1f  Q sim %6.1f  Q obs %6.1f mm (%5.1f / %5.1f m3/s) | snow %6.1f mm  soil %6.1f mm  head %5.2f m  balance %s mm | next %s" % [
			label, s["precipitation"], s["evapotranspiration"], s["discharge"], s["observed_discharge"],
			s["mean_discharge"], s["mean_observed"], sim.catchment_snow(), sim.catchment_soil(),
			sim.catchment_head(), String.num_scientific(s["balance_error"]), sim.current_date()])
		if s["precipitation"] <= 0.0 or s["discharge"] < 0.0 or sim.daily_discharge().size() != s["days"]:
			return _fail("implausible season values at " + label)
		if absf(s["balance_error"]) > 1e-6:
			return _fail("water balance does not close at " + label)
		var flow: PackedFloat32Array = sim.unit_outflow()
		if absf(flow[sim.outlet_unit()] - s["mean_discharge"]) > 1e-3:
			return _fail("outlet outflow differs from the discharge series at " + label)
	print("SMOKE OK")
	return 0
