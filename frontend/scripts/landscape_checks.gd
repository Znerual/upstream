extends RefCounted
## Smoke test of the landscape and supply layers: the package has them, the new views draw,
## a land-use order and a wastewater upgrade go through the budget and change the model.
## Part of smoke.gd (not runnable alone with -s); returns 0 on success.

const Native := preload("res://scripts/native.gd")

const SEASONS_BASE := 14

## Units of the orders: a unit whose plants can be upgraded and a unit with room for more built-up
## land. Unit 8 and 13 for Opponitz; other packages (Greimpersdorf) take the first fitting unit.
var _ww_unit := 8
var _land_unit := 13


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
		var e: String = actions.plan("wastewater", {"unit": _ww_unit, "level": "advanced"})
		if e != "":
			return [null, null, "wastewater order: " + e]
	if order_land_use:
		# Ten points of the unit's forest (or, without forest, of its farmland) become town: a change
		# the order rules (at most half the unit) allow in any package.
		var now := {}
		for g in actions.land_use_groups(_land_unit):
			now[g["group"]] = g["share"]
		var from := "forest" if now.get("forest", 0.0) >= 0.1 else "crop"
		var order := {"unit": _land_unit, "built": now.get("built", 0.0) + 0.1}
		order[from] = maxf(now.get(from, 0.0) - 0.1, 0.0)
		var e: String = actions.plan("land_use", order)
		if e != "":
			return [null, null, "land-use order: " + e]
	return [sim, actions, ""]


func _built_share(actions, unit: int) -> float:
	for e in actions.land_use_groups(unit):
		if e["group"] == "built":
			return e["share"]
	return 1.0


func _pick_units(sim, actions) -> void:
	# Only the player's units take orders (a country package has foreign units).
	var owners: PackedStringArray = actions.unit_owners()
	var own := func(u: int) -> bool:
		return u >= owners.size() or owners[u] == ""
	var ww_ok := func(u: int) -> bool:
		return own.call(u) and not actions.wastewater_info(u).get("upgrades", PackedStringArray()).is_empty()
	var land_ok := func(u: int) -> bool:
		return own.call(u) and _built_share(actions, u) < 0.5
	_ww_unit = -1
	_land_unit = -1
	for u in [8] + range(sim.unit_count()):
		if _ww_unit < 0 and u < sim.unit_count() and ww_ok.call(u):
			_ww_unit = u
	for u in [13] + range(sim.unit_count()):
		if _land_unit < 0 and u < sim.unit_count() and land_ok.call(u):
			_land_unit = u
	print("order units: wastewater ", _ww_unit, ", land use ", _land_unit)


func _mean_p(actions, unit: int) -> float:
	return actions.river_quality()["phosphorus_ug_l"][unit]


