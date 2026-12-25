extends SceneTree
## Headless smoke test of the modes (docs/modules/modes.md): plays a scenario from its start year to
## its end, reads the objectives and the debrief, goes on as free play, and checks the sandbox.
##   godot --headless --path frontend -s res://scripts/smoke_modes.gd
## UPSTREAM_SMOKE_SCENARIO=ID picks the scenario (default: the shortest one of the package).

const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")
const Actions := preload("res://scripts/actions.gd")


func _fail(message: String) -> int:
	printerr("SMOKE MODES FAIL: ", message)
	return 1


func _init() -> void:
	quit(_run())


func _load(actions, sim, setup: Dictionary) -> String:
	var err: String = actions.configure_run(setup)
	if err != "":
		return err
	return actions.load(sim, DataPaths.package_dir(), Actions.regions_dir(), Actions.region(), 1, 0.0)


## After a lost election (here from the start) a law is a motion: the quote names its chance and the
## compromise, and the season says what became of it.
func _opposition(actions, sim) -> String:
	OS.set_environment("UPSTREAM_DEV_OPPOSITION", "1")
	var err := _load(actions, sim, {"mode": "campaign", "end_year": 2000})
	OS.unset_environment("UPSTREAM_DEV_OPPOSITION")
	if err != "":
		return err
	if not actions.treasury()["in_opposition"] or not actions.run_status()["in_opposition"]:
		return "the run does not start in opposition"
	var q: Dictionary = actions.quote_policy("residual_flow", 0.5, "")
	if not q["ok"] or not q["motion"] or q["chance"] <= 0.0 or q["chance"] >= 1.0 or q["level"] >= 0.5:
		return "quote %s" % q
	err = actions.plan_policy("residual_flow", 0.5, "")
	if err != "" or not actions.advance_season():
		return "motion: %s %s" % [err, actions.last_error()]
	for m in actions.outcome()["messages"]:
		if String(m["text"]).begins_with("The government"):
			print("opposition: ", m["text"])
			return ""
	return "no message about the vote"


## Camps, programme and coalition (docs/modules/society.md): the programme with its chances and a motion against a
## bill after a defeat, the choice of a partner after a narrow victory, and the switch for simple elections.
func _politics(actions, sim) -> String:
	var setup := {"mode": "campaign", "end_year": 2000}
	OS.unset_environment("UPSTREAM_DEV_KEEP_OFFICE")
	OS.set_environment("UPSTREAM_DEV_OPPOSITION", "1")
	var err := _load(actions, sim, setup)
	OS.unset_environment("UPSTREAM_DEV_OPPOSITION")
	var p: Dictionary = actions.politics()
	if err != "" or p.is_empty() or p["role"] != "opposition" or p["bills"].is_empty():
		return "no programme: %s %s" % [err, p]
	var seats := 0
	for c in p["camps"]:
		seats += c["seats"]
	if seats != p["seats"]:
		return "%d seats of %d" % [seats, p["seats"]]
	var b: Dictionary = p["bills"][0]
	print("politics: %s; %s, %s, chance %.2f" % [p["government"], b["text"], b["when"], b["chance"]])
	var motion := {"kind": "counter", "bill": b["id"]}
	err = actions.plan_politics(motion)
	var after: Dictionary = actions.politics()["bills"][0]
	if err != "" or not after["counter"]["planned"] or after["chance"] >= b["chance"]:
		return "motion against a bill: %s %s" % [err, after]
	if actions.other_orders()[0]["kind"] != "politics" or not actions.unplan_politics(motion) or actions.politics()["bills"][0]["chance"] != b["chance"]:
		return "the order cannot be taken back"
	OS.set_environment("UPSTREAM_DEV_OFFERS", "1")
	err = _load(actions, sim, setup)
	OS.unset_environment("UPSTREAM_DEV_OFFERS")
	p = actions.politics()
	if err != "" or p["role"] != "minority" or p["offers"].is_empty() or actions.treasury()["offers"] == 0:
		return "no offers: %s %s" % [err, p]
	err = actions.plan_politics({"kind": "accept", "camp": p["offers"][0]["camp"]})
	if err != "" or not actions.advance_season():
		return "partner: %s %s" % [err, actions.last_error()]
	p = actions.politics()
	if p["role"] != "coalition" or p["promises"].is_empty() or not p["offers"].is_empty():
		return "no coalition: %s" % p
	print("politics: %s; %s" % [p["government"], p["promises"].map(func(x): return x["text"])])
	setup["simple_elections"] = true
	err = _load(actions, sim, setup)
	OS.set_environment("UPSTREAM_DEV_KEEP_OFFICE", "1")
	if err != "" or not actions.politics().is_empty() or actions.treasury()["role"] != "":
		return "simple elections: %s %s" % [err, actions.politics()]
	return ""


