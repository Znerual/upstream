extends Node3D
## Map scene: builds the low-poly terrain from the Rust extension and drives the season
## loop. The map views (what the player is allowed to see, from owned knowledge and the
## monitoring network) are `views.gd`.
##
## Environment variables for automated runs:
##   UPSTREAM_LANG=de|en    language of the interface (language.gd; automated runs are English without it)
##   UPSTREAM_SEASONS=N     advance N seasons before the screenshot
##   UPSTREAM_PLAN_LAW=id=L[,id=L]  queue laws at these levels before the first season (law window)
##   UPSTREAM_PLAN_FLOODPLAIN=unit=ha[,unit=ha]  order floodplain reconnections before the first season
##                          (built after 8 seasons; screenshots of the Floodplains view)
##   UPSTREAM_PLAN_RECHARGE=kind:unit=m3d[,...]  order managed-recharge works before the first season
##   UPSTREAM_PLAN_STORM=unit=percent[,...]  order storm-water retention basins before the first season
##   UPSTREAM_SCREENSHOT=P  save a PNG of the viewport to P, then quit
##   UPSTREAM_TOOL=ID       open build mode with the tool (reservoir, wells, pipeline, treatment, station, landuse, wastewater,
##                          wetland, floodplain, storm_water, soil_care, hydropower, hydropower_upgrade, pumped_storage; UPSTREAM_WETLAND_SHARE=P sets the wetland
##                          target, see wetland_tool.gd; the floodplain and storm-water settings are in flood_tool.gd)
##   UPSTREAM_PICK=N        pick unit N with that tool (UPSTREAM_PICK2=M picks the pipeline target)
##   UPSTREAM_PREVIEW=1     show the preview ghost of the tool
##   UPSTREAM_ORDER=1       order the picked project (it appears in the project queue)
##   UPSTREAM_PANEL=ID      open a window: research, law, supply, budget, climate (climate_end: scrolled to the summits;
##                          law_health, law_land, law_buildings, law_energy, law_food and law_transport: the law window at its Public health,
##                          Land, fields and roads, Towns and buildings, Energy and hydropower, Food and trade or Public transport section; energy, food: the
##                          Energy and Food windows; energy_map: the balance of the federal states on the map); economy: the Economy window (only with the economic model on)
##                          diplomacy, politics: the windows of these names;
##                          why, why:<id>[>id...]: the chain of causes, its questions or a trail of pages (explain.gd);
##                          balance[:country|above:N|unit:N][,year][,m3]: the water balance (water_balance.gd);
##                          advisors: all five advisors in the season report (advisors.gd)
##   UPSTREAM_TUTORIAL=1|ID  start the guided tour, at step ID (tutorial.gd)
##   UPSTREAM_LAW_SLIDER=id=L  set the slider of law id to L in the law window (shows its quote)
##   UPSTREAM_SUMMARY=1     show the end-of-season summary in the screenshot (automated runs hide it)
##   UPSTREAM_HIDE_MESSAGES=1  hide the season summary even with UPSTREAM_SUMMARY
##   UPSTREAM_INTRO=1|0     show or skip the introduction (shown in interactive games only, intro.gd)
##   UPSTREAM_NEWS=paper|1|archive  show the folded newspaper, the latest front page or the archive of
##                          world news (automated runs hide the paper otherwise, news.gd)
##   UPSTREAM_NEWS_PAGE=N   open front page N of the newspaper archive (0 = oldest, -1 = latest)
##   UPSTREAM_ABOUT=1       open the About window (technical details of the map) for the screenshot
##   UPSTREAM_MAP_DETAIL=coarse|fine|ask  the map detail of a map with variants (map_detail.gd); with ask
##                          and UPSTREAM_SCREENSHOT the start screen is saved to P and the game quits
##   UPSTREAM_FIGURE=KEY    open the history chart of a key figure of the season report (delivered,
##                          safe, money, approval; hud.gd FIGURE_AXES), enlarged
##   UPSTREAM_CHART_ENLARGE=TEXT, UPSTREAM_CHART_ZOOM=F  enlarge (and zoom) a chart (chart.gd)
##   UPSTREAM_WEATHER_DAY=F weather of the last season at day F on the map (weather.gd)
##   UPSTREAM_WEATHER_BENCH=S  print the mean frame time over S seconds with and without the weather
##   UPSTREAM_NAV_BENCH=1   print the time of a frame while the map pans and zooms
##   UPSTREAM_HOVER_UNIT=N  show unit N as the hovered unit in the status line
##   UPSTREAM_ZOOM=F, UPSTREAM_FOCUS=x,z  close-up camera (see _dev_camera)
##   UPSTREAM_SITES_YEAR=Y  show the settlements and industry of year Y (the history control of the
##                          water use view; the game year is unchanged, see sites.gd)
##   UPSTREAM_MODE=campaign:YEAR|scenario:ID|sandbox[:...]|ask  the mode of the run (mode_screen.gd)
##   UPSTREAM_PLAY_ON=1     continue a completed run as free play before the screenshot
##   UPSTREAM_DEMAND_STRESS=F  sandbox factor on all water demands (see actions.gd)
##   UPSTREAM_DEV_KEEP_OFFICE=1  development: a lost election has no effect and no other loss ends the run
##   UPSTREAM_DEV_OPPOSITION=1   development: the run starts in opposition (laws by motions, docs/modules/society.md)
##   UPSTREAM_DEV_OFFERS=1  development: the run starts after a narrow victory, with a coalition partner to choose
##   UPSTREAM_ACCEPT_OFFER=1  take the first offer of a coalition before the first season (with UPSTREAM_DEV_OFFERS)
##   UPSTREAM_LOAD=PATH|latest  go on with a saved campaign (save_store.gd); UPSTREAM_SAVES=DIR keeps the saves
##                          in another folder; UPSTREAM_START=1|0 show or skip the start screen (start_screen.gd);
##                          UPSTREAM_PANEL=save|load|quick_load opens the window of the saves (saves.gd)
##   UPSTREAM_LOADING_SHOTS=DIR  save screenshots of the loading screen at every stage (loading.gd)
## The view and the knowledge of the player are set by UPSTREAM_VIEW, UPSTREAM_INSPECT and
## UPSTREAM_DEV_PRESET (see views.gd and sim/upstream-godot/src/views_godot.rs).

const DataPaths := preload("res://scripts/data_paths.gd")
const MapDetail := preload("res://scripts/map_detail.gd")
const Audio := preload("res://scripts/audio.gd")
const Hud := preload("res://scripts/hud.gd")
const Layout := preload("res://scripts/layout.gd")
const Views := preload("res://scripts/views.gd")
const Actions := preload("res://scripts/actions.gd")
const Health := preload("res://scripts/health.gd")
const Diplomacy := preload("res://scripts/diplomacy.gd")
const Politics := preload("res://scripts/politics.gd")
const Economy := preload("res://scripts/economy.gd")
const DangerMap := preload("res://scripts/danger_map.gd")
const TransportMap := preload("res://scripts/transport_map.gd")
const Energy := preload("res://scripts/energy.gd")
const Food := preload("res://scripts/food.gd")
const BuildMode := preload("res://scripts/build_mode.gd")
const ActionPanels := preload("res://scripts/action_panels.gd")
const ClimatePanel := preload("res://scripts/climate_panel.gd")
const Continent := preload("res://scripts/continent.gd")
const ModeScreen := preload("res://scripts/mode_screen.gd")
const RunPanel := preload("res://scripts/run_panel.gd")
const Native := preload("res://scripts/native.gd")
const Sites := preload("res://scripts/sites.gd")
const EscapeKey := preload("res://scripts/escape.gd")
const Intro := preload("res://scripts/intro.gd")
const News := preload("res://scripts/news.gd")
const Loading := preload("res://scripts/loading.gd")
const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Weather := preload("res://scripts/weather.gd")
const SaveStore := preload("res://scripts/save_store.gd")
const Saves := preload("res://scripts/saves.gd")
const StartScreen := preload("res://scripts/start_screen.gd")
const Licence := preload("res://scripts/licence.gd")
const LicenceScreen := preload("res://scripts/licence_screen.gd")
const Explain := preload("res://scripts/explain.gd")
const WaterBalance := preload("res://scripts/water_balance.gd")
const Analysis := preload("res://scripts/analysis.gd")
const Goals := preload("res://scripts/goals.gd")
const Tutorial := preload("res://scripts/tutorial.gd")