func run(dir: String) -> int:
	var base := _campaign(dir, false, false)
	if base[2] != "":
		return _fail(base[2])
	var sim = base[0]
	var actions = base[1]
	_pick_units(sim, actions)
	var info: Dictionary = actions.landscape_info()
	print("landscape: ", info)
	if info.is_empty():
		return _fail("the package has no landscape data")
	# Public health: the Health view, its markers and the Health window data.
	if not ("health" in sim.view_ids()):
		return _fail("no health view")
	if sim.view_frame("health").is_empty() or not (sim.health_markers() is Array):
		return _fail("the health view has no frame")
	var h: Dictionary = actions.health_status()
	if h.is_empty() or h["neighbours"].is_empty() or h["treaty"] == "":
		return _fail("health status incomplete: %s" % h)
	print("health: law ", h["law_id"], ", nodes ", h["nodes"], ", care ", h["care_level"])
	var owner_error := _owners(sim, actions)
	if owner_error != "":
		return _fail(owner_error)
	# A package without land cover and quality loads (the country package so far,
	# docs/modules/country.md) skips their checks; its wetlands are still checked.
	if not info["land_cover"] or not info["quality"]:
		print("landscape: no land cover or quality data, their checks skipped")
		return _later_checks(dir, false)
	var q0: Dictionary = actions.river_quality()
	if q0.is_empty() or q0["nitrate_mg_l"].size() != sim.unit_count():
		return _fail("no river quality before the first season")
	# Lake from data: the Lunzer See. A package of a catchment without a modelled water body
	# (Greimpersdorf) is checked with UPSTREAM_SMOKE_NO_LAKE=1.
	var lakes: Array = sim.lake_surfaces()
	print("lake surfaces: ", lakes)
	if lakes.is_empty() and OS.get_environment("UPSTREAM_SMOKE_NO_LAKE") != "1":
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
	for u in [sim.outlet_unit(), 0, _ww_unit, _land_unit]:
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
	var insp: Dictionary = sim.view_inspect("lakes", _ww_unit)
	print("lake inspector: ", insp["rows"])
	# Baseline for the comparison: the same seasons without orders.
	for i in SEASONS_BASE - 4:
		actions.advance_season()
	var p_base := _mean_p(actions, _ww_unit)
	var groups_base: Array = actions.land_use_groups(_land_unit)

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
	var p_new := _mean_p(a2, _ww_unit)
	print("phosphorus at unit %d: %.2f ug/L without, %.2f ug/L with the upgrade" % [_ww_unit, p_base, p_new])
	if not (p_new < p_base):
		return _fail("the wastewater upgrade did not lower phosphorus")
	var ww: Dictionary = a2.wastewater_info(_ww_unit)
	print("plants of unit 8 now: ", ww)
	if ww["level"] != "advanced":
		return _fail("plants not upgraded")
	var built_before := 0.0
	var built_after := 0.0
	for e in groups_base:
		if e["group"] == "built":
			built_before = e["share"]
	for e in a2.land_use_groups(_land_unit):
		if e["group"] == "built":
			built_after = e["share"]
	print("built share of unit %d: %.3f -> %.3f" % [_land_unit, built_before, built_after])
	if built_after < built_before + 0.05:
		return _fail("the land-use order did not change the town share")
	return _later_checks(dir, true)


## Wetland layer (docs/modules/wetlands.md): the view draws, the tool's limits come from Rust, a
## restore order goes through the budget and changes the share. Skipped for a package without
## the layer.
## Foreign units of a country package (owners.csv): simulated, not governed. The build tools refuse
## them with the reason, they have a neighbour, and their figures are attributed to it.
func _owners(sim, actions) -> String:
	var owners: PackedStringArray = actions.unit_owners()
	if owners.size() != sim.unit_count():
		return "unit_owners has %d entries for %d units" % [owners.size(), sim.unit_count()]
	var foreign := -1
	var count := 0
	for u in owners.size():
		if owners[u] != "":
			count += 1
			if foreign < 0:
				foreign = u
	if foreign < 0:
		if not actions.neighbour_shares().is_empty():
			return "neighbour shares without foreign units"
		print("owners: every unit is the player's")
		return ""
	var q: Dictionary = actions.quote("wells", {"unit": foreign, "capacity_m3d": 1000.0})
	if q["ok"] or not ("simulated, not governed" in str(q["error"])):
		return "a foreign unit was not refused: %s" % q
	if not actions.unit_info(foreign)["foreign"] or actions.neighbour_shares().is_empty():
		return "foreign unit %d has no owner in unit_info or neighbour_shares" % foreign
	print("owners: %d foreign units; unit %d refused: %s" % [count, foreign, q["error"]])
	return ""