## A collapse of the Atlantic circulation that begins with the sandbox: the state in the climate window, the
## message, the lever that is fixed from then on, and the line of the debrief.
func _atlantic(actions, sim) -> String:
	var info: Dictionary = actions.modes_info(DataPaths.package_dir(), Actions.regions_dir(), Actions.region())
	var offered: Dictionary = info["sandbox"]["amoc"]
	if offered.is_empty() or offered["probability"] == "":
		return "not offered: %s" % info["sandbox"]
	var climate = Native.make("UpstreamClimate")
	climate.bind(sim)
	var err := _load(actions, sim, {"mode": "sandbox"})
	if err != "" or not climate.amoc().is_empty():
		return "without the switch: %s %s" % [err, climate.amoc()]
	err = _load(actions, sim, {"mode": "sandbox", "amoc": true, "amoc_year": info["first_year"], "amoc_strength": 0.9})
	if err != "":
		return err
	var levers: Dictionary = actions.run_status()["levers"]
	if not levers["amoc"] or levers["amoc_strength"] != 0.9:
		return "levers %s" % levers
	if not actions.advance_season():
		return actions.last_error()
	var told := false
	for m in actions.outcome()["messages"]:
		if String(m["text"]).contains("Atlantic"):
			print("Atlantic: ", m["text"])
			told = true
	var a: Dictionary = climate.amoc()
	if not told or a["lost"] <= 0.0 or a["seasons"].size() != 4 or a["seasons"][0]["temperature_k"] >= 0.0:
		return "told %s, state %s" % [told, a]
	# It has begun: switching it off does nothing.
	actions.set_sandbox_levers({"amoc": false})
	var status: Dictionary = actions.run_status()
	if not status["levers"]["amoc"] or not status["sandbox"]["amoc_begun"]:
		return "a collapse under way can be switched off: %s" % status["levers"]
	for e in actions.debrief()["events"]:
		if String(e["text"]).contains("Atlantic"):
			return ""
	return "the debrief does not name it"