## Largest distance of the border field, display cells: more than the halo of a border at the
## widest zoom of a country map (about 1.1 cells per pixel there).
const BORDER_CAP_CELLS := 8.0
const MAX_SIZE := 260.0  # largest orthographic size (zoomed out) of a catchment map
var max_size := MAX_SIZE  # raised by _fit_camera for larger maps (a country package) and the continent around them
var basin_size := MAX_SIZE  # size at which the basin fits the free area
var continent  # the sheet around the map (continent.gd) or null

var sim
var terrain
var layout  # screen regions (layout.gd)
var hud
var camera: Camera3D
var terrain_material: ShaderMaterial
var river_material: ShaderMaterial
var views
var sites  # settlements and industry (sites.gd) or null when the package has none
var actions  # player actions (actions.gd) or null when the package has no demand tables
var build_mode
var action_panels
var danger  # simulated avalanche danger on the map (danger_map.gd) or null without player actions
var transport  # roads, railways and the Danube on the map (transport_map.gd) or null without player actions
var economy  # Economy window (economy.gd), empty without the economic model; null without player actions
var climate_panel  # era badge and climate window (climate_panel.gd)
var intro  # introduction (intro.gd)
var news  # newspaper of world events (news.gd) or null without player actions
var saves  # saving and loading (saves.gd) or null without player actions
var weather  # weather of the season on the map (weather.gd)
var run_panel  # mode, objectives and debrief (run_panel.gd) or null without player actions
var explain  # chain of causes (explain.gd) or null without player actions
var balance  # water-balance window (water_balance.gd) or null without player actions
var tutorial  # guided tour (tutorial.gd) or null without player actions
var analysis  # search for regions (analysis.gd) or null without player actions
var goals  # first goals (goals.gd) or null without player actions
var map_centre := Vector3.ZERO
var _dragging := false

signal _reexport_choice(reexport: bool)


func _ready() -> void:
	Language.setup()
	# A library built from other sources (after a merge or checkout without frontend/build.sh)
	# is rebuilt and the game restarted, before any script calls into it (native.gd).
	var library := Native.problem()
	if library != "":
		var note := _library_note("Updating the game library, this takes a minute ...")
		await get_tree().process_frame
		await get_tree().process_frame
		var outcome := Native.rebuild(library)
		if outcome == "restart" or OS.get_environment("UPSTREAM_SCREENSHOT") != "":
			if outcome != "restart":
				printerr("upstream: " + outcome)
			get_tree().quit(0 if outcome == "restart" else 1)
			return
		note.text = outcome
		return
	# A release opens with a licence key (licence.gd): a stored one, else the licence screen asks.
	if Licence.required():
		var stored := Licence.activate_stored()
		if not stored.get("ok", false):
			var gate = LicenceScreen.new()
			add_child(gate)
			gate.setup(stored)
			if OS.get_environment("UPSTREAM_SCREENSHOT") != "":
				printerr("upstream: no valid licence key")
				await _save_screenshot(OS.get_environment("UPSTREAM_SCREENSHOT"))
				return
			await gate.accepted
	var dir := DataPaths.package_dir()
	# A saved campaign goes on with its own package; else the start screen asks (start_screen.gd).
	var save := _save_to_load(dir)
	Actions.run_setup = ModeScreen.from_env()
	if save.is_empty() and StartScreen.wanted():
		var start = StartScreen.new()
		add_child(start)
		start.setup(DataPaths.catchment_title(dir), dir)
		if OS.get_environment("UPSTREAM_SCREENSHOT") != "":
			if OS.get_environment("UPSTREAM_PANEL") == "load":
				start.show_saves()
			await _save_screenshot(OS.get_environment("UPSTREAM_SCREENSHOT"))
			return
		var decision: Array = await start.decided
		save = {"path": decision[0], "dir": decision[1]}
		Actions.run_setup = start.run_setup
	var save_path: String = save.get("path", "")
	if save_path != "":
		dir = save["dir"]
	# A map in more than one detail (the country at 10 and 5 km units): the wanted one, else the
	# player chooses on the start screen (map_detail.gd).
	var resolved := MapDetail.resolve(dir) if save_path == "" else dir
	if resolved == "":
		var screen = MapDetail.new()
		add_child(screen)
		screen.setup(DataPaths.catchment_title(dir), MapDetail.variants(dir))
		var shot := OS.get_environment("UPSTREAM_SCREENSHOT")
		if shot != "":
			for i in 5:
				await get_tree().process_frame
			print("screenshot ", shot, " result=", get_viewport().get_texture().get_image().save_png(shot))
			get_tree().quit(0)
			return
		resolved = await screen.chosen
	dir = resolved
	# Every later DataPaths.package_dir() (views, checks) reads the chosen package.
	OS.set_environment(DataPaths.ENV_VAR, dir)
	# A package made from other region tables, inputs or exporter code than the checkout is offered
	# for re-export (native.gd); automated runs only warn (frontend/check.sh checks the package).
	var stale := Native.package_problem(dir)
	if not stale.is_empty() and not await _offer_reexport(dir, stale):
		return
	terrain = Native.make("UpstreamTerrain")
	var err: String = terrain.load(dir)
	if err != "":
		push_error("terrain: " + err)
		return
	# The package loads on a worker thread behind the loading screen (loading.gd).
	var loading = Loading.new()
	add_child(loading)
	loading.setup(DataPaths.catchment_title(dir), dir)
	var load_started := Time.get_ticks_msec()
	sim = Native.make("UpstreamSim")
	actions = await Actions.attach_threaded(sim, dir, loading, save_path)
	if actions == null and (save_path != "" or not Actions.run_setup.is_empty()):
		# The loading screen says why and leads back; an automated run ends there.
		if OS.get_environment("UPSTREAM_SCREENSHOT") != "":
			_save_screenshot(OS.get_environment("UPSTREAM_SCREENSHOT"))
		return
	if actions == null:
		# The regions give the flood rules of the Floodplains view ("" in an exported game without them).
		var regions: String = Actions.regions_dir()
		err = sim.start_load(dir, regions if DirAccess.dir_exists_absolute(regions) else "")
		if err == "":
			err = await loading.run(sim)
		if err != "":
			loading.show_error(err)
			push_error("simulation: " + err)
			return
	var loaded_ms := Time.get_ticks_msec() - load_started
	await loading.start_map()

	_build_environment()
	_build_map()
	_build_camera()
	_fit_smoothing()
	get_viewport().size_changed.connect(_fit_smoothing)
	continent = Continent.new()
	add_child(continent)
	if not continent.setup(terrain, terrain_material, DataPaths.catchment_title(dir)):
		continent.queue_free()
		continent = null
	layout = Layout.new()
	add_child(layout)
	layout.build()
	hud = Hud.new()
	add_child(hud)
	hud.setup(sim, terrain, layout, dir)
	hud.next_season_pressed.connect(_advance)
	views = Views.new()
	add_child(views)
	views.setup(sim, terrain, camera, terrain_material, river_material, layout)
	# Foreign units (owners.csv of a country package): simulated, not governed.
	views.set_owners(actions.api.unit_owners() if actions != null else sim.unit_owner_ids())
	views.hover_changed.connect(func(unit: int): hud.set_hover(unit, views.current, views.owner_of(unit)))
	weather = Weather.new()
	add_child(weather)
	weather.setup(sim, camera, terrain_material, layout, views)
	weather.finished.connect(func(): hud.show_summary())
	sites = Sites.new()
	add_child(sites)
	if sites.setup(sim, terrain, camera, views, dir):
		views.attach_sites(sites)
		# The gauge label gives way to the town labels like any map label.
		sites.add_map_label($GaugeLabel, 1500.0)
		if continent != null:
			sites.attach_continent(continent)
	else:
		sites.queue_free()
		sites = null
	if actions != null:
		_build_actions()
	hud.attach_actions(actions)
	# The lead story of a season puts its place in focus on the map (attention, docs/ui-design.md).
	hud.sites = sites
	hud.focus_requested.connect(func(units: PackedInt32Array, kicker: String, line: String): views.set_focus(units, kicker, line))
	climate_panel = ClimatePanel.new()
	climate_panel.world = action_panels.world if action_panels != null else null
	add_child(climate_panel)
	climate_panel.setup(sim, actions, layout)
	if actions != null:
		_build_explanations()
		news = News.new()
		add_child(news)
		news.explain = explain
		news.economy = economy
		news.setup(actions.api, layout)
		actions.tool_changed.connect(func(): news.make_room(actions.tool != ""))
		run_panel = RunPanel.new()
		add_child(run_panel)
		run_panel.setup(actions.api, layout, hud.season_page)
		run_panel.free_play_started.connect(_refresh_all)
		run_panel.new_run_requested.connect(new_run)
		hud.run_panel = run_panel
		saves = Saves.new()
		add_child(saves)
		saves.setup(actions.api, sim, layout, dir, hud.catchment, interface_state)
		saves.load_requested.connect(load_save)
		_build_menu()
		_restore_interface()
		# A game that asked for the economic model and goes without it says so (docs/modules/economy.md, section 1).
		if actions.api.economy_note() != "":
			saves.notice(actions.api.economy_note())
		elif actions.api.avalanche_note() != "":
			saves.notice(actions.api.avalanche_note())
	hud.refresh()
	# The docks take space: zoom so that the whole map fits into the free area.
	await get_tree().process_frame
	await get_tree().process_frame
	_fit_camera(dir)
	if sites != null:
		sites.set_reference_zoom(basin_size)
	_dev_camera()
	print("upstream: package loaded in %.1f s, map built in %.1f s" % [loaded_ms / 1000.0, loading.map_ms() / 1000.0])
	loading.close()

	intro = Intro.new()
	add_child(intro)
	intro.setup(layout, hud.catchment, actions != null)
	hud.intro_requested.connect(intro.open)
	add_child(EscapeKey.new(self))
	if tutorial != null:
		hud.tour_requested.connect(tutorial.start)
		intro.tour_requested.connect(tutorial.start)
		intro.closed.connect(goals.begin)
	if tutorial != null and Tutorial.wanted() and save_path == "":
		tutorial.start()
	elif Intro.wanted() and save_path == "":
		intro.open()
	elif goals != null and OS.get_environment(Goals.ENV_VAR) == "1":
		goals.begin()
	Audio.attach(self, sim)

	var shot := OS.get_environment("UPSTREAM_SCREENSHOT")
	if shot != "":
		_screenshot_run(shot)


