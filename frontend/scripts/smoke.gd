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
	print("grid: ", terrain.grid_size(), " cell ", terrain.cell_m(), " m, area ", terrain.area_km2(), " km2, bands ", terrain.band_count())
	var mesh: ArrayMesh = terrain.terrain_mesh()
	if mesh == null or mesh.get_surface_count() != 1:
		return _fail("terrain mesh has no surface")
	var vertices: PackedVector3Array = mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
	print("terrain vertices: ", vertices.size(), " aabb ", mesh.get_aabb())
	if vertices.size() != terrain.grid_size().x * terrain.grid_size().y * 6:
		return _fail("unexpected vertex count")
	print("river vertices: ", terrain.river_mesh(0.3).surface_get_arrays(0)[Mesh.ARRAY_VERTEX].size())
	print("outline vertices: ", terrain.outline_mesh(0.2, 0.1).surface_get_arrays(0)[Mesh.ARRAY_VERTEX].size())

	var sim := UpstreamSim.new()
	err = sim.load(dir, DataPaths.LATITUDE_DEG)
	if err != "":
		return _fail("simulation: " + err)
	print("PET: ", sim.pet_method(), ", parameters: ", sim.params_source(), ", bands: ", sim.band_count(), ", start ", sim.current_date())
	if sim.band_count() != terrain.band_count():
		return _fail("band count differs between simulation and terrain")
	for i in SEASONS:
		var label := "%s %d" % [sim.current_season(), sim.current_year()]
		if not sim.advance_season():
			return _fail("advance_season returned false at " + label)
		var s: Dictionary = sim.last_season()
		print("%-12s P %6.1f  ET %6.1f  Q sim %6.1f  Q obs %6.1f mm | snow %6.1f mm  soil %6.1f mm | next %s" % [
			label, s["precipitation"], s["evapotranspiration"], s["runoff"], s["observed_runoff"],
			sim.catchment_snow(), sim.catchment_soil(), sim.current_date()])
		if s["precipitation"] <= 0.0 or s["runoff"] < 0.0 or sim.daily_runoff().size() != s["days"]:
			return _fail("implausible season values at " + label)
	print("SMOKE OK")
	return 0