func _wetlands(dir: String) -> int:
	var c := _campaign(dir, false, false)
	if c[2] != "":
		return _fail(c[2])
	var sim = c[0]
	var actions = c[1]
	if not "wetlands" in actions.landscape_info()["components"]:
		print("wetlands: the package has no wetland layer, skipped")
		return 0
	var f: Dictionary = sim.view_frame("wetlands")
	if f.is_empty() or f["legend"]["classes"].is_empty():
		return _fail("wetlands view has no classes: " + str(f.get("legend", {})))
	print("wetlands view: ", f["statement"])
	# The unit with the largest room for restoration.
	var best := -1
	var room := 0.0
	var owners: PackedStringArray = actions.unit_owners()
	for u in sim.unit_count():
		if u < owners.size() and owners[u] != "":
			continue  # foreign units are not governed
		var i: Dictionary = actions.wetland_info(u)
		if not i.is_empty() and i["max_share"] - i["share"] > room:
			room = i["max_share"] - i["share"]
			best = u
	if best < 0:
		print("wetlands: no unit can be restored, order skipped")
		return 0
	var info: Dictionary = actions.wetland_info(best)
	print("wetland of unit %d: %s" % [best, info])
	var q: Dictionary = actions.quote("wetland", {"unit": best, "share": info["max_share"]})
	if not q["ok"]:
		return _fail("wetland quote: " + q["error"])
	print("wetland quote: ", q["effect"])
	var e: String = actions.plan("wetland", {"unit": best, "share": info["max_share"]})
	if e != "":
		return _fail("wetland order: " + e)
	var seen := false
	for i in 8:
		if not actions.advance_season():
			return _fail("advance: " + actions.last_error())
		for m in actions.outcome()["messages"]:
			if m["kind"] == "wetland":
				print("message: ", m["text"])
				seen = true
	var after: Dictionary = actions.wetland_info(best)
	if absf(after["share"] - info["max_share"]) > 1e-9:
		return _fail("the restore order did not change the wetland share: " + str(after))
	if not seen:
		return _fail("no wetland message after the order")
	var insp: Dictionary = sim.view_inspect("wetlands", best)
	print("wetland inspector: ", insp["rows"])
	return 0


## Floodplain, polder, river-restoration, storm-water and soil-care orders
## (docs/modules/floodplains.md, river-restoration.md, stormwater.md, soil.md): quotes from Rust, the orders go through the budget, the works reach
## the unit facts and the inspector of the land-cover view.
func _flood_land(dir: String) -> int:
	var c := _campaign(dir, false, false)
	if c[2] != "":
		return _fail(c[2])
	var sim = c[0]
	var actions = c[1]
	var owners: PackedStringArray = actions.unit_owners()
	var river := -1
	var town := -1
	var farm := -1
	var straight := -1
	var best := [0.0, 0.0, 0.0, 0.5]
	for u in sim.unit_count():
		if u < owners.size() and owners[u] != "":
			continue
		var i: Dictionary = actions.unit_info(u)
		if i["floodplain_potential_ha"] > best[0]:
			best[0] = i["floodplain_potential_ha"]
			river = u
		if i["sealed_ha"] > best[1]:
			best[1] = i["sealed_ha"]
			town = u
		if i["farmland_ha"] > best[2]:
			best[2] = i["farmland_ha"]
			farm = u
		if i["restorable_km"] > best[3]:
			best[3] = i["restorable_km"]
			straight = u
	print("flood and land units: river %d (%.0f ha restorable), town %d (%.0f ha sealed), fields %d (%.0f ha)" % [river, best[0], town, best[1], farm, best[2]])
	var orders := []
	if river >= 0 and best[0] >= 20.0:
		orders.append(["floodplain", {"unit": river, "hectares": floorf(0.5 * best[0])}])
		orders.append(["polder", {"unit": river, "hectares": floorf(0.4 * best[0])}])
	if town >= 0 and best[1] >= 1.0:
		orders.append(["storm_water", {"unit": town, "measure": "retention", "share": 0.25}])
		orders.append(["storm_water", {"unit": town, "measure": "unsealing", "share": 0.25}])
	if farm >= 0 and best[2] >= 10.0:
		orders.append(["soil_care", {"unit": farm}])
	if straight >= 0:
		orders.append(["river_restoration", {"unit": straight, "km": best[3]}])
	if orders.is_empty():
		print("flood and land: no unit fits, orders skipped")
		return 0
	for o in orders:
		var q: Dictionary = actions.quote(o[0], o[1])
		if not q["ok"]:
			return _fail("%s quote: %s" % [o[0], q["error"]])
		print("%s quote: %.2f M EUR, %d seasons; %s" % [o[0], q["capex_meur"], q["build_seasons"], q["effect"]])
		var e: String = actions.plan(o[0], o[1])
		if e != "":
			return _fail("%s order: %s" % [o[0], e])
	# A second programme on the same fields is refused with the reason.
	if farm >= 0 and best[2] >= 10.0 and actions.quote("soil_care", {"unit": farm})["ok"]:
		return _fail("a second soil-care programme was not refused")
	for i in 14:
		if not actions.advance_season():
			return _fail("advance: " + actions.last_error())
	var checks := []
	if river >= 0 and best[0] >= 20.0:
		var i: Dictionary = actions.unit_info(river)
		print("river unit %d: %.0f ha reconnected, %.0f ha polder, %.0f m3 stored" % [river, i["floodplain_ha"], i["polder_ha"], i["floodplain_storage_m3"]])
		checks.append(i["floodplain_ha"] > 0.0 and i["polder_ha"] > 0.0)
	if town >= 0 and best[1] >= 1.0:
		var i: Dictionary = actions.unit_info(town)
		print("town unit %d: retention %.2f, disconnected %.2f" % [town, i["storm_retention"], i["storm_unsealing"]])
		checks.append(i["storm_retention"] > 0.0 and i["storm_unsealing"] > 0.0)
	if farm >= 0 and best[2] >= 10.0:
		var i: Dictionary = actions.unit_info(farm)
		print("field unit %d: %s" % [farm, i["soil_text"]])
		checks.append(i["soil_care"] > 0.0 and i["compaction"] >= 0.0)
	if straight >= 0:
		var i: Dictionary = actions.unit_info(straight)
		print("straight river of unit %d: %.1f of %.1f km restored" % [straight, i["restored_km"], i["restorable_km"]])
		checks.append(i["restored_km"] > 0.0)
	if false in checks:
		return _fail("a floodplain, restoration, storm-water or soil-care order did not reach the unit")
	for u in [river, town]:
		if u >= 0:
			print("land-cover inspector of unit %d: %s" % [u, sim.view_inspect("landcover", u)["rows"]])
	if river >= 0 and best[0] >= 20.0:
		return _floodplain_view(sim, river)
	return 0