## The save UPSTREAM_LOAD asks for: {path, dir}, {} when none is asked for or it cannot be used.
## The variable is used once, so that a later restart of the scene starts at the start screen.
func _save_to_load(dir: String) -> Dictionary:
	var wanted_save := OS.get_environment(SaveStore.LOAD_ENV)
	if wanted_save == "":
		return {}
	OS.set_environment(SaveStore.LOAD_ENV, "")
	if wanted_save == "latest":
		var newest := SaveStore.latest(SaveStore.list(dir))
		if newest.is_empty():
			push_warning("%s=latest: there is no save that can be loaded" % SaveStore.LOAD_ENV)
		return newest
	var head: Dictionary = Native.make("UpstreamActions").save_header(wanted_save)
	var package: String = SaveStore.package_of(head["package"], dir) if head["ok"] else ""
	# A damaged file or a missing map: the load with the present package says what is wrong.
	return {"path": wanted_save, "dir": package if package != "" else dir}


## Loads the save at `path` with the package in `dir`: the running campaign is dropped and the
## scene starts again with the save.
func load_save(path: String, dir: String) -> void:
	OS.set_environment(SaveStore.LOAD_ENV, path)
	OS.set_environment(DataPaths.ENV_VAR, dir)
	_restart_scene()


func _restart_scene() -> void:
	# Nothing may ask the simulation between here and the new scene.
	process_mode = Node.PROCESS_MODE_DISABLED
	actions.api.unload()
	get_tree().reload_current_scene()


## State of the interface that a save keeps beside the campaign (histories of the charts, what the
## player has seen). Only plain data; given back by `_restore_interface`.
func interface_state() -> Dictionary:
	var state := {"hud": hud.save_state(), "views": views.save_state(), "news": news.save_state(),
		"explain": explain.save_state(), "balance": balance.save_state(), "tutorial": tutorial.save_state(),
		"analysis": analysis.save_state(), "goals": goals.save_state()}
	# Only a game with the economic model has a history of it; other saves stay as they were.
	if economy != null and economy.on():
		state["economy"] = economy.save_state()
	return state


func _restore_interface() -> void:
	var loaded: Dictionary = actions.api.loaded_save()
	if loaded.is_empty():
		return
	var state = Marshalls.base64_to_variant(loaded["frontend"])
	if state is Dictionary:
		hud.restore_state(state.get("hud", {}))
		views.restore_state(state.get("views", {}))
		news.restore_state(state.get("news", {}))
		explain.restore_state(state.get("explain", {}))
		balance.restore_state(state.get("balance", {}))
		analysis.refresh()
		analysis.restore_state(state.get("analysis", {}))
		goals.restore_state(state.get("goals", {}))
		tutorial.restore_state(state.get("tutorial", {}))
		economy.restore_state(state.get("economy", {}))
	economy.refresh()
	danger.refresh()
	climate_panel.refresh()
	action_panels.refresh()
	if loaded["path_warning"] != "":
		saves.notice(loaded["path_warning"])


## Saves a screenshot of the screen to `path` and quits (screens before the map).
func _save_screenshot(path: String) -> void:
	for i in 5:
		await get_tree().process_frame
	print("screenshot ", path, " result=", get_viewport().get_texture().get_image().save_png(path))
	get_tree().quit(0)


