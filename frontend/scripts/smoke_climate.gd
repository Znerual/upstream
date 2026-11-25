extends SceneTree
## Headless smoke test of time and climate: runs the campaign through the end of the record
## (2023) into the simulated weather, checks the continuation, the climate engine and the
## knowledge gates. Run:
##   godot --headless --path frontend -s res://scripts/smoke_climate.gd
## UPSTREAM_SMOKE_UNTIL=YEAR sets the last year (default 2028; 2100 plays the whole campaign).
## UPSTREAM_SMOKE_DUMP=PREFIX writes PREFIX-seasons.csv (water balance per season) and PREFIX-daily.csv
## (daily discharge at the outlet) for the analysis of a campaign (see docs/modules/climate-game.md).

const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")


func _fail(message: String) -> int:
	printerr("SMOKE CLIMATE FAIL: ", message)
	return 1


func _init() -> void:
	quit(_run())


func _run() -> int:
	var until := 2028
	if OS.get_environment("UPSTREAM_SMOKE_UNTIL") != "":
		until = int(OS.get_environment("UPSTREAM_SMOKE_UNTIL"))
	var sim = Native.make("UpstreamSim")
	var err: String = sim.load(DataPaths.package_dir())
	if err != "":
		return _fail("simulation: " + err)
	var climate = Native.make("UpstreamClimate")
	climate.bind(sim)
	if not climate.available():
		return _fail("the package has no climate files (run export_climate)")
	var era: Dictionary = climate.era()
	if era["simulated"] or era["year"] != 1950:
		return _fail("campaign should start in the record in 1950: %s" % era)
	if not era["can_continue"]:
		return _fail("no weather generator in the package")
	var start: Dictionary = climate.status()
	print("start: %d, %.2f K, %.1f ppm, country %.1f Mt" % [start["year"], start["temperature"], start["co2"], start["player_mt"]])

	var dump_prefix := OS.get_environment("UPSTREAM_SMOKE_DUMP")
	var seasons_csv: FileAccess = null
	var daily_csv: FileAccess = null
	if dump_prefix != "":
		seasons_csv = FileAccess.open(dump_prefix + "-seasons.csv", FileAccess.WRITE)
		daily_csv = FileAccess.open(dump_prefix + "-daily.csv", FileAccess.WRITE)
		seasons_csv.store_line("year,season,start,days,precipitation,rain,snowfall,melt,evapotranspiration,discharge,temperature_k,co2_ppm")
		daily_csv.store_line("date,q_m3s")
	var first_simulated := ""
	var record_precip := 0.0
	var record_n := 0
	var sim_precip := 0.0
	var sim_n := 0
	var sim_temp_flow := 0.0
	var seasons := 0
	while sim.can_advance() and int(sim.current_year()) <= until:
		var label := "%s %d" % [sim.current_season(), sim.current_year()]
		if not sim.advance_season():
			return _fail("advance failed at " + label)
		seasons += 1
		var r: Dictionary = sim.last_season()
		if is_nan(r["discharge"]) or r["discharge"] < 0.0 or is_nan(r["precipitation"]):
			return _fail("implausible season " + label)
		# The GPU path keeps the land stores in f32 (docs/modules/gpu.md): its seasons close to 1e-3 mm.
		if absf(r["balance_error"]) > (1e-3 if sim.compute_info().get("gpu", false) else 1e-6):
			return _fail("water balance error " + str(r["balance_error"]) + " in " + label)
		if seasons_csv != null:
			var status: Dictionary = climate.status()
			seasons_csv.store_line("%d,%s,%s,%d,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.3f,%.2f" % [r["year"], r["code"], r["start"], r["days"], r["precipitation"], r["rain"], r["snowfall"], r["melt"], r["evapotranspiration"], r["discharge"], status["temperature"], status["co2"]])
			var q: PackedFloat32Array = sim.daily_discharge()
			var t0 := Time.get_unix_time_from_datetime_string(String(r["start"]) + "T00:00:00")
			for i in q.size():
				daily_csv.store_line("%s,%.5f" % [Time.get_date_string_from_unix_time(int(t0) + i * 86400), q[i]])
		var simulated: bool = r["end"] > "2023-12-31"
		if simulated:
			if first_simulated == "":
				first_simulated = label
				if not is_nan(r["observed_discharge"]) and r["observed_days"] > 0 and r["start"] > "2023-12-31":
					return _fail("generated season has observed discharge")
			if r["start"] > "2023-12-31":
				sim_precip += r["precipitation"]
				sim_n += 1
		elif r["year"] >= 1991:
			record_precip += r["precipitation"]
			record_n += 1
	print("seasons played: ", seasons, ", first season with simulated weather: ", first_simulated)
	if first_simulated != "Winter 2024":
		return _fail("the weather should turn simulated in winter 2024, got " + first_simulated)
	# Precipitation per season of the simulated weather is of the order of the record's.
	var record_mean := record_precip / record_n
	var sim_mean := sim_precip / sim_n
	print("mean precipitation per season: record 1991-2023 %.0f mm, simulated %.0f mm" % [record_mean, sim_mean])
	if sim_mean < 0.6 * record_mean or sim_mean > 1.6 * record_mean:
		return _fail("simulated precipitation is off: %.0f against %.0f mm" % [sim_mean, record_mean])

	var st: Dictionary = climate.status()
	print("climate %d: %.2f K, %.1f ppm, world %.1f GtCO2, country %.1f Mt, forcing %.2f W/m2" % [st["year"], st["temperature"], st["co2"], st["world_co2_gt"], st["player_mt"], st["erf"]])
	if st["year"] < until or st["temperature"] < 1.0 or st["temperature"] > 5.0:
		return _fail("global temperature implausible")
	if st["co2"] < 405.0 or st["co2"] > 1000.0:
		return _fail("CO2 implausible")
	era = climate.era()
	if not era["simulated"] or era["warming_k"] < 0.0:
		return _fail("era after the record should be simulated with a warming")
	var hist: Dictionary = climate.history()
	if hist["years"].size() != st["year"] - 1950 + 1:
		return _fail("one engine step per game year expected")

	# Knowledge gates: nothing about the future without research.
	if climate.knowledge_level() != 0 or climate.plume(-1.0)["ok"]:
		return _fail("plume must be locked without the research node")
	if climate.preview_lines().size() == 0:
		return _fail("no preview lines")
	if sim.grant_node("climate_downscaling") != "" and sim.grant_node("ghg_scenarios") != "":
		print("note: could not grant the research nodes")
	sim.grant_node("ghg_scenarios")
	var plume: Dictionary = climate.plume(-1.0)
	if not plume["ok"]:
		return _fail("plume after research: %s" % plume.get("error", ""))
	var n: int = plume["years"].size()
	if n == 0:
		print("horizon reached: no future left to preview")
		print("SMOKE CLIMATE OK")
		return 0
	print("plume to %d: %.2f K (%.2f to %.2f)" % [plume["years"][n - 1], plume["central"][n - 1], plume["low"][n - 1], plume["high"][n - 1]])
	if not (plume["low"][n - 1] <= plume["central"][n - 1] and plume["central"][n - 1] <= plume["high"][n - 1]):
		return _fail("plume is not ordered")
	var cut: Dictionary = climate.plume(0.2)
	if not (cut["central"][n - 1] < plume["central"][n - 1]):
		return _fail("a deeper cut should end cooler")
	print("SMOKE CLIMATE OK")
	return 0
