extends RefCounted
## Smoke test of the settlement and industry layers: the tables load, the models build and are
## deterministic, the sizes follow the population, one settlement per municipality carries the
## name, public supply and wells add up, and the water use view shows the towns. A
## package without `landscape/settlements.csv` has no layer and passes. Part of smoke.gd (not
## runnable alone with -s); returns 0 on success.

const Native := preload("res://scripts/native.gd")


func _fail(message: String) -> int:
	printerr("SMOKE FAIL: sites: ", message)
	return 1


func _vertices(mesh: ArrayMesh) -> PackedVector3Array:
	if mesh == null or mesh.get_surface_count() != 1:
		return PackedVector3Array()
	return mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]


func run(dir: String) -> int:
	if not FileAccess.file_exists(dir.path_join("landscape/settlements.csv")):
		print("sites: the package has no settlement layer, skipped")
		return 0
	var data = Native.make("UpstreamSites")
	if data == null:
		return _fail("the library has no UpstreamSites")
	var err: String = data.load(dir)
	if err != "":
		return _fail("load: " + err)
	var towns: int = data.settlement_count()
	var works: int = data.industry_count()
	var years: PackedInt32Array = data.years()
	print("sites: ", towns, " settlements, ", works, " industrial sites, years ", years)
	if towns == 0 or years.size() < 2:
		return _fail("no settlements or fewer than two table years")
	var first_year: int = years[0]
	var last_year: int = years[years.size() - 1]
	var people_first := 0.0
	var people_last := 0.0
	for i in towns:
		var info: Dictionary = data.settlement_info(i, last_year)
		if info.is_empty() or info["name"] == "" or info["unit"] < 0:
			return _fail("settlement %d has no info" % i)
		people_first += data.settlement_info(i, first_year)["population"]
		people_last += info["population"]
		var mesh: ArrayMesh = data.settlement_mesh(i, last_year, 1.0)
		var vertices := _vertices(mesh)
		if vertices.is_empty() or vertices.size() % 3 != 0:
			return _fail("settlement %d has no model" % i)
		if _vertices(data.settlement_mesh(i, last_year, 1.0)) != vertices:
			return _fail("settlement %d model is not deterministic" % i)
		# Smaller buildings (zoomed in) keep the layout: same number of triangles.
		if _vertices(data.settlement_mesh(i, last_year, 0.6)).size() != vertices.size():
			return _fail("settlement %d changes its layout with the building size" % i)
	if people_first <= 0.0 or people_last <= 0.0:
		return _fail("the settlements have no population")
	# One main settlement per name and municipality (a town abroad may share the name of a
	# municipality of the country: Amstetten in Austria and in Germany), no numbered names, the
	# water use adds up.
	var mains := {}
	var hamlets := 0
	for i in towns:
		var info: Dictionary = data.settlement_info(i, first_year)
		var name: String = info["name"]
		if name.ends_with(")") and name.contains(" ("):
			var number := name.substr(name.rfind(" (") + 2).trim_suffix(")")
			if number.is_valid_int():
				return _fail("settlement %d keeps a numbered name: %s" % [i, name])
		if info["main"]:
			var key := "%s|%s" % [name, info["municipality"]]
			if mains.has(key):
				return _fail("two main settlements named %s" % name)
			mains[key] = i
		else:
			hamlets += 1
		if info["total_m3d"] + 1e-6 < info["demand_m3d"] or info["self_m3d"] < 0.0 or info["self_sigma_m3d"] < 0.0:
			return _fail("settlement %d: water use does not add up: %s" % [i, info])
	print("sites: ", mains.size(), " named settlements, ", hamlets, " hamlets")
	print("sites: population in the settlements ", snappedf(people_first, 1), " in ", first_year, ", ", snappedf(people_last, 1), " in ", last_year)
	for i in works:
		var info: Dictionary = data.industry_info(i, last_year)
		if info.is_empty() or not info["kind"] in ["factory", "plant"]:
			return _fail("industrial site %d has no info" % i)
		if info["size"] < 1 or info["size"] > 3:
			return _fail("industrial site %d has size %d" % [i, info["size"]])
		var with_pipe: int = _vertices(data.industry_mesh(i, 1.0)).size()
		if with_pipe == 0:
			return _fail("industrial site %d has no model" % i)
		if info["has_outflow"] and info["out_unit"] < 0:
			return _fail("industrial site %d discharges into no unit" % i)
	# History: the population series per settlement, the states and dated models of the industry.
	var compact := 0
	for i in towns:
		if data.settlement_history(i).size() != years.size():
			return _fail("settlement %d has no population history" % i)
		var early: Dictionary = data.settlement_info(i, first_year)
		if float(early["extent"]) < 0.0 or float(early["extent"]) > 1.0:
			return _fail("settlement %d has extent %s" % [i, early["extent"]])
		if float(early["extent"]) < 0.98:
			compact += 1
		if int(early["buildings"]) > int(data.settlement_info(i, last_year)["buildings"]) * 3 + 3:
			return _fail("settlement %d has far more buildings early than late" % i)
	var states := {}
	for year in [first_year, last_year]:
		for i in works:
			var info: Dictionary = data.industry_info(i, year)
			var state: String = info["state"]
			if not state in ["planned", "active", "derelict", "brownfield", "gone"]:
				return _fail("industrial site %d has state %s" % [i, state])
			states["%d %s" % [year, state]] = states.get("%d %s" % [year, state], 0) + 1
			var drawn := _vertices(data.industry_mesh_at(i, year, 1.0)).size()
			if (drawn == 0) != (state in ["planned", "gone"]):
				return _fail("industrial site %d in %d: state %s with %d vertices" % [i, year, state, drawn])
	print("sites: ", compact, " settlements more compact in ", first_year, "; industry states ", states)
	# The water use view shows the towns.
	var sim = Native.make("UpstreamSim")
	err = sim.load(dir)
	if err != "":
		return _fail("simulation: " + err)
	var view: Dictionary = sim.view_info("water_use")
	if view.is_empty() or view["locked"] or view["level"] != 1:
		return _fail("water use view missing or locked: " + str(view))
	var frame: Dictionary = sim.view_frame("water_use")
	var values: PackedFloat32Array = frame["unit_value"]
	var shown := 0
	for v in values:
		if not is_nan(v) and v > 0.0:
			shown += 1
	if shown == 0 or frame["statement"] == "":
		return _fail("water use view shows no unit")
	print("sites: water use view shows ", shown, " units: ", frame["statement"])
	return 0