## Development: UPSTREAM_ZOOM=F multiplies the zoom (F below 1 zooms in) and UPSTREAM_FOCUS=x,z
## (map cells) centres the view on a point, for close-up screenshots.
func _dev_camera() -> void:
	var focus := OS.get_environment("UPSTREAM_FOCUS")
	var zoom := OS.get_environment("UPSTREAM_ZOOM")
	if zoom != "":
		_set_view_size(clampf(camera.size * float(zoom), 15.0, max_size))
	if focus != "" and "," in focus:
		var parts := focus.split(",")
		var x := float(parts[0])
		var z := float(parts[1])
		var target := Vector3(x, terrain_height_at(x, z), z)
		camera.position = target + camera.transform.basis.z * _camera_back
		camera.h_offset = 0.0
		camera.v_offset = 0.0


func terrain_height_at(x: float, z: float) -> float:
	return sim.ground_height(x, z)


## Full-screen notice about the game library; returns its label.
## Shows why the package is stale and offers to re-export it. Returns true when the game should
## start with the package as it is; quits for the restart after a successful re-export.
## UPSTREAM_REEXPORT=1 re-exports without asking; screenshot runs otherwise only print a warning.
func _offer_reexport(dir: String, stale: Dictionary) -> bool:
	var problems: PackedStringArray = stale["problems"]
	var detail := "\n".join(problems.slice(0, 8)) + ("\n..." if problems.size() > 8 else "")
	var auto := OS.get_environment("UPSTREAM_REEXPORT") == "1"
	if not auto and (OS.get_environment("UPSTREAM_SCREENSHOT") != "" or OS.get_environment("UPSTREAM_THEME_CHECK") != ""):
		printerr("upstream: %s %s\n%s" % [stale["message"], dir, detail])
		return true
	var note := _library_note("%s\n%s\n\n%s" % [stale["message"], dir, detail])
	if not auto:
		var bar := HBoxContainer.new()
		bar.alignment = BoxContainer.ALIGNMENT_CENTER
		bar.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
		bar.position.y -= 80
		note.get_parent().add_child(bar)
		var again := Button.new()
		again.text = "Re-export and restart"
		again.disabled = stale["catchment_toml"] == ""
		again.pressed.connect(func(): _reexport_choice.emit(true))
		bar.add_child(again)
		var keep := Button.new()
		keep.text = "Play with the old data"
		keep.pressed.connect(func(): _reexport_choice.emit(false))
		bar.add_child(keep)
		var wanted: bool = await _reexport_choice
		bar.queue_free()
		if not wanted:
			note.get_parent().queue_free()
			return true
	note.text = "Re-exporting the game data, this takes a minute ..."
	await get_tree().process_frame
	await get_tree().process_frame
	var outcome := Native.reexport(dir, stale)
	if outcome == "restart":
		get_tree().quit(0)
		return false
	printerr("upstream: " + outcome)
	note.text = outcome
	return false


func _library_note(text: String) -> Label:
	var layer := CanvasLayer.new()
	add_child(layer)
	var back := ColorRect.new()
	back.color = Style.PAPER
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	layer.add_child(back)
	var label := Label.new()
	label.text = text
	label.set_anchors_preset(Control.PRESET_FULL_RECT)
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.add_theme_font_size_override("font_size", 18)
	layer.add_child(label)
	return label


func _advance(refresh := true) -> void:
	# A season still playing its weather ends at once.
	weather.stop()
	var played: bool = actions.advance() if actions != null else sim.advance_season()
	if played:
		hud.record_season()
		if economy != null:
			economy.record_season()
		Audio.on_season(sim.last_season())
	if not refresh:
		return  # screenshot runs of many seasons redraw once at the end
	_refresh_all()
	# The end of a run: its debrief instead of the summary of the last season.
	if run_panel != null and run_panel.ended():
		hud.hide_summary()
		run_panel.open()
		return
	if played and saves != null:
		saves.season_played()
	# The summary of the season: always in play, in automated runs only on request.
	# In play the weather of the season plays on the map first (weather.gd), then the summary follows.
	if played and (OS.get_environment("UPSTREAM_SEASONS") == "" or OS.get_environment("UPSTREAM_SUMMARY") == "1"):
		hud.hide_summary()
		if not (weather.wanted() and weather.start()):
			hud.show_summary()


## Back to the start screen with the same package; the running campaign is dropped.
func new_run() -> void:
	_restart_scene()


func _refresh_all() -> void:
	views.refresh()
	hud.refresh()
	if climate_panel != null:
		climate_panel.refresh()
	if economy != null:
		economy.refresh()
	if danger != null:
		danger.refresh()
	if action_panels != null:
		action_panels.refresh()
	if news != null:
		news.refresh()
	if explain != null:
		explain.refresh()
		balance.refresh()
		analysis.refresh()
		goals.refresh()


## What helps the player understand the country (docs/modules/explain.md): the chain of causes, the
## water balance, the advisors and the guided tour.
func _build_explanations() -> void:
	explain = Explain.new()
	add_child(explain)
	explain.setup(actions, layout, sites)
	if sites != null:
		sites.anchors = build_mode.anchors
	explain.focus_requested.connect(func(units: PackedInt32Array, kicker: String, line: String): views.set_focus(units, kicker, line))
	balance = WaterBalance.new()
	add_child(balance)
	balance.setup(actions.api, layout, views, sites)
	balance.explain = explain
	explain.action_panels = action_panels
	explain.climate_panel = climate_panel
	explain.views = views
	explain.balance = balance
	action_panels.explain = explain
	economy.explain = explain
	transport = TransportMap.new()
	add_child(transport)
	transport.explain = explain
	transport.setup(economy, terrain, camera, layout, views, continent)
	transport.fly_requested.connect(fly_to)
	danger = DangerMap.new()
	add_child(danger)
	danger.setup(actions.api, camera, layout, views, weather, transport)
	danger.fly_requested.connect(func(point: Vector3):
		fly_to(point)
		# The place stands below the panel of the layer, not under it.
		if _flight.is_finite():
			_flight.z -= 0.2 * _zoom_target)
	explain.danger = danger
	actions.tool_changed.connect(func(): danger.set_quiet(actions.tool != ""))
	economy.transport = transport
	explain.transport = transport
	actions.tool_changed.connect(func(): transport.set_quiet(actions.tool != ""))
	action_panels.add_world_button(WaterBalance.TEXTS["title"], func():
		hud.hide_summary()
		balance.toggle())
	hud.attach_explain(explain)
	analysis = Analysis.new()
	add_child(analysis)
	analysis.explain = explain
	analysis.setup(actions.api, layout, views, sites)
	economy.analysis = analysis
	analysis.region_chosen.connect(func(unit: int):
		hud.hide_summary()
		views.select_unit(unit)
		fly_to(views.focus_point(PackedInt32Array([unit]))))
	goals = Goals.new()
	add_child(goals)
	goals.setup(self)
	tutorial = Tutorial.new()
	add_child(tutorial)
	tutorial.setup(self)
	tutorial.finished.connect(goals.begin)


## The tray "Menu" at the end of the top bar: what belongs to the game and not to the country.
func _build_menu() -> void:
	var menu: HFlowContainer = layout.add_tray("menu", "Menu", "menu", "Save and load, guided tour, introduction, language and sound.")
	for entry in [
			["Save and load", "Save the campaign or load another one (F5 quick save, F9 quick load)", saves.toggle],
			["Guided tour", "A walk through the screen and your first decisions", func(): tutorial.start()],
			["First goals", "Show the list of first goals again", func(): goals.show_again()],
			["Introduction", "Who you are, and what the game is about", func(): intro.open()],
			["Settings and about", "Language, sound, map detail, and technical details of the map", hud.toggle_about]]:
		var b := Button.new()
		b.text = entry[0]
		b.tooltip_text = entry[1]
		var callback: Callable = entry[2]
		b.pressed.connect(func():
			layout.open_tray("")
			callback.call())
		menu.add_child(b)


