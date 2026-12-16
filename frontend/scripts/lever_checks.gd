extends RefCounted
## Checks of the levers beside building and law making, on the campaign that smoke.gd has played (a
## reservoir, wells, a rain gauge and the allocation law "households first" in force): each is ordered
## through the API of the panels, appears in the open plan, can be taken back, and its effect is
## there after the season (docs/modules/society.md).


## Runs the checks; returns "" or what failed.
func run(api) -> String:
	for check in [_desalination, _pledge, _enforcement, _diplomacy, _removal]:
		var err: String = check.call(api)
		if err != "":
			return err
	print("LEVERS OK")
	return ""


func _orders(api, kind: String) -> Array:
	return api.other_orders().filter(func(o): return o["kind"] == kind)


## Takes the orders of a kind back through the open plan; "" or a fault.
func _cancel(api, kind: String) -> String:
	var all := _orders(api, kind)
	if all.is_empty() or all[0]["text"] == "":
		return "no %s order in the open plan" % kind
	if not api.cancel_order(kind, all[0]["key"]):
		return "the %s order could not be cancelled" % kind
	return "" if _orders(api, kind).size() == all.size() - 1 else "the %s order is still there" % kind


func _desalination(api) -> String:
	if api.desalination_available():
		return "desalination is offered without salt water"
	var q: Dictionary = api.quote("desalination", {"unit": 0, "capacity_m3d": 5000.0})
	return "" if not q["ok"] and str(q["error"]).contains("sea water") else "desalination quote: %s" % q


## A kept promise is worth more the larger it is; a missed one costs more.
func _pledge(api) -> String:
	var last := {}
	for cut in [0.02, 0.1, 0.2, 0.3]:
		var o: Dictionary = api.pledge_outlook(cut)
		if not last.is_empty() and (o["kept"] <= last["kept"] or o["missed"] >= last["missed"]):
			return "pledge outlook is not monotone at %.2f: %s" % [cut, o]
		if not (o["missed"] < o["half"] and o["half"] < o["kept"]):
			return "pledge outlook is not ordered: %s" % o
		last = o
	var token: Dictionary = api.pledge_outlook(0.02)
	return "" if token["kept"] < 0.5 and last["kept"] > 5.0 else "a token pledge pays: %s" % token


func _enforcement(api) -> String:
	if not api.quote_enforcement("tariff", 0.9).has("error"):
		return "a price needs no enforcement"
	var q: Dictionary = api.quote_enforcement("allocation", 1.0)
	if q.has("error"):
		return "enforcement: %s" % q["error"]
	if q["then"]["compliance"] <= q["now"]["compliance"] or q["then"]["cost_meur_year"] <= q["now"]["cost_meur_year"]:
		return "more enforcement should bring compliance and cost: %s" % q
	var err: String = api.plan_enforcement("allocation", 1.0)
	if err == "":
		err = _cancel(api, "enforcement")
	if err == "":
		err = api.plan_enforcement("allocation", 1.0)
	if err != "":
		return err
	if not api.advance_season():
		return api.last_error()
	var after: Dictionary = api.quote_enforcement("allocation", 1.0)
	if absf(after["now"]["compliance"] - q["then"]["compliance"]) > 1e-6:
		return "the enforcement did not change: %s" % after
	print("enforcement: %.0f %% keep the law, was %.0f %%" % [100.0 * after["now"]["compliance"], 100.0 * q["now"]["compliance"]])
	return ""


func _diplomacy(api) -> String:
	var all: Array = api.diplomacy()
	if all.is_empty():
		return "no neighbours"
	var n: Dictionary = all[0]
	# No river of a single catchment crosses a border: only the health checks can act.
	for o in n["offers"]:
		if o["id"] != "health_checks" or o["reasons"].is_empty() or o["chance"] < 0.0 or o["chance"] > 1.0:
			return "offer %s" % o
	if n["not_here"].is_empty():
		return "treaties about rivers need a reason why they are not offered"
	var pay := {"kind": "pay", "neighbour": n["id"], "meur": 20.0}
	var err: String = api.plan_diplomacy(pay)
	if err == "":
		err = _cancel(api, "diplomacy")
	if err == "":
		err = api.plan_diplomacy(pay)
	if err == "":
		err = api.plan_diplomacy({"kind": "sanction", "neighbour": all[1]["id"]})
	if err == "" and api.plan_diplomacy({"kind": "withdraw", "neighbour": n["id"], "treaty": "min_flow"}) == "":
		err = "left a treaty that is not in force"
	if err != "":
		return err
	if not api.advance_season():
		return api.last_error()
	var after: Array = api.diplomacy()
	if after[0]["relation"] <= n["relation"]:
		return "the payment did not improve the relations: %.2f, was %.2f" % [after[0]["relation"], n["relation"]]
	if after[1]["our_sanction"] <= 0 or after[1]["relation"] >= all[1]["relation"]:
		return "the sanction is not in force: %s" % after[1]
	print("diplomacy: relations with %s %.1f, were %.1f" % [n["name"], after[0]["relation"], n["relation"]])
	return ""


func _removal(api) -> String:
	var dam := {}
	for p in api.projects():
		if str(p["label"]).begins_with("Reservoir") and not p["planned"]:
			dam = p
	if dam.is_empty():
		return "no reservoir to remove"
	var q: Dictionary = api.quote_removal(dam["uid"])
	if q.has("error") or q["consequences"].is_empty() or q["running_meur_year"] <= 0.0:
		return "removal quote: %s" % q
	var err: String = api.plan_removal(dam["uid"])
	if err == "":
		err = _cancel(api, "removal")
	if err == "":
		err = api.plan_removal(dam["uid"])
	if err != "":
		return err
	# Ordered at the end of the first season, gone from the basin in the second.
	for i in 2:
		if not api.advance_season():
			return api.last_error()
	if not api.lakes().is_empty():
		return "the reservoir is still in the basin: %s" % api.lakes()
	if api.projects().any(func(p): return p["uid"] == dam["uid"]):
		return "the reservoir is still in the list of works"
	print("removal: %s" % q["label"])
	return ""