## The Floodplains view after the reconnection: available, the reconnected class on the map, the
## habitat indicator with flood mapping (level 2) in the legend statement and the inspector.
func _floodplain_view(sim, river: int) -> int:
	if not sim.view_info("floodplains").get("available", false):
		return _fail("the Floodplains view is not available with player actions")
	sim.grant_node("surface_water_mapping")
	var frame: Dictionary = sim.view_frame("floodplains")
	var classes := PackedStringArray()
	for c in frame["legend"]["classes"]:
		classes.append(c["name"])
	print("floodplains view level %d: %s; %s" % [frame["level"], ", ".join(classes), frame["statement"]])
	if frame["level"] < 2 or not ", ".join(classes).contains("Reconnected, flooded"):
		return _fail("the Floodplains view shows no flooding of the reconnected floodplain")
	# With the ecology model the floodplain element of the Ecology view replaces the indicator.
	var ecology: bool = sim.view_info("ecology").get("available", false)
	var habitat := "Ecology view" if ecology else "not a habitat model"
	if not frame["statement"].contains(habitat):
		return _fail("the Floodplains legend does not point to the habitat measure (%s)" % habitat)
	var rows: Array = sim.view_inspect("floodplains", river)["rows"]
	print("floodplains inspector of unit %d: %s" % [river, rows])
	var labels := rows.map(func(r): return r[0])
	for l in ["Reconnected", "Restorable", "Flooded", "Ecological status" if ecology else "Habitat indicator"]:
		if not l in labels:
			return _fail("the Floodplains inspector lacks the row %s" % l)
	return 0


## Wetlands, floodplain and storm-water works, and (with the quality chain) the land laws.
func _later_checks(dir: String, quality: bool) -> int:
	var w := _wetlands(dir)
	if w != 0:
		return w
	var f := _flood_land(dir)
	if f != 0 or not quality:
		return f
	return _land_laws(dir)