## Build mode, action bar and panels of the player actions.
func _build_actions() -> void:
	build_mode = BuildMode.new()
	add_child(build_mode)
	build_mode.setup(actions, terrain, camera, terrain_material)
	action_panels = ActionPanels.new()
	add_child(action_panels)
	action_panels.setup(actions, build_mode, layout)
	action_panels.hud = hud
	# The build panel takes the place of the view legend while a tool is open.
	actions.tool_changed.connect(func(): views.set_legend_visible(actions.tool == ""))
	# Public health: epidemic markers of the Health view and the Health window.
	var health = Health.new()
	add_child(health)
	health.setup(sim, actions.api, views)
	action_panels.health_panel = health
	# Energy: plant symbols of the Hydropower view and the Energy window.
	var energy = Energy.new()
	add_child(energy)
	energy.setup(sim, actions.api, views, layout)
	action_panels.energy_panel = energy
	# Food and virtual water: the Food window.
	action_panels.food_panel = Food.new(actions.api)
	# The economic model, in games that run it: the Economy window and the colours of the states.
	economy = Economy.new()
	add_child(economy)
	economy.setup(actions.api, layout, views)
	action_panels.economy_panel = economy
	action_panels.economy_entry()
	# Neighbours and treaties: the Diplomacy window.
	action_panels.diplomacy_panel = Diplomacy.new(actions.api)
	# Camps, governments and coalitions: the Politics window.
	action_panels.politics_panel = Politics.new(actions.api)
	hud.politics_requested.connect(func(): action_panels.open_window("politics"))


func _build_environment() -> void:
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Style.MAP_PAPER
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Style.PAPER
	env.ambient_light_energy = 0.75
	var world_env := WorldEnvironment.new()
	world_env.environment = env
	add_child(world_env)

	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48.0, -125.0, 0.0)
	sun.light_energy = 0.9
	add_child(sun)


func _build_map() -> void:
	map_centre = terrain.centre_position()

	terrain_material = ShaderMaterial.new()
	terrain_material.shader = load("res://shaders/terrain_view.gdshader")
	# Print look of the map (style.gd): muted relief, the land outside the catchment in the paper.
	terrain_material.set_shader_parameter("paper_color", Style.MAP_PAPER)
	terrain_material.set_shader_parameter("outline_color", Style.INK)
	terrain_material.set_shader_parameter("relief_mute", Style.RELIEF_MUTE)
	terrain_material.set_shader_parameter("outside_fade", Style.OUTSIDE_FADE)
	terrain_material.set_shader_parameter("foreign_color", Style.MAP_PAPER)
	terrain_material.set_shader_parameter("wash", Style.MAP_WASH)
	# Borders in ink on a paper halo; between two neighbours a fainter ink (style.gd).
	terrain_material.set_shader_parameter("border_color", Style.BORDER_INK)
	terrain_material.set_shader_parameter("border_halo", Style.PAPER)
	terrain_material.set_shader_parameter("foreign_border_color", Style.INK_3)
	terrain_material.set_shader_parameter("unknown_color", Style.UNKNOWN)
	for i in 3:
		terrain_material.set_shader_parameter(["find_low", "find_mid", "find_high"][i], Analysis.RAMP[i])
	var terrain_node := MeshInstance3D.new()
	terrain_node.name = "Terrain"
	terrain_node.mesh = terrain.terrain_mesh()
	terrain_node.material_override = terrain_material
	add_child(terrain_node)

	var flat_material := ShaderMaterial.new()
	flat_material.shader = load("res://shaders/flat.gdshader")
	flat_material.set_shader_parameter("use_ink", true)
	flat_material.set_shader_parameter("ink_color", Style.INK)
	var outline := MeshInstance3D.new()
	outline.name = "CatchmentOutline"
	outline.mesh = terrain.outline_mesh(0.22, 0.12)
	outline.material_override = flat_material
	add_child(outline)

	river_material = ShaderMaterial.new()
	river_material.shader = load("res://shaders/river.gdshader")
	river_material.set_shader_parameter("low_color", Style.RIVER_LOW)
	river_material.set_shader_parameter("high_color", Style.RIVER_HIGH)
	river_material.set_shader_parameter("paper_color", Style.MAP_PAPER)
	var rivers := MeshInstance3D.new()
	rivers.name = "Rivers"
	rivers.mesh = terrain.river_mesh(0.3)
	rivers.material_override = river_material
	add_child(rivers)

	_apply_borders()

	var marker := MeshInstance3D.new()
	marker.name = "Gauge"
	var cone := CylinderMesh.new()
	cone.top_radius = 0.0
	cone.bottom_radius = 0.9
	cone.height = 2.2
	marker.mesh = cone
	var marker_material := StandardMaterial3D.new()
	marker_material.albedo_color = Style.INK
	marker_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	marker.material_override = marker_material
	marker.position = terrain.outlet_position() + Vector3(0, 1.3, 0)
	add_child(marker)
	var label := Label3D.new()
	label.name = "GaugeLabel"
	label.text = "Outlet gauge"
	label.font_size = 48
	label.pixel_size = 0.03
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.modulate = Style.INK
	label.outline_size = 8
	label.outline_modulate = Color(Style.PAPER, 0.9)
	label.no_depth_test = true
	label.position = marker.position + Vector3(0, 2.6, 0)
	add_child(label)


## Texels of the border distance field per display cell: finer for a small map, at most about
## four million texels (2 to 8 per cell).
static func border_texels(grid: Vector2i) -> int:
	return clampi(int(floor(sqrt(4.0e6 / maxf(float(grid.x * grid.y), 1.0)))), 2, 8)


## National borders (borders.json of the package, sim borders.rs): the distance field for the terrain
## shader, which draws them over the land colouring of every view. Returns the number of lines drawn.
static func apply_borders(p_terrain, material: ShaderMaterial) -> int:
	var lines: Array = p_terrain.border_lines()
	var grid: Vector2i = p_terrain.grid_size()
	var field: Dictionary = p_terrain.border_field(border_texels(grid), BORDER_CAP_CELLS)
	if lines.is_empty() or field.is_empty():
		material.set_shader_parameter("has_borders", false)
		return 0
	var image := Image.create_from_data(field["width"], field["height"], false, Image.FORMAT_RGF, field["data"])
	material.set_shader_parameter("border_field", ImageTexture.create_from_image(image))
	material.set_shader_parameter("border_grid", Vector2(grid))
	material.set_shader_parameter("border_cap", BORDER_CAP_CELLS)
	material.set_shader_parameter("has_borders", true)
	return lines.size()


func _apply_borders() -> void:
	var drawn := apply_borders(terrain, terrain_material)
	if drawn > 0:
		print("upstream: borders: %d lines on the map" % drawn)


## Edge smoothing by the number of pixels of the window: on a 4K screen four samples cost an integrated graphics card more
## than half of its frame, so the map would move at 30 instead of 60 frames a second, and the pixels are small enough.
func _fit_smoothing() -> void:
	var size := get_window().size
	var pixels := size.x * size.y
	get_viewport().msaa_3d = Viewport.MSAA_4X if pixels < 3_000_000 else (Viewport.MSAA_2X if pixels < 5_500_000 else Viewport.MSAA_DISABLED)


func _build_camera() -> void:
	camera = Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 100.0
	camera.near = 0.1
	camera.far = 600.0
	camera.rotation_degrees = Vector3(-52.0, 0.0, 0.0)
	camera.position = map_centre + Vector3(0, 0, 0) + camera.transform.basis.z * 220.0
	camera.current = true
	add_child(camera)