func _run() -> int:
	# An election is drawn at random: the test is about the modes, not about a defeat.
	OS.set_environment("UPSTREAM_DEV_KEEP_OFFICE", "1")
	var sim = Native.make("UpstreamSim")
	var actions = Native.make("UpstreamActions")
	var info: Dictionary = actions.modes_info(DataPaths.package_dir(), Actions.regions_dir(), Actions.region())
	if info.has("error") or info["campaigns"].is_empty():
		return _fail("modes_info: %s" % info)
	var scenario := {}
	for s in info["scenarios"]:
		var wanted := OS.get_environment("UPSTREAM_SMOKE_SCENARIO")
		if s["blocked"] != "" or (wanted != "" and s["id"] != wanted):
			continue
		if scenario.is_empty() or s["end_year"] - s["start_year"] < scenario["end_year"] - scenario["start_year"]:
			scenario = s
	if scenario.is_empty():
		return _fail("no scenario for the package %s" % DataPaths.package_dir())
	print("scenario: %s, %d to %d" % [scenario["title"], scenario["start_year"], scenario["end_year"]])
	if _load(actions, sim, {"mode": "scenario", "scenario": "no-such"}) == "":
		return _fail("an unknown scenario was loaded")
	var err := _load(actions, sim, {"mode": "scenario", "scenario": scenario["id"]})
	if err != "":
		return _fail("load: " + err)
	if int(sim.current_year()) != scenario["start_year"]:
		return _fail("starts in %s, not in %d" % [sim.current_year(), scenario["start_year"]])
	# One decision with a preview, for the debrief.
	var town: int = actions.treasury()["capital_unit"]
	err = actions.start_trial("wells", {"unit": town, "capacity_m3d": 1000.0})
	if err != "":
		return _fail("preview: " + err)
	while actions.trial_state()["running"]:
		OS.delay_msec(20)
	err = actions.plan("wells", {"unit": town, "capacity_m3d": 1000.0})
	if err != "":
		return _fail("plan wells: " + err)
	var planned: int = (scenario["end_year"] - scenario["start_year"] + 1) * 4 - 1
	var played := 0
	while actions.run_status()["phase"] == "playing" and played <= planned:
		if not actions.advance_season():
			return _fail("season %d: %s" % [played, actions.last_error()])
		played += 1
	var status: Dictionary = actions.run_status()
	if played != planned or status["phase"] != "ended" or actions.status() != "completed":
		return _fail("played %d of %d seasons, %s, %s" % [played, planned, status["phase"], actions.status()])
	if actions.advance_season():
		return _fail("a completed run went on")
	var d: Dictionary = actions.debrief()
	if not d["ended"] or d["lost"] != "" or d["headline"] == "" or d["objectives"].is_empty():
		return _fail("debrief: %s" % d)
	if d["series"]["t"].size() != played or d["decisions"].is_empty() or not d["decisions"][0]["previewed"]:
		return _fail("debrief record: %d seasons, decisions %s" % [d["series"]["t"].size(), d["decisions"]])
	if d["decisions"][0]["outcomes"].is_empty():
		return _fail("the previewed decision has no actual effect: %s" % d["decisions"][0])
	print("%s (%.1f points)" % [d["headline"], d["points"]])
	if d["won"]:
		return _fail("one order wins %s: measure its targets again with examples/modes_run.rs (docs/modules/modes.md, section 2)" % scenario["id"])
	for o in d["objectives"]:
		print("   %s Reached %s: %s" % [o["text"], o["value"], "met" if o["met"] else "missed"])
	err = actions.continue_free_play()
	if err != "" or not actions.advance_season() or actions.run_status()["phase"] != "free_play":
		return _fail("free play: %s %s" % [err, actions.last_error()])
	err = _opposition(actions, sim)
	if err != "":
		return _fail("opposition: " + err)
	err = _politics(actions, sim)
	if err != "":
		return _fail("politics: " + err)
	# Sandbox: levers apply, nothing is scored.
	err = _load(actions, sim, {"mode": "sandbox", "warming_k": 2.0, "demand_factor": 3.0, "free_money": true, "all_knowledge": true})
	if err != "":
		return _fail("sandbox: " + err)
	for i in 4:
		if not actions.advance_season():
			return _fail("sandbox season %d: %s" % [i, actions.last_error()])
	status = actions.run_status()
	if status["scored"] or status["levers"]["warming_k"] != 2.0 or actions.treasury()["debt_meur"] > 0.0:
		return _fail("sandbox state: %s, %s" % [status, actions.treasury()])
	if not actions.set_sandbox_levers({"demand_factor": 1.0}):
		return _fail("the sandbox levers cannot be changed")
	err = _atlantic(actions, sim)
	if err != "":
		return _fail("Atlantic collapse: " + err)
	print("SMOKE MODES OK")
	return 0