## Fertiliser and road-salt laws (and soil protection) in the Land, fields and roads section of
## the law window: quotes with approval and enforcement, the order, the law in force after its
## delay, and the inspector rows of the nitrate and water-quality views.
func _land_laws(dir: String) -> int:
	var c := _campaign(dir, false, false)
	if c[2] != "":
		return _fail(c[2])
	var sim = c[0]
	var actions = c[1]
	var land := {}
	for p in actions.policies():
		if p.get("land", false):
			land[p["id"]] = p
	for id in ["soil_protection", "fertiliser_limit", "road_salt_limit"]:
		if not land.has(id):
			return _fail("law %s is not in the Land, fields and roads section" % id)
		var q: Dictionary = actions.quote_policy(id, 0.67, "")
		if not q["ok"]:
			return _fail("%s quote: %s" % [id, q["error"]])
		if q["approval"].is_empty() or q["enforcement_meur_year"] <= 0.0:
			return _fail("%s quote without approval or enforcement: %s" % [id, q])
		print("%s at 0.67: %s; capital %.1f, enforcement %.2f M EUR/yr, approval %s" % [id, actions.policy_level_text(id, 0.67), q["capital"], q["enforcement_meur_year"], q["approval"]])
	var e: String = actions.plan_policy("fertiliser_limit", 0.67, "")
	if e != "":
		return _fail("fertiliser law: " + e)
	var salt: String = actions.plan_policy("road_salt_limit", 0.67, "")
	print("road-salt law ordered: ", "yes" if salt == "" else salt)
	var unit := _land_unit
	for i in 7:
		if not actions.advance_season():
			return _fail("advance: " + actions.last_error())
	for p in actions.policies():
		if p["id"] == "fertiliser_limit":
			print("fertiliser law: level %.2f, in force: %s" % [p["level"], p["level_text"]])
			if p["level"] < 0.6:
				return _fail("the fertiliser law is not in force after its delay")
	sim.grant_node("water_quality_lab")
	var rows: Array = sim.view_inspect("nitrate", unit)["rows"]
	var found := false
	for r in rows:
		if r[0] == "Fertiliser limit":
			print("nitrate inspector of unit %d: %s" % [unit, r[1]])
			found = r[1].contains("cut by")
	if not found:
		return _fail("the nitrate inspector shows no fertiliser cut: %s" % [rows])
	for r in sim.view_inspect("quality", unit)["rows"]:
		if r[0] == "Road-salt limit":
			print("water-quality inspector of unit %d: %s" % [unit, r[1]])
	return _building_code(sim, actions, unit)


## The water-saving building code in the Towns and buildings section: its quote, the order, the
## law in force after its delay and the Building code row of the water use inspector.
func _building_code(sim, actions, unit: int) -> int:
	var code := {}
	for p in actions.policies():
		if p.get("buildings", false) and p.get("id", "") == "building_code":
			code = p
	if code.get("id", "") != "building_code":
		return _fail("the building code is not in the Towns and buildings section")
	var q: Dictionary = actions.quote_policy("building_code", 0.67, "")
	if not q["ok"] or q["approval"].is_empty() or q["enforcement_meur_year"] <= 0.0:
		return _fail("building code quote: %s" % [q])
	print("building_code at 0.67: %s; capital %.1f, enforcement %.2f M EUR/yr, approval %s" % [actions.policy_level_text("building_code", 0.67), q["capital"], q["enforcement_meur_year"], q["approval"]])
	var e: String = actions.plan_policy("building_code", 0.67, "")
	if e != "":
		return _fail("building code: " + e)
	for i in 10:
		if not actions.advance_season():
			return _fail("advance: " + actions.last_error())
	var row := ""
	for r in sim.view_inspect("water_use", unit)["rows"]:
		if r[0] == "Building code":
			row = r[1]
	print("water use inspector of unit %d: %s" % [unit, row])
	if not row.contains("In force") or not row.contains("below the demand table"):
		return _fail("the water use inspector shows no building code in force: '%s'" % row)
	return 0