## The wheel and the trackpad zoom, a press on the map starts to drag it.
func _unhandled_input(event: InputEvent) -> void:
	if camera == null:
		return
	if event is InputEventMouseButton:
		# A trackpad and a fine wheel send parts of a step.
		var steps: float = event.factor if event.factor > 0.0 else 1.0
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP:
				if event.pressed:
					_zoom(pow(_wheel_step(), steps), event.position)
			MOUSE_BUTTON_WHEEL_DOWN:
				if event.pressed:
					_zoom(pow(_wheel_step(), -steps), event.position)
			MOUSE_BUTTON_LEFT, MOUSE_BUTTON_MIDDLE, MOUSE_BUTTON_RIGHT:
				if event.pressed:
					_dragging = true
					_flight = Vector3.INF
					_dragged = Vector2.ZERO
					# A click on the map ends the typing in a field (analysis.gd).
					get_viewport().gui_release_focus()
					_glide = Vector2.ZERO
	elif event is InputEventMagnifyGesture:
		_zoom(1.0 / maxf(event.factor, 0.1), event.position)
	elif event is InputEventPanGesture:
		_pan(event.delta * 12.0)


## A drag that began on the map goes on over the panels: they would keep its motion and its release for themselves.
func _input(event: InputEvent) -> void:
	if not _dragging:
		return
	if event is InputEventMouseMotion:
		_dragged -= event.relative
		_pan(-event.relative)
	elif event is InputEventMouseButton and not event.pressed and event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_MIDDLE, MOUSE_BUTTON_RIGHT]:
		_dragging = false


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_WINDOW_FOCUS_OUT:
		_dragging = false
		_glide = Vector2.ZERO


## Distance of the camera from the ground point it looks at, world units.
var _camera_back := 220.0


## Movement of the map: the height of the view that a zoom is on its way to (0 at rest) and the point of the screen that
## keeps its ground, the way of the drag since the last frame and the speed of the map after it, pixels and pixels a second.
var _zoom_target := 0.0
var _zoom_anchor := Vector2.INF
var _dragged := Vector2.ZERO
var _glide := Vector2.ZERO
var _key_speed := Vector2.ZERO
## Time constants of the zoom, of the glide after a drag and of the arrow keys, seconds.
const ZOOM_EASE := 0.075
const GLIDE_EASE := 0.16
const KEY_EASE := 0.07
const KEY_PX_S := 750.0
var _flight := Vector3.INF  # point of the ground the view is on its way to
const FLIGHT_EASE := 0.16


## Factor of one step of the wheel; larger once the continent is in view.
func _wheel_step() -> float:
	return 0.86 if camera.size < 1.5 * basin_size else 0.78


## Moves the view to a point of the ground, near enough to see its region; a drag or the wheel takes over.
func fly_to(point: Vector3) -> void:
	if not point.is_finite():
		return
	_flight = point
	_glide = Vector2.ZERO
	_zoom_anchor = Vector2.INF
	_zoom_target = clampf(minf(camera.size, basin_size * 0.4), 15.0, max_size)
	if OS.get_environment("UPSTREAM_SCREENSHOT") != "":
		_set_view_size(_zoom_target)
		_zoom_target = 0.0
		camera.position = point + camera.transform.basis.z * _camera_back
		_flight = Vector3.INF


## Starts to change the height of the view by `factor`; the ground under the point `at` of the screen stays there.
func _zoom(factor: float, at: Vector2) -> void:
	_zoom_target = clampf((_zoom_target if _zoom_target > 0.0 else camera.size) * factor, 15.0, max_size)
	_zoom_anchor = at
	_glide = Vector2.ZERO
	_flight = Vector3.INF


## Sets the height of the view. A wide view needs the camera farther back, or the near ground lies behind it.
func _set_view_size(size: float) -> void:
	var free: Vector2 = layout.free_rect().get_center() if layout != null else get_viewport().get_visible_rect().size / 2.0
	var before := camera.size
	camera.size = size
	var back := maxf(220.0, camera.size)
	camera.position += camera.transform.basis.z * (back - _camera_back)
	_camera_back = back
	camera.far = maxf(600.0, back * 2.5)
	_pan((_zoom_anchor - free) * (before / size - 1.0) if _zoom_anchor.is_finite() else Vector2.ZERO)


## Moves the map on by one frame: the zoom eases in, the map glides on after a drag and follows the arrow keys.
func _move_map(delta: float) -> void:
	if delta <= 0.0:
		return
	if _zoom_target > 0.0:
		var rest := log(_zoom_target / camera.size)
		if absf(rest) < 0.002:
			_set_view_size(_zoom_target)
			_zoom_target = 0.0
		else:
			_set_view_size(camera.size * exp(rest * (1.0 - exp(-delta / ZOOM_EASE))))
	if _dragging:
		# The speed of the last few frames: a hand that rests before it lets go leaves the map where it is.
		_glide = _glide.lerp(_dragged / delta, 1.0 - exp(-delta / 0.04))
		_dragged = Vector2.ZERO
	elif _glide != Vector2.ZERO:
		_pan(_glide * delta)
		_glide *= exp(-delta / GLIDE_EASE)
		if _glide.length() < 8.0:
			_glide = Vector2.ZERO
	if _flight.is_finite():
		var way := _flight + camera.transform.basis.z * _camera_back - camera.position
		camera.position += way * (1.0 - exp(-delta / FLIGHT_EASE))
		if way.length() < 0.05:
			_flight = Vector3.INF
	if get_viewport().gui_get_focus_owner() is LineEdit:
		return  # the arrow keys move the cursor of the field
	var step := Vector2(Input.get_axis(&"ui_left", &"ui_right"), Input.get_axis(&"ui_up", &"ui_down"))
	_key_speed = _key_speed.lerp(step * KEY_PX_S, 1.0 - exp(-delta / KEY_EASE))
	if step == Vector2.ZERO and _key_speed.length() < 8.0:
		_key_speed = Vector2.ZERO
	if _key_speed != Vector2.ZERO:
		_pan(_key_speed * delta)


## The view stays on the continent: its free area does not reach past the edge of the drawing, or it shows the whole
## drawing in its middle.
func _keep_on_sheet() -> void:
	if continent == null:
		return
	var vp := get_viewport().get_visible_rect().size
	var free: Vector2 = layout.free_rect().size if layout != null else vp
	var half := Vector2(free.x, free.y / sin(deg_to_rad(52.0))) * camera.size / vp.y / 2.0
	var at := camera.position - camera.transform.basis.z * _camera_back
	var kept := Vector2(at.x, at.z)
	for axis in 2:
		var low: float = continent.box.position[axis] + half[axis]
		var high: float = continent.box.end[axis] - half[axis]
		kept[axis] = clampf(kept[axis], low, high) if low < high else (low + high) / 2.0
	camera.position += Vector3(kept.x - at.x, 0.0, kept.y - at.z)


## Pans the camera over the ground plane by a screen-space delta in pixels.
func _pan(delta_px: Vector2) -> void:
	var units_per_px := camera.size / get_viewport().get_visible_rect().size.y
	var right := camera.global_transform.basis.x
	var forward := Vector3(camera.global_transform.basis.z.x, 0.0, camera.global_transform.basis.z.z).normalized()
	camera.position += (right * delta_px.x + forward * delta_px.y / sin(deg_to_rad(52.0))) * units_per_px
	_keep_on_sheet()


