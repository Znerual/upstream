extends RefCounted
## Controller of the player actions: owns the `UpstreamActions` object of the Rust extension,
## the current build tool and its parameters. It holds no rules; costs, validity, effects and
## the season loop are in Rust (`sim/upstream-godot/src/actions.rs`).
##
## Tools (kind strings of the Rust API): reservoir, wells, pipeline, treatment, station,
## flood_protection, land_use, wastewater, wetland, floodplain (or polder), storm_water, soil_care,
## hydropower, hydropower_upgrade, pumped_storage, wind_park, solar_park, river_restoration, fish_pass, hazard_protection, infiltration_basin, injection_well,
## bank_filtration, desalination, emergency_power, elevated_storage.

signal tool_changed
signal selection_changed
signal season_played
## An order was given or taken back outside the Projects page (climate window).
signal orders_changed

const DataPaths := preload("res://scripts/data_paths.gd")
const REGIONS_ENV := "UPSTREAM_REGIONS"
const REGION_ENV := "UPSTREAM_REGION"
const STRESS_ENV := "UPSTREAM_DEMAND_STRESS"

## Tools of the action bar: id, button text, parameter name, slider range, default, unit text.
const TOOLS := [
	{"id": "reservoir", "name": "Reservoir", "param": "capacity_mm3", "min": 0.2, "max": 20.0, "step": 0.1, "default": 2.0, "unit": "Mm3"},
	{"id": "wells", "name": "Wells", "param": "capacity_m3d", "min": 250.0, "max": 5000.0, "step": 250.0, "default": 1000.0, "unit": "m3/day"},
	{"id": "pipeline", "name": "Pipeline", "param": "capacity_m3d", "min": 100.0, "max": 5000.0, "step": 100.0, "default": 500.0, "unit": "m3/day"},
	{"id": "treatment", "name": "Plant", "param": "capacity_m3d", "min": 250.0, "max": 10000.0, "step": 250.0, "default": 1000.0, "unit": "m3/day"},
	# Fresh water from the sea or brackish groundwater; shown when the map has either (package file
	# saline.csv).
	{"id": "desalination", "name": "Desalination", "param": "capacity_m3d", "min": 1000.0, "max": 100000.0, "step": 1000.0, "default": 10000.0, "unit": "m3/day", "needs": "saline"},
	{"id": "station", "name": "Station", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": ""},
	# Levees and walls of one unit: protect its flood-zone people to the design return period.
	{"id": "flood_protection", "name": "Levees", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": ""},
	# Landscape tools (landuse.gd): the controls and the rules are in landuse.gd and Rust.
	{"id": "landuse", "name": "Land use", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "land_use", "landscape": true},
	{"id": "wastewater", "name": "Sewage", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "wastewater", "landscape": true},
	# Drain or restore wetland (wetland_tool.gd); shown when the package has a wetland layer.
	{"id": "wetland", "name": "Wetland", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "wetland", "landscape": true, "needs": "wetlands"},
	# Floodplains and polders, storm water in towns, soil care on fields (flood_tool.gd).
	{"id": "floodplain", "name": "Floodplain", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "floodplain", "landscape": true},
	{"id": "storm_water", "name": "Storm water", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "storm_water", "landscape": true, "needs": "landcover"},
	{"id": "soil_care", "name": "Soil care", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "soil_care", "landscape": true, "needs": "landcover"},
	{"id": "buffer_strip", "name": "Buffer strips", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "buffer_strip", "landscape": true, "needs": "landcover"},
	# Managed aquifer recharge (docs/modules/managed-recharge.md): basins on the river's surplus,
	# injection wells for treated wastewater, wells that filter river water through the bank.
	{"id": "infiltration_basin", "name": "Recharge basin", "param": "capacity_m3d", "min": 500.0, "max": 20000.0, "step": 500.0, "default": 5000.0, "unit": "m3/day", "needs": "aquifer"},
	{"id": "injection_well", "name": "Injection well", "param": "capacity_m3d", "min": 100.0, "max": 5000.0, "step": 100.0, "default": 500.0, "unit": "m3/day", "needs": "aquifer"},
	{"id": "bank_filtration", "name": "Bank filtration", "param": "capacity_m3d", "min": 250.0, "max": 10000.0, "step": 250.0, "default": 2000.0, "unit": "m3/day", "needs": "aquifer"},
	# Hydropower (docs/modules/hydropower.md): a new run-of-river plant, an upgrade of the largest
	# plant of a unit, pumped storage in the mountains; shown when the game has hydropower tables.
	{"id": "hydropower", "name": "Hydropower", "param": "capacity_mw", "min": 5.0, "max": 400.0, "step": 5.0, "default": 30.0, "unit": "MW", "needs": "hydropower"},
	{"id": "hydropower_upgrade", "name": "Upgrade", "param": "capacity_mw", "min": 5.0, "max": 200.0, "step": 5.0, "default": 20.0, "unit": "MW", "needs": "hydropower"},
	{"id": "pumped_storage", "name": "Pumped storage", "param": "capacity_mw", "min": 50.0, "max": 1000.0, "step": 50.0, "default": 300.0, "unit": "MW", "needs": "hydropower"},
	# Wind and solar parks (docs/modules/hydropower.md); shown with the hourly electricity balance only.
	{"id": "wind_park", "name": "Wind park", "param": "capacity_mw", "min": 5.0, "max": 200.0, "step": 5.0, "default": 30.0, "unit": "MW", "needs": "parks"},
	{"id": "solar_park", "name": "Solar park", "param": "capacity_mw", "min": 5.0, "max": 200.0, "step": 5.0, "default": 20.0, "unit": "MW", "needs": "parks"},
	# Fish passes at the dams and weirs of a unit (docs/modules/ecology.md): continuity of the status.
	{"id": "river_restoration", "name": "River restoration", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "kind": "river_restoration", "landscape": true, "needs": "ecology"},
	{"id": "fish_pass", "name": "Fish pass", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "needs": "ecology"},
	# Torrent and avalanche protection of a unit's supply works (docs/modules/hazards.md).
	{"id": "hazard_protection", "name": "Protection", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "needs": "hazards"},
	# Water through a large outage of electricity (docs/modules/outage.md); shown when the game has them.
	{"id": "emergency_power", "name": "Emergency power", "param": "", "min": 0.0, "max": 0.0, "step": 1.0, "default": 0.0, "unit": "", "needs": "outages"},
	{"id": "elevated_storage", "name": "Elevated tanks", "param": "capacity_m3", "min": 250.0, "max": 20000.0, "step": 250.0, "default": 1000.0, "unit": "m3", "needs": "outages"},
]

const LandUse := preload("res://scripts/landuse.gd")
const Native := preload("res://scripts/native.gd")

## Mode of the run for the next load (mode_screen.gd; `UpstreamActions.configure_run`).
static var run_setup := {}

var api  # UpstreamActions
var landuse  # landuse.gd: controls of the landscape tools
var sim  # UpstreamSim
var tool := ""
var capacity := 0.0
var station_type := ""
## Units picked on the map: "unit", or "from" and "to" for the pipeline (-1 = not picked).
var picked := {"unit": -1, "from": -1, "to": -1}


## Connects the campaign of the package in `dir` to `p_sim`. Returns "" or an error message.
static func attach(p_sim, dir: String) -> Object:
	var controller = load("res://scripts/actions.gd").new()
	var err: String = controller._setup(p_sim, dir)
	if err != "":
		push_warning("player actions are not available: " + err)
		return null
	return controller


## Like `attach`, but loads on a worker thread while `screen` (loading.gd) shows the progress.
## Returns the controller, or null when the package has no player actions (the caller then loads
## the plain simulation); a load error is in `screen`.
## With `save` (a file, save_store.gd) the campaign saved there goes on.
static func attach_threaded(p_sim, dir: String, screen, save := "") -> Object:
	var controller = load("res://scripts/actions.gd").new()
	controller.sim = p_sim
	controller.api = Native.make("UpstreamActions")
	var a: Array = controller._load_args()
	controller.api.configure_run(run_setup)
	var err: String = controller.api.start_load(p_sim, dir, a[0], a[1], run_seed(), a[2]) if save == "" else controller.api.start_load_save(p_sim, dir, a[0], save)
	if err == "":
		err = await screen.run(controller.api)
	if err != "":
		if save != "":
			screen.show_save_error(err)
			return null
		push_warning("player actions are not available: " + err)
		return null
	controller._after_load()
	return controller


## The regions directory: UPSTREAM_REGIONS, else `regions/` of the root (data_paths.gd: next to the
## project, or next to the executable of a release).
static func regions_dir() -> String:
	var regions := OS.get_environment(REGIONS_ENV)
	if regions == "":
		regions = DataPaths.root_dir().path_join("regions")
	return regions


## The region whose tables apply: UPSTREAM_REGION, else Austria.
static func region() -> String:
	var name := OS.get_environment(REGION_ENV)
	return name if name != "" else "austria"


## Seed of the run (weather after the record, elections, imported disease): UPSTREAM_SEED, else a new
## one for every game a person plays; automated runs always use 1. The run keeps it
## (`RunSetup.seed`). With one fixed seed every game would lose the same election.
static func run_seed() -> int:
	if OS.get_environment("UPSTREAM_SEED") != "":
		return maxi(int(OS.get_environment("UPSTREAM_SEED")), 0)
	return randi_range(1, 1 << 30) if preload("res://scripts/map_detail.gd").interactive() else 1


## Regions directory, region and demand stress of the environment.
func _load_args() -> Array:
	var regions := regions_dir()
	var name := region()
	var stress := 0.0
	if OS.get_environment(STRESS_ENV) != "":
		stress = float(OS.get_environment(STRESS_ENV))
	return [regions, name, stress]


func _setup(p_sim, dir: String) -> String:
	sim = p_sim
	api = Native.make("UpstreamActions")
	var a := _load_args()
	api.configure_run(run_setup)
	var err: String = api.load(sim, dir, a[0], a[1], run_seed(), a[2])
	_after_load()
	return err


func _after_load() -> void:
	landuse = LandUse.new()
	landuse.setup(self)


## Whether the tool can be used with this package (the wetland tool needs a wetland layer).
func tool_available(id: String) -> bool:
	match tool_def(id).get("needs", ""):
		"wetlands":
			return landuse.wetland.available()
		"landcover":
			var info: Dictionary = api.landscape_info()
			return not info.is_empty() and "landcover" in info.get("components", PackedStringArray())
		"hydropower":
			return api.energy_status().get("available", false)
		"parks":
			return api.energy_status().get("parks_available", false)
		"outages":
			return api.energy_status().get("outages_available", false)
		"ecology":
			return api.ecology_status().get("available", false)
		"hazards":
			return api.hazard_status().get("available", false)
		"aquifer":
			return api.recharge_available()
		"saline":
			return api.desalination_available()
	return true


func tool_def(id: String) -> Dictionary:
	for t in TOOLS:
		if t["id"] == id:
			return t
	return {}


var previews := 0  # previews asked for in this game (the guided tour waits for one)


func select_tool(id: String) -> void:
	tool = id if id != tool else ""
	picked = {"unit": -1, "from": -1, "to": -1}
	landuse.reset()
	var def := tool_def(tool)
	capacity = def.get("default", 0.0)
	station_type = ""
	tool_changed.emit()
	selection_changed.emit()


func set_capacity(value: float) -> void:
	capacity = value
	selection_changed.emit()


func set_station_type(id: String) -> void:
	station_type = id
	selection_changed.emit()


## Handles a click on `unit` in build mode; the pipeline needs two clicks (from, then to).
func pick(unit: int) -> void:
	if tool == "pipeline":
		if picked["from"] < 0 or picked["to"] >= 0:
			picked = {"unit": -1, "from": unit, "to": -1}
		else:
			picked["to"] = unit
	else:
		picked["unit"] = unit
	selection_changed.emit()


## Parameters of the current tool for `quote`, `plan` and `preview`; `hover_unit` replaces a
## missing pick so that the quote follows the mouse.
func params(hover_unit := -1) -> Dictionary:
	var def := tool_def(tool)
	var p := {}
	match tool:
		"reservoir", "wells", "treatment", "hydropower", "hydropower_upgrade", "pumped_storage", "wind_park", "solar_park", "infiltration_basin", "injection_well", "bank_filtration", "desalination", "elevated_storage":
			p["unit"] = picked["unit"] if picked["unit"] >= 0 else hover_unit
			p[def["param"]] = capacity
			p.merge(landuse.extra_params(tool))
		"landuse", "wastewater", "wetland", "floodplain", "storm_water", "soil_care", "buffer_strip", "river_restoration":
			p["unit"] = picked["unit"] if picked["unit"] >= 0 else hover_unit
			p.merge(landuse.extra_params(tool))
		"flood_protection", "fish_pass", "hazard_protection", "emergency_power":
			p["unit"] = picked["unit"] if picked["unit"] >= 0 else hover_unit
		"pipeline":
			p["from"] = picked["from"] if picked["from"] >= 0 else hover_unit
			p["to"] = picked["to"] if picked["to"] >= 0 else (hover_unit if picked["from"] >= 0 else -1)
			p["capacity_m3d"] = capacity
		"station":
			p["type"] = station_type
			var per_unit := true
			for s in api.buildable_stations():
				if s["id"] == station_type:
					per_unit = s["per_unit"]
			p["unit"] = (picked["unit"] if picked["unit"] >= 0 else hover_unit) if per_unit else -1
	return p


## Kind string of the Rust API for the current tool (the landscape tools have their own).
func kind() -> String:
	if tool == "floodplain":
		return landuse.flood.kind()
	return tool_def(tool).get("kind", tool)


func quote(hover_unit := -1) -> Dictionary:
	if tool == "":
		return {"ok": false, "error": "choose a tool"}
	return api.quote(kind(), params(hover_unit))


func order() -> String:
	var err: String = api.plan(kind(), params())
	if err == "":
		picked = {"unit": -1, "from": -1, "to": -1}
		selection_changed.emit()
	return err


## Starts the preview "with and without the work" of the current tool (work_preview.gd); "" or why there is none.
func start_trial() -> String:
	previews += 1
	return api.start_trial(kind(), params())


## What the planned station would tell (work_preview.gd).
func station_preview() -> Dictionary:
	previews += 1
	return api.station_preview(params())


## The slower preview of the water alone: the range of the river flow over 24 courses of the weather.
func preview() -> Dictionary:
	previews += 1
	return api.preview(kind(), params())


func advance() -> bool:
	var ok: bool = api.advance_season()
	if ok:
		season_played.emit()
	return ok


## "12.3" style money text in million EUR.
static func meur(value: float) -> String:
	if absf(value) >= 100.0:
		return "%.0f M EUR" % value
	if absf(value) >= 10.0:
		return "%.1f M EUR" % value
	return "%.2f M EUR" % value
