extends RefCounted
## Smoke test of the landscape and supply layers: the package has them, the new views draw,
## a land-use order and a wastewater upgrade go through the budget and change the model.
## Part of smoke.gd (not runnable alone with -s); returns 0 on success.

const Native := preload("res://scripts/native.gd")

const SEASONS_BASE := 14


func _fail(message: String) -> int:
	printerr("SMOKE FAIL: landscape: ", message)
	return 1


func _campaign(dir: String, order_wastewater: bool, order_land_use: bool) -> Array:
	var sim = Native.make("UpstreamSim")
	var actions = Native.make("UpstreamActions")
	var regions := ProjectSettings.globalize_path("res://../regions").simplify_path()
	var err: String = actions.load(sim, dir, regions, "austria", 1, 1.0)
	if err != "":
		return [null, null, err]
	if order_wastewater:
		var e: String = actions.plan("wastewater", {"unit": 8, "level": "advanced"})
		if e != "":
			return [null, null, "wastewater order: " + e]
	if order_land_use:
		var e: String = actions.plan("land_use", {"unit": 13, "forest": 0.4, "built": 0.2, "crop": 0.1})
		if e != "":
			return [null, null, "land-use order: " + e]
	return [sim, actions, ""]


func _mean_p(actions, unit: int) -> float:
	return actions.river_quality()["phosphorus_ug_l"][unit]


func run(dir: String) -> int:
	var base := _campaign(dir, false, false)
	if base[2] != "":
		return _fail(base[2])
	var sim = base[0]
	var actions = base[1]
	var info: Dictionary = actions.landscape_info()
	print("landscape: ", info)
	if info.is_empty() or not info["land_cover"] or not info["quality"]:
		return _fail("the package has no land cover or quality data")
	# Public health: the Health view, its markers and the Health window data.
	if not ("health" in sim.view_ids()):
		return _fail("no health view")
	if sim.view_frame("health").is_empty() or not (sim.health_markers() is Array):
		return _fail("the health view has no frame")
	var h: Dictionary = actions.health_status()
	if h.is_empty() or h["neighbours"].is_empty() or h["treaty"] == "":
		return _fail("health status incomplete: %s" % h)
	print("health: law ", h["law_id"], ", nodes ", h["nodes"], ", care ", h["care_level"])
	var q0: Dictionary = actions.river_quality()
	if q0.is_empty() or q0["nitrate_mg_l"].size() != sim.unit_count():
		return _fail("no river quality before the first season")
	# Lake from data: the Lunzer See.
	var lakes: Array = sim.lake_surfaces()
	print("lake surfaces: ", lakes)
	if lakes.is_empty():
		return _fail("the water body of the data is missing")
	# Land cover view: classes in the legend, every inside cell has a class.
	var lc: Dictionary = sim.view_frame("landcover")
	if lc.is_empty() or lc["legend"]["classes"].size() < 3:
		return _fail("land-cover view has no classes: " + str(lc.get("legend", {})))
	print("land cover legend: ", lc["legend"]["classes"].size(), " classes; ", lc["statement"])
	var gl: Dictionary = sim.view_frame("glaciers")
	print("glaciers: ", gl["statement"])
	# Quality views need a laboratory.
	sim.grant_node("stream_gauges")
	sim.grant_node("water_quality_lab")
	for u in [sim.outlet_unit(), 0, 8, 13]:
		var err: String = sim.add_station("water_quality_lab", u)
		if err != "":
			return _fail("station: " + err)
	for i in 4:
		if not actions.advance_season():
			return _fail("advance: " + actions.last_error())
	for id in ["nitrate", "bacteria", "watertemp", "quality"]:
		var f: Dictionary = sim.view_frame(id)
		var shown := 0
		for k in f["unit_kind"]:
			if k == 3:
				shown += 1
		print(id, ": ", shown, " units measured; ", f["statement"])
		if shown == 0:
			return _fail(id + " view shows no measured unit")
	var nitrate: Dictionary = sim.view_frame("nitrate")
	var outlet: int = sim.outlet_unit()
	var no3: float = nitrate["unit_value"][outlet]
	print("nitrate at the outlet: %.2f mg NO3/L (view), %.2f (truth)" % [no3, actions.river_quality()["nitrate_mg_l"][outlet]])
	if is_nan(no3) or no3 <= 0.0 or no3 > 50.0:
		return _fail("implausible nitrate")
	var tap: Array = actions.tap_water()
	if tap.is_empty():
		return _fail("no tap-water report")
	print("tap water, unit %d: nitrate %.1f mg/L, %d of %d days compliant" % [tap[0]["unit"], tap[0]["nitrate_mean"], tap[0]["compliant_days"], tap[0]["days"]])
	var insp: Dictionary = sim.view_inspect("lakes", 8)
	print("lake inspector: ", insp["rows"])
	# Baseline for the comparison: the same seasons without orders.
	for i in SEASONS_BASE - 4:
		actions.advance_season()
	var p_base := _mean_p(actions, 8)
	var groups_base: Array = actions.land_use_groups(13)

	# Orders: wastewater plant upgrade and a land-use change; same weather, same seasons.
	var ordered := _campaign(dir, true, true)
	if ordered[2] != "":
		return _fail(ordered[2])
	var a2 = ordered[1]
	var cost := 0.0
	for i in SEASONS_BASE:
		if not a2.advance_season():
			return _fail("advance 2: " + a2.last_error())
		cost += a2.outcome()["budget"]["construction"]
	print("construction paid: %.2f M EUR" % cost)
	if cost <= 0.0:
		return _fail("the orders were not paid for")
	var p_new := _mean_p(a2, 8)
	print("phosphorus at unit 8: %.2f ug/L without, %.2f ug/L with the upgrade" % [p_base, p_new])
	if not (p_new < p_base):
		return _fail("the wastewater upgrade did not lower phosphorus")
	var ww: Dictionary = a2.wastewater_info(8)
	print("plants of unit 8 now: ", ww)
	if ww["level"] != "advanced":
		return _fail("plants not upgraded")
	var built_before := 0.0
	var built_after := 0.0
	for e in groups_base:
		if e["group"] == "built":
			built_before = e["share"]
	for e in a2.land_use_groups(13):
		if e["group"] == "built":
			built_after = e["share"]
	print("built share of unit 13: %.3f -> %.3f" % [built_before, built_after])
	if built_after < built_before + 0.05:
		return _fail("the land-use order did not change the town share")
	return 0