func _process(delta: float) -> void:
	if camera == null:
		return
	_move_map(delta)
	_centre_in_free_area()
	if sites == null:
		# Without the site labels (which place the gauge label too) it keeps its screen size.
		$GaugeLabel.font_size = 22
		$GaugeLabel.pixel_size = camera.size / maxf(get_viewport().get_visible_rect().size.y, 1.0) * Sites.LABEL_SCALE


## Sets the zoom so that the catchment fits the free area between the docks, and centres the
## view on it. The extent is that of the catchment mask of the package (the display grid has a
## margin around it whose width differs between packages), the height range that of its cells.
func _fit_camera(dir: String) -> void:
	var vp := get_viewport().get_visible_rect().size
	var free: Rect2 = layout.free_rect()
	# A window too small for the docks leaves no free area; the view must stay finite.
	free.size = free.size.max(Vector2(50.0, 50.0))
	var tilt := deg_to_rad(52.0)
	var fit := catchment_extent(dir)
	var rect: Rect2 = fit["rect"]
	var map_height: float = rect.size.y * sin(tilt) + (fit["top"] - fit["bottom"]) * cos(tilt)
	# 6 % of air around the catchment.
	var wanted := maxf(rect.size.x * vp.y / free.size.x, map_height * vp.y / free.size.y) * 1.06
	# A map larger than a catchment (the country) may zoom out until it fits, with some room.
	max_size = maxf(MAX_SIZE, wanted * 1.25)
	if continent != null:
		# Until the whole continent fits.
		max_size = maxf(max_size, continent.box.size.y * sin(tilt) * vp.y / free.size.y)
	camera.size = clampf(wanted, 15.0, max_size)
	basin_size = camera.size
	_camera_back = maxf(220.0, camera.size)
	camera.far = maxf(600.0, _camera_back * 2.5)
	# The projected middle of the catchment: the ground at mid height of its cells.
	var centre := Vector3(rect.get_center().x, (fit["top"] + fit["bottom"]) / 2.0, rect.get_center().y)
	camera.position = centre + camera.transform.basis.z * _camera_back


## Extent of the catchment on the display grid: `rect` (cells, x east and z south, from the first
## to past the last cell of the mask) and the lowest and highest ground of its cells (`bottom`,
## `top`, world units). Without a readable mask the whole grid.
func catchment_extent(dir: String) -> Dictionary:
	var grid: Vector2i = terrain.grid_size()
	var mask := FileAccess.get_file_as_bytes(dir.path_join("mask.u8"))
	var lo := Vector2i(grid.x, grid.y)
	var hi := Vector2i(-1, -1)
	var bottom := INF
	var top := -INF
	if mask.size() == grid.x * grid.y:
		for z in grid.y:
			for x in grid.x:
				if mask[z * grid.x + x] == 0:
					continue
				lo = Vector2i(mini(lo.x, x), mini(lo.y, z))
				hi = Vector2i(maxi(hi.x, x), maxi(hi.y, z))
				var h: float = sim.ground_height(x + 0.5, z + 0.5)
				bottom = minf(bottom, h)
				top = maxf(top, h)
	if hi.x < 0:
		var box: AABB = $Terrain.mesh.get_aabb()
		return {"rect": Rect2(0, 0, grid.x, grid.y), "bottom": box.position.y, "top": box.end.y}
	return {"rect": Rect2(Vector2(lo), Vector2(hi - lo + Vector2i.ONE)), "bottom": bottom, "top": top}


## Shifts the view so that the map is centred in the area between the docks and below the
## top bar, not in the whole window.
func _centre_in_free_area() -> void:
	var vp := get_viewport().get_visible_rect().size
	var free: Rect2 = layout.free_rect()
	var units_per_px := camera.size / vp.y
	camera.h_offset = -(free.get_center().x - vp.x / 2.0) * units_per_px
	camera.v_offset = (free.get_center().y - vp.y / 2.0) * units_per_px


func _screenshot_run(path: String) -> void:
	var seasons := int(OS.get_environment("UPSTREAM_SEASONS"))
	await get_tree().process_frame
	if actions != null and OS.get_environment("UPSTREAM_ACCEPT_OFFER") == "1":
		var offers: Array = actions.api.politics().get("offers", [])
		var refused: String = actions.api.plan_politics({"kind": "accept", "camp": offers[0]["camp"]}) if not offers.is_empty() else "no offer"
		if refused != "":
			push_warning("UPSTREAM_ACCEPT_OFFER: " + refused)
	if actions != null and OS.get_environment("UPSTREAM_PLAN_LAW") != "":
		for entry in OS.get_environment("UPSTREAM_PLAN_LAW").split(",", false):
			var parts := entry.split("=")
			var err: String = actions.api.plan_policy(parts[0], float(parts[1]), "") if parts.size() == 2 else "expected id=level"
			if err != "":
				push_warning("UPSTREAM_PLAN_LAW %s: %s" % [entry, err])
	if actions != null and OS.get_environment("UPSTREAM_PLAN_FLOODPLAIN") != "":
		for entry in OS.get_environment("UPSTREAM_PLAN_FLOODPLAIN").split(",", false):
			var parts := entry.split("=")
			var err: String = actions.api.plan("floodplain", {"unit": int(parts[0]), "hectares": float(parts[1])}) if parts.size() == 2 else "expected unit=hectares"
			if err != "":
				push_warning("UPSTREAM_PLAN_FLOODPLAIN %s: %s" % [entry, err])
	# Storm-water retention basins, "unit=percent" of the sealed area.
	if actions != null and OS.get_environment("UPSTREAM_PLAN_STORM") != "":
		for entry in OS.get_environment("UPSTREAM_PLAN_STORM").split(",", false):
			var parts := entry.split("=")
			var err: String = actions.api.plan("storm_water", {"unit": int(parts[0]), "measure": "retention", "share": float(parts[1]) / 100.0}) if parts.size() == 2 else "expected unit=percent"
			if err != "":
				push_warning("UPSTREAM_PLAN_STORM %s: %s" % [entry, err])
	# Managed recharge orders, "kind:unit=m3/day" (kind infiltration_basin, injection_well,
	# bank_filtration).
	if actions != null and OS.get_environment("UPSTREAM_PLAN_RECHARGE") != "":
		for entry in OS.get_environment("UPSTREAM_PLAN_RECHARGE").split(",", false):
			var kind_rest := entry.split(":")
			var parts: PackedStringArray = kind_rest[1].split("=") if kind_rest.size() == 2 else PackedStringArray()
			var err: String = actions.api.plan(kind_rest[0], {"unit": int(parts[0]), "capacity_m3d": float(parts[1])}) if parts.size() == 2 else "expected kind:unit=m3/day"
			if err != "":
				push_warning("UPSTREAM_PLAN_RECHARGE %s: %s" % [entry, err])
	for i in seasons:
		_advance(i == seasons - 1)
	if run_panel != null and OS.get_environment("UPSTREAM_PLAY_ON") == "1" and run_panel.ended():
		actions.api.continue_free_play()
		run_panel.close()
		_advance()
	if run_panel != null and OS.get_environment("UPSTREAM_PANEL").begins_with("run"):
		run_panel.open()
		if OS.get_environment("UPSTREAM_PANEL") == "run_end":
			await get_tree().process_frame
			await get_tree().process_frame
			run_panel.scroll_to_end()
	elif action_panels != null:
		_screenshot_actions()
	elif OS.get_environment("UPSTREAM_PANEL") == "climate" and climate_panel.available():
		climate_panel.open()
	if OS.get_environment("UPSTREAM_HIDE_MESSAGES") != "":
		hud.hide_summary()
	if news != null:
		news.apply_env()
	if OS.get_environment("UPSTREAM_ABOUT") == "1":
		hud.toggle_about()
	if OS.get_environment("UPSTREAM_FIGURE") != "":
		hud.open_figure(OS.get_environment("UPSTREAM_FIGURE"))
	if OS.get_environment("UPSTREAM_WEATHER_BENCH") != "":
		await _bench_weather(float(OS.get_environment("UPSTREAM_WEATHER_BENCH")))
	if OS.get_environment("UPSTREAM_NAV_BENCH") != "":
		await _bench_navigation()
	if OS.get_environment("UPSTREAM_WEATHER_DAY") != "":
		hud.hide_summary()
		var pen := OS.get_environment("UPSTREAM_WEATHER_TIME")
		weather.freeze(float(OS.get_environment("UPSTREAM_WEATHER_DAY")), float(pen) if pen != "" else 4.0)
	if OS.get_environment("UPSTREAM_HOVER_UNIT") != "":
		var hovered := int(OS.get_environment("UPSTREAM_HOVER_UNIT"))
		hud.set_hover(hovered, views.current, views.owner_of(hovered))
	for i in 6:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	var result := image.save_png(path)
	print("screenshot ", path, " ", image.get_size(), " result=", result)
	get_tree().quit(0 if result == OK else 1)


## Development: mean frame time over `seconds` with the weather of the last season playing, then as long
## without it (UPSTREAM_WEATHER_BENCH=S, uncapped frame rate); prints both.
func _bench_weather(seconds: float) -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	var results := []
	for on in [true, false]:
		if on:
			weather.start(false)
		else:
			weather.stop()
		for i in 5:
			await get_tree().process_frame
		var frames := 0
		var t0 := Time.get_ticks_usec()
		while Time.get_ticks_usec() - t0 < int(seconds * 1e6):
			await get_tree().process_frame
			frames += 1
		results.append((Time.get_ticks_usec() - t0) / 1000.0 / maxf(frames, 1))
	print("upstream: weather bench: %.2f ms a frame with the weather, %.2f ms without" % [results[0], results[1]])


## Development: the cost of moving the map (UPSTREAM_NAV_BENCH=1, uncapped frame rate): drags it, turns the wheel out
## and in, moves the mouse over it with real input events and plays the weather; prints the time of a frame: mean, 95th
## percentile and longest. It needs a graphics card to mean anything (the drawing in software takes most of it).
func _bench_navigation() -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	for i in 40:
		await get_tree().process_frame
	var centre: Vector2 = layout.free_rect().get_center()
	for mode in ["still", "drag", "wheel", "hover", "weather"]:
		var times := PackedFloat32Array()
		if mode == "drag":
			_bench_button(MOUSE_BUTTON_LEFT, true, centre)
		if mode == "weather":
			weather.start(false)
		else:
			weather.stop()
		var last := Time.get_ticks_usec()
		for i in 160:
			if mode == "drag" or mode == "hover":
				var motion := InputEventMouseMotion.new()
				motion.relative = Vector2(5.0, 2.0) * (1.0 if i < 80 else -1.0)
				motion.position = centre + Vector2(5.0, 2.0) * (mini(i, 160 - i) - 40)
				motion.button_mask = MOUSE_BUTTON_MASK_LEFT if mode == "drag" else 0
				get_viewport().push_input(motion)
			elif mode == "wheel" and i % 8 == 0 and i < 128:
				_bench_button(MOUSE_BUTTON_WHEEL_DOWN if i < 64 else MOUSE_BUTTON_WHEEL_UP, true, centre)
			await get_tree().process_frame
			times.append((Time.get_ticks_usec() - last) / 1000.0)
			last = Time.get_ticks_usec()
		if mode == "drag":
			_bench_button(MOUSE_BUTTON_LEFT, false, centre)
		times.sort()
		var sum := 0.0
		for v in times:
			sum += v
		print("upstream: navigation bench: %s: %.1f ms a frame, 95 %% below %.1f, longest %.1f ms" % [mode, sum / times.size(), times[int(times.size() * 0.95)], times[-1]])


func _bench_button(button: MouseButton, pressed: bool, at: Vector2) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = button
	event.pressed = pressed
	event.position = at
	event.global_position = at
	get_viewport().push_input(event)


## Opens the build mode, a pick, the preview or a window for the screenshot, from the
## environment variables listed at the top.
func _screenshot_actions() -> void:
	var tool_id := OS.get_environment("UPSTREAM_TOOL")
	if tool_id != "":
		actions.select_tool(tool_id)
		var pick := OS.get_environment("UPSTREAM_PICK")
		if pick != "":
			actions.pick(int(pick))
			build_mode.hover_unit = int(pick)
			var pick2 := OS.get_environment("UPSTREAM_PICK2")
			if pick2 != "":
				actions.pick(int(pick2))
				build_mode.hover_unit = int(pick2)
			build_mode._update_highlight()
			action_panels._on_hover(build_mode.hover_unit)
		if OS.get_environment("UPSTREAM_PREVIEW") != "":
			action_panels.show_preview()
		if OS.get_environment("UPSTREAM_ORDER") != "":
			actions.order()
			action_panels.refresh()
	var panel := OS.get_environment("UPSTREAM_PANEL")
	if panel == "climate" or panel == "climate_end":
		climate_panel.open()
		if panel == "climate_end":
			climate_panel.scroll_to_end()
	elif panel == "save" or panel == "load":
		saves.open(panel)
	elif panel == "quick_load":
		saves.quick_load()
	elif panel == "why" or panel.begins_with("why:"):
		# why:<id>[>id...]: a trail of pages, e.g. why:shortage>shortage:3>river:3.
		if panel == "why":
			explain.open_questions()
		for id in panel.substr(4).split(">", false):
			explain.open(id, true)
	elif panel == "balance" or panel.begins_with("balance:"):
		# balance[:country|above:N|unit:N][,year][,m3]
		var parts := panel.substr(8).split(",")
		balance.year = "year" in parts
		balance.as_depth = not "m3" in parts
		balance.open(parts[0])
	elif panel == "advisors":
		hud.advisors.asked = true
		hud.refresh()
		var scroll: ScrollContainer = layout._tab_pages["Season"]
		for i in 3:
			await get_tree().process_frame
		scroll.ensure_control_visible(scroll.find_child("AskAdvisors", true, false))
	elif panel == "energy_map":
		action_panels.energy_panel.regions.show_map()
	elif panel == "law_health":
		action_panels.show_law_health()
	elif panel == "law_land":
		action_panels.show_law_land()
	elif panel == "law_buildings":
		action_panels.show_law_buildings()
	elif panel == "law_energy":
		action_panels.show_law_energy()
	elif panel == "law_food":
		action_panels.show_law_food()
	elif panel == "law_transport":
		action_panels.show_law_transport()
	elif panel == "removal":
		# The open plan with an order besides the works, and the question before a removal.
		action_panels.api.plan_diplomacy({"kind": "pay", "neighbour": action_panels.api.diplomacy()[0]["id"], "meur": 5.0})
		action_panels.layout.show_page("Projects")
		action_panels.orders_page.ask_first()
	elif panel != "":
		action_panels.open_window(panel)
		# UPSTREAM_SCROLL=PIXELS: a lower part of a long window.
		if OS.get_environment("UPSTREAM_SCROLL") != "":
			for i in 3:
				await get_tree().process_frame
			action_panels.scroll_window(int(OS.get_environment("UPSTREAM_SCROLL")))
