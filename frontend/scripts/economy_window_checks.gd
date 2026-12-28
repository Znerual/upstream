extends RefCounted
## The cases of the check of the Economy window (docs/modules/economy.md, "Window"), run by economy_checks.gd (design rules,
## English) and economy_language_checks.gd (German). `tree` is that script: its `_walk` looks at every state.

const Economy := preload("res://scripts/economy.gd")
const Style := preload("res://scripts/style.gd")
const Actions := preload("res://scripts/actions.gd")
const DataPaths := preload("res://scripts/data_paths.gd")
const ModeScreen := preload("res://scripts/mode_screen.gd")
const Views := preload("res://scripts/views.gd")
const DangerCases := preload("res://scripts/danger_window_checks.gd")
const PanelCases := preload("res://scripts/panel_checks.gd")
const TransportCases := preload("res://scripts/transport_window_checks.gd")
const TravelCases := preload("res://scripts/travel_window_checks.gd")
const SEASONS := 4
## Place of the length of the header in a save (sim/upstream-godot/src/save.rs).
const HEADER_AT := 12

var main: Node
var tree: SceneTree


func _check(ok: bool, what: String) -> void:
	if not ok:
		_fail(what)


func run(p_tree: SceneTree) -> void:
	tree = p_tree
	OS.set_environment("UPSTREAM_THEME_CHECK", "1")  # automated: no questions
	OS.set_environment("UPSTREAM_INTRO", "0")
	OS.set_environment("UPSTREAM_AUTOSAVE", "0")
	OS.set_environment("UPSTREAM_DEV_KEEP_OFFICE", "1")
	tree.root.size = Vector2i(1440, 810)
	var scene: Node = load("res://scenes/main.tscn").instantiate()
	tree.root.add_child(scene)
	for i in 12000:
		await tree.process_frame
		if scene.get("intro") != null:
			main = scene
			break
	if main == null:
		_fail("the game did not start")
	elif OS.get_environment("UPSTREAM_ECONOMY_CHECK") == "on":
		await _with_model()
	else:
		_without_model()


## Takes the game down and ends the run with the result.
func finish() -> void:
	for child in tree.root.get_children():
		child.queue_free()
	for i in 4:
		await tree.process_frame
	for f in tree.failures.slice(0, 40):
		printerr("ECONOMY FAIL " + f)
	if tree.failures.is_empty():
		print("ECONOMY OK")
	tree.quit(0 if tree.failures.is_empty() else 1)


func _walk(p_main: Node, state: String) -> void:
	await tree._walk(p_main, state)


func _fail(what: String) -> void:
	tree.failures.append(what)


func _entry() -> Button:
	return main.action_panels._window_buttons["economy"]


## The switch of the page New game, on every tab: on where the map has the tables, else off, fixed and with the reason. The
## choice goes to the load.
func _new_game(has_tables: bool) -> void:
	var info: Dictionary = main.actions.api.modes_info(DataPaths.package_dir(), Actions.regions_dir(), Actions.region())
	_check(info["economy"]["offered"] and (info["economy"]["missing"] == "") == has_tables, "new game: %s" % [info["economy"]])
	var screen = ModeScreen.new()
	tree.root.add_child(screen)
	screen.setup(info)
	for page in ["campaign", "scenario", "sandbox"]:
		screen.show_page(page)
		var found: Array = screen.find_children("EconomicModel", "CheckBox", true, false)
		_check(found.size() == 1, "new game: no switch on the page " + page)
		if found.size() == 1:
			_check(found[0].button_pressed == has_tables and found[0].disabled != has_tables, "new game: the switch on the page " + page)
	var chosen := []
	screen.chosen.connect(func(d): chosen.append(d["economy"]))
	screen._choose({"mode": "campaign"})
	screen._economy = false
	screen._choose({"mode": "campaign"})
	_check(chosen == [true, false], "new game: the choice %s" % [chosen])
	screen.free()


func _without_model() -> void:
	main._advance()
	var api = main.actions.api
	_check(not api.economy_on(), "off: the model runs")
	# Refused by the player (UPSTREAM_ECONOMY=off) or not possible with this package, which the game says.
	var refused := OS.get_environment("UPSTREAM_ECONOMY") == "off"
	_check((api.economy_note() == "") == refused, "off: the note is \"%s\"" % api.economy_note())
	_check(refused or main.saves._notice_label.text == api.economy_note(), "off: the note is not on the screen")
	_new_game(refused)
	for d in [api.economy_season(), api.economy_places(), api.economy_exposure(PackedInt32Array([0])), api.economy_trade(), api.economy_chain_losses(), api.economy_links(0, 0), api.economy_firm_links(0), api.economy_transport(), api.economy_transport_detours(), api.economy_travel(), api.economy_travel_lines(), api.economy_travel_change(), api.economy_ticket_history()]:
		_check(d.is_empty(), "off: a figure without the model")
	_check(not api.market_on() and api.market_season().is_empty() and api.market_news(0).is_empty() and api.news_items().is_empty(), "off: a share market or news")
	_check(api.economy_unit_states().is_empty(), "off: states without the model")
	_check(not _entry().visible, "off: the entry shows")
	_check(not api.economy_travel_on(), "off: the travel of persons")
	_check(not api.economy_transport_on() and main.transport._drawing == null, "off: the layer of the transport links")
	main.action_panels.open_window("economy")
	_check(main.action_panels._open_window == "", "off: the window opens")
	_check(not main.interface_state().has("economy"), "off: the save has a part of the window")


func _with_model() -> void:
	var api = main.actions.api
	var economy = main.economy
	var panels = main.action_panels
	_check(api.economy_on() and api.economy_note() == "", "on: the model does not run (UPSTREAM_REGIONS, UPSTREAM_DATA)")
	_new_game(true)
	if not tree.failures.is_empty():
		return
	_check(_entry().visible and _entry().disabled and _entry().tooltip_text != "", "on: the entry before the first season")
	for i in SEASONS:
		main._advance()
	main.hud.hide_summary()
	_check(_entry().visible and not _entry().disabled, "on: no entry after a season")
	_years(economy, panels)
	_check(economy.history.size() == SEASONS, "history: %d seasons" % economy.history.size())
	_figures(api)
	var before := _campaign()
	# The trade joins with the quarterly accounts (1995), the market with its record (1999); without its switch the market never does.
	_check(economy.tabs() == Economy.TABS.filter(func(id): return id != "market"), "tabs: %s" % [economy.tabs()])
	_check(api.market_on() == (OS.get_environment("UPSTREAM_MARKET_CHECK") == "on"), "market: the switch")
	for id in economy.tabs():
		economy.tab = id
		panels.open_window("economy")
		await _walk(main, "tab " + id)
		if id != "travel":  # one line without the travel of persons (travel_window_checks.gd)
			_check(panels._window_body.find_children("*", "Label", true, false).size() > 8, "tab %s is empty" % id)
		_units_named(panels, id)
		panels._close_window()
	await _overviews(economy, panels)
	await _tables(economy, panels)
	await _trade(economy, panels)
	await _firms(economy, panels)
	await _map(economy, panels)
	await _build_panel(economy)
	await TransportCases.new().run(self)
	await DangerCases.new().run(self)
	await PanelCases.new().run(self)
	if api.market_on():
		await _news(economy, panels)
		await _market(economy, panels)
	# Every result was read once for this season; opening again reads nothing.
	var calls: int = economy.calls
	for id in economy.tabs():
		economy.tab = id
		panels.open_window("economy")
		await tree.process_frame
		panels._close_window()
	_check(economy.calls == calls, "cache: opening again made %d calls" % (economy.calls - calls))
	_check(_campaign() == before, "the window changed the campaign")
	var state: Dictionary = main.interface_state()["economy"]
	economy.history = []
	economy.restore_state(state)
	_check(economy.history.size() == SEASONS, "the history is not in the save")
	await TravelCases.new().run(self)  # last, because it plays another season


## Nothing shows figures of years without data: the window opens with the quarterly accounts, what rests on the table of the
## industries with the year of that table.
func _years(economy, panels) -> void:
	var season: Dictionary = economy._read("season")
	var kept := season.duplicate()
	for case in [[1994.75, false, false, 0], [1995.75, true, true, 1], [2021.75, true, true, 1], [2022.0, true, true, 6]]:
		season.merge({"time": case[0], "cycle": case[1], "cycle_from": 1995, "opens": 1995, "structure_from": 2022, "loss": 50.0, "causes": PackedFloat64Array([50.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])}, true)
		_check(economy.unlocked() == case[2], "%s: the window" % case[0])
		_check(not economy.unlocked() or economy.tabs().filter(func(id): return id != "market").size() == case[3], "%s: tabs %s" % [case[0], economy.tabs()])
		panels.refresh()
		_check(_entry().disabled != case[2], "%s: the entry" % case[0])
		panels.open_window("economy")
		_check((panels._open_window == "economy") == case[2], "%s: open" % case[0])
		if case[2]:
			var words: Array = panels._window_body.find_children("*", "Label", true, false).map(func(l): return l.text)
			for word in ["Jobs", "Lost output"]:
				_check((word.to_upper() in words or Economy.Language.text(word.to_upper()) in words or Economy.Language.text(word).to_upper() in words) == (case[3] > 1), "%s: %s" % [case[0], word])
			_check((economy.exposure_text("wells", PackedInt32Array([0])) != "") == (case[3] > 1), "%s: the build panel" % case[0])
			panels._close_window()
	season.clear()
	season.merge(kept)
	panels.refresh()


## The tab of the share market: a quarter of the record, a simulated one, a crash with failed firms. The figures are made up here,
## because a check does not play to 2028; market_checks.gd fills the same tab from the extension.
func _market(economy, panels) -> void:
	var kept: Dictionary = economy._cache.duplicate()
	var history: Array = economy.history
	for kind in ["record", "simulated", "crash"]:
		# A crisis soon after the start of the simulated years: its word must not cover the one there.
		economy.history = [] if kind != "crash" else [{"time": 2027.0, "crisis": false}, {"time": 2028.0, "crisis": true}, {"time": 2028.25, "crisis": true}]
		var simulated: bool = kind != "record"
		var n := 100 if kind == "record" else 160
		var past := {"time": PackedFloat64Array(), "quarter": PackedStringArray(), "index": PackedFloat64Array(), "simulated_from": 107 if simulated else n}
		for k in n:
			past["time"].append(1999.25 + k / 4.0)
			past["quarter"].append("%dQ%d" % [1999 + (k + 1) / 4, (k + 1) % 4 + 1])
			past["index"].append(120.0 + 60.0 * sin(k / 9.0))
		for key in ["financials", "others", "valuation", "dividend_yield"]:
			past[key] = past["index"]
		past["weeks"] = past["index"].slice(0, 13)
		var firms := []
		if simulated:
			for k in 13:
				var failed: bool = kind == "crash" and k % 5 == 0
				var h := PackedFloat32Array()
				for t in 50:
					h.append(0.0 if failed and t > 40 else 100.0 + 5.0 * k * sin(t / 5.0))
				firms.append({"name": "Musterwerk %d GmbH" % k, "fictional": k > 6, "label": "(simulated)", "industry": "Chemicals", "state": "Tirol",
					"financial": k == 1, "index": h[-1], "failed": failed, "from": 2026.0, "history": h,
					"moves": {} if failed else {"sector": 1.5 - k % 3, "business": 0.5 - k % 2, "links": -2.0 if k % 4 == 0 else 0.0, "own": 2.0 - k % 5}})
		economy.Language.add_names(PackedStringArray(firms.map(func(f): return f["name"])))
		var fan := {"year": PackedFloat64Array([2039, 2040, 2041])}
		for q in [["p05", 60.0], ["p25", 90.0], ["p50", 110.0], ["p75", 140.0], ["p95", 200.0]]:
			fan[q[0]] = PackedFloat64Array([q[1], q[1], q[1]])
		var change := -22.9 if kind == "crash" else 2.4
		economy._cache.merge({"market": {"name": "Upstream Share Index", "time": past["time"][-1], "quarter": past["quarter"][-1], "simulated": simulated,
			"index": past["index"][-1], "change": change, "profits": 0.7, "reversion": 0.4, "surprises": 1.2 if change > 0.0 else -5.4,
			"unexplained": 0.1 if change > 0.0 else -21.7, "valuation": -27.9, "dividend_yield": 5.4, "stress": kind == "crash", "crisis": false},
			"market_past": past, "market_firms": {"firms": firms}, "market_fan": fan}, true)
		var told := {"record": 0, "simulated": 0, "crash": 3}[kind] as int
		economy._cache.merge(_market_news(told, 0) if simulated else {"market_news:0": {}}, true)
		_check("market" in economy.tabs(), "market, %s: no tab" % kind)
		for sectors in [false, true]:
			economy._open["sectors"] = sectors
			economy.tab = "market"
			panels.open_window("economy")
			await _walk(main, "market, %s%s" % [kind, ", sectors" if sectors else ""])
			var found: Array = panels._window_body.find_children("*", "Control", true, false)
			var charts := found.filter(func(c): return c.has_method("label_problems"))
			_check(charts.size() == (4 if simulated else 3) + int(told > 0), "market, %s: %d charts" % [kind, charts.size()])
			_check(found.filter(func(c): return c.has_meta("news")).size() == told, "market, %s: the stories" % kind)
			var index: Control = charts[0]
			_check(index.log_y and index.has_data(), "market, %s: the chart of the index" % kind)
			_check(index.series.any(func(x): return x["kind"] == "band") == (simulated and not sectors), "market, %s: the fan" % kind)
			var marks: Array = index.markers.map(func(m): return m["label"])
			_check(("economic crisis" in marks) == (kind == "crash"), "market, %s: the crisis in the chart" % kind)
			for mark in marks:
				_check(mark == "" or economy.Language.current() != "de" or economy.Language.text(mark) != mark, "market, %s: \"%s\" is not German" % [kind, mark])
			var units := found.filter(func(c): return c.has_meta("figures")).map(func(c): return c.get_meta("figures"))
			_check(units == ([1, 2] if simulated else []), "market, %s: units %s" % [kind, units])
			var rows := found.filter(func(c): return c.has_meta("firm"))
			_check(rows.size() == firms.size(), "market, %s: %d firms" % [kind, rows.size()])
			for f in firms:
				var shown := found.filter(func(c): return (c is Label or c is Button) and c.text == Economy.firm_name(f["name"], f["fictional"]))
				_check(shown.size() == 1, "market, %s: %s" % [kind, f["name"]])
				_check(shown.all(func(c): return (c is Button) != f["failed"]), "market, %s: the link of %s" % [kind, f["name"]])
			for note in Economy.Market.NOTES:
				var texts := found.filter(func(c): return c is Label and c.text == Style.units(note))
				_check(texts.size() == 1, "market, %s: the note \"%s\"" % [kind, note])
			for button in found.filter(func(c): return c is Button):
				_check(button.name.begins_with("Tab_") or button.name in ["Index", "Sectors", "NewsBefore", "NewsAfter", "NewsEarlier"] or button.text == "Why?" or button.text.begins_with("Musterwerk"), "market, %s: a button %s" % [kind, button.text])
			panels._close_window()
	economy._open.erase("sectors")
	# An earlier season with stories, two seasons of attention, and its place in the chart of the index.
	economy._cache.merge(_market_news(2, 3), true)
	economy.tab = "market"
	panels.open_window("economy")
	await _press(panels._window_body.find_children("NewsEarlier", "Button", true, false)[0])
	for i in 3:
		await tree.process_frame
	await _walk(main, "market, news of an earlier season")
	var body: Array = panels._window_body.find_children("*", "Control", true, false)
	_check(Economy.Market.News.chosen(economy) == 3 and body.filter(func(c): return c.has_meta("news")).size() == 2, "market: the earlier news")
	var chart: Control = body.filter(func(c): return c.has_method("label_problems"))[0]
	_check(chart.markers.any(func(m): return m["label"] == "chosen season"), "market: the season of the news in the chart")
	panels._close_window()
	economy._open.erase("market_news")
	economy._cache = kept
	economy.history = history
	# The name of a share leads to its firm.
	var firm: String = economy._read("firms")["firms"][0]["name"]
	economy._section = "K"
	panels.open_window("economy")
	economy.open_firm(firm)
	await tree.process_frame
	_check(economy.tab == "firms" and economy.found_firms().any(func(x): return x["name"] == firm), "market: the link to " + firm)
	panels._close_window()
	economy._search = ""
	economy.tab = "overview"


## Made-up stories of the season `ago` seasons back, as `market_news` gives them; three seasons back there is always one.
func _market_news(count: int, ago: int) -> Dictionary:
	var items := []
	for k in count:
		var weeks := PackedFloat64Array()
		for w in 13 if ago == 0 else 26:
			weeks.append(0.0 if w < 2 * k else 0.7 / (k + 1) * pow(0.4, w - 2 * k))
		items.append({"id": k, "kind": ["crash", "failure", "flood"][k], "label": ["Share market", "Insolvency", "Flood"][k],
			"headline": ["Share prices tumble", "Musterwerk 0 GmbH (simulated) is insolvent", "Severe flood: <u1> worst hit"][k],
			"deck": "Damage of 312 million EUR across the country", "day": 14 * k, "link": "", "attention": weeks})
	return {"market_news:%d" % ago: {"items": items, "earliest": 12, "seasons": PackedInt32Array([3] if count == 0 or ago > 0 else [0, 3]),
		"season": "Winter", "year": 2038, "start": "2037-12-01"}}


## The simulated news of the season lead to what explains them.
func _news(economy, panels) -> void:
	var news = main.news
	var item := {}
	for s in news.page_of(-1).get("stories", []):
		if s["link"] != "":
			item = s
	_check(not item.is_empty(), "news: no item with a link after %d seasons" % SEASONS)
	if item.is_empty():
		return
	news.open_page(-1)
	await _walk(main, "newspaper")
	var links: Array = news._body.find_children("Link*", "Button", true, false)
	_check(links.any(func(b): return b.get_meta("link") == item["link"]), "news: %s has no link" % item["headline"])
	# Every kind of link leads where it says; a page without an answer has none.
	for case in [[item["link"], true], ["economy:overview", true], ["window:law", true], ["window:food", true], ["loss:999999", false], ["economy:market", false], ["", false]]:
		var box := VBoxContainer.new()
		main.add_child(box)
		news._link(box, case[0])
		_check(box.get_child_count() == int(case[1]), "news: link %s" % case[0])
		if box.get_child_count() == 1:
			await _press(box.get_child(0))
			var kind: String = case[0].get_slice(":", 0)
			_check(not news.is_open(), "news: the paper stays open over " + case[0])
			if kind == "economy" or kind == "window":
				_check(panels._open_window == ("economy" if kind == "economy" else case[0].get_slice(":", 1)), "news: %s opens %s" % [case[0], panels._open_window])
			else:
				_check(main.explain.is_open() and main.explain.trail == PackedStringArray([case[0]]), "news: %s opens %s" % [case[0], main.explain.trail])
			panels._close_window()
			main.explain.close()
		box.queue_free()
	_check(not "<u" in str(news.page_of(-1)), "news: a place without its name")


## The campaign as a save holds it: the state of the file. Its header has the time of the save, and the checksum at the end
## (32 bytes) covers the header; both are left out.
func _campaign() -> PackedByteArray:
	var path := ProjectSettings.globalize_path("user://economy-check.upsave")
	var err: String = main.actions.api.save_campaign(path, "Check", "Check", "", true)
	_check(err == "", "save: " + err)
	var bytes := FileAccess.get_file_as_bytes(path)
	DirAccess.remove_absolute(path)
	var header := bytes.decode_u32(HEADER_AT)
	_check(header > 0 and header < bytes.size(), "save: no header")
	return bytes.slice(HEADER_AT + 4 + header, bytes.size() - 32)


## Every table names the unit of its columns of figures under their heads (the tables of the tab Trade: `_trade_tables`).
func _units_named(panels, id: String) -> void:
	if id == "trade":
		return
	var columns: int = {"states": 4, "industries": 5, "firms": 2}.get(id, 0)
	var rows: Array = panels._window_body.find_children("Units", "HBoxContainer", true, false)
	_check(rows.size() == (1 if columns > 0 else 0), "tab %s: %d lines with units" % [id, rows.size()])
	for r in rows:
		_check(r.get_meta("figures") == columns, "tab %s: %d of %d columns of figures have a unit" % [id, r.get_meta("figures"), columns])


## The parts add up to the country.
func _figures(api) -> void:
	var s: Dictionary = api.economy_season()
	var p: Dictionary = api.economy_places()
	for key in ["value_added", "jobs", "water"]:
		var states := 0.0
		var industries := 0.0
		for x in p["states"]:
			states += x[key]
		for x in p["industries"]:
			industries += x[key]
		_check(absf(states - industries) < 1e-6 * maxf(states, 1.0), "%s: %f by state, %f by industry" % [key, states, industries])
	var added: float = p["states"].reduce(func(a, x): return a + x["value_added"], 0.0)
	_check(absf(added - s["gdp"]) < 1e-3 * s["gdp"], "output: %f of %f" % [added, s["gdp"]])
	_check(p["cells"]["output"].size() == p["states"].size() * p["industries"].size(), "cells: size")
	_check(api.economy_unit_states().size() == main.sim.unit_count(), "units: size")
	for i in p["industries"]:
		_check(Economy.SECTION_NAMES.has(i["section"]) and i["name"] != "", "industry %s has no name" % i["product"])
	_check(s["causes"].size() == Economy.CAUSE_NAMES.size(), "causes: names")
	var sum := 0.0
	for x in s["causes"]:
		sum += x
	_check(absf(sum - s["loss"]) < 1e-6 * maxf(s["loss"], 1.0), "loss: the causes add up to %f of %f" % [sum, s["loss"]])


## A season of the record, of the simulated years and of a crisis: the overview with all its charts. The figures are made up here,
## because a check does not play to 2028.
func _overviews(economy, panels) -> void:
	economy.tab = "overview"
	var kept: Array = economy.history
	var season: Dictionary = economy._read("season")
	for kind in ["record", "simulated", "crisis"]:
		var list := []
		for k in 40:
			var s := season.duplicate(true)
			s["cycle"] = true
			s["time"] = (2000.0 if kind == "record" else 2024.0) + k / 4.0
			s["active"] = s["time"] >= s["simulated_from"]
			s["crisis"] = kind == "crisis"
			for key in ["gap", "industry", "consumers", "consumption", "investment", "government", "exports", "interest", "unemployment", "inflation", "wage", "real_wage"]:
				s[key] = 3.0 * sin(k / 5.0 + key.length())
			list.append(s)
		economy.history = list
		economy._cache["season"] = list[-1]
		economy._open["more"] = true
		panels.open_window("economy")
		await _walk(main, "overview, " + kind)
		var charts: Array = panels._window_body.find_children("*", "Control", true, false).filter(func(c): return c.has_method("label_problems"))
		_check(charts.size() == 7, "overview, %s: %d charts" % [kind, charts.size()])
		for c in charts:
			_check(c.title != "" and c.y_unit != "" and c.has_data(), "overview, %s: a chart without title, unit or data (%s)" % [kind, c.title])
			if c.title == "Output against its normal level":
				_check(c.series.any(func(x): return x["kind"] == "band") == (kind != "record"), "overview, %s: the fan" % kind)
		panels._close_window()
	economy._open.erase("more")
	economy._cache["season"] = season
	economy.history = kept


func _press(button: Button) -> void:
	button.pressed.emit()
	for i in 4:
		await tree.process_frame


func _tables(economy, panels) -> void:
	economy.tab = "states"
	panels.open_window("economy")
	var states: Array = economy._read("places")["states"]
	for up in [true, false]:
		economy._sort["states"] = ["jobs", up]
		var list: Array = economy._sorted("states", states)
		for i in range(1, list.size()):
			_check(list[i]["jobs"] >= list[i - 1]["jobs"] if up else list[i]["jobs"] <= list[i - 1]["jobs"], "states: not sorted")
	# A click on a state leads to its industries, which add up to it.
	var first: String = states[2]["name"]
	var link: Array = panels._window_body.find_children("*", "Button", true, false).filter(func(b): return b.text == first)
	_check(link.size() == 1, "states: no link of " + first)
	if link.size() == 1:
		await _press(link[0])
		_check(economy.tab == "industries" and economy._state == 2, "states: the link does not lead to the industries")
		var sum: Dictionary = Economy._sum(economy._industries())
		_check(absf(sum["value_added"] - states[2]["value_added"]) < 1e-3, "industries of a state: %f of %f" % [sum["value_added"], states[2]["value_added"]])
	for id in Economy.SECTION_NAMES:
		economy._open[id] = true
	panels.refill(false)
	await _walk(main, "industries of a state, all unfolded")
	economy._state = -1
	panels.refill(false)
	await _walk(main, "industries, all unfolded")
	economy._open.clear()
	# Every Why link of the losses has its page.
	if economy._read("season")["loss"] >= 1.0:
		_check(main.explain.has_cause("loss"), "loss: no page")
		for i in economy._industries():
			if i["loss"] >= 1.0:
				_check(main.explain.has_cause(economy._page(i["cell"])), "loss of %s: no page" % i["name"])
	panels._close_window()


## The deliveries of all states, of one state and of a group of products; a season without a loss and one with losses along the chain; the
## links of firms only in a game where failures pass through them.
func _trade(economy, panels) -> void:
	var api = main.actions.api
	var trade: Dictionary = economy._read("trade")
	var places: Dictionary = economy._read("places")
	var n: int = places["industries"].size()
	var m: int = places["states"].size()
	var linked: bool = OS.get_environment("UPSTREAM_MARKET_CHECK") == "on"
	_check(trade["linked"] == linked, "trade: the switch of the firm network")
	_check(trade["flows"].size() == trade["sections"].size() + 1 and trade["groups"].size() == Economy.Trade.GROUPS.size(), "trade: sizes")
	for g in trade["groups"]:
		_check(Economy.Trade.GROUPS.has(g), "trade: the partners %s have no name" % g)
	# The groups of products add up to all of them.
	for key in ["states", "imports", "exports"]:
		var sum := 0.0
		for x in trade["flows"].slice(1):
			for v in x[key]:
				sum += v
		var all := 0.0
		for v in trade["flows"][0][key]:
			all += v
		_check(all > 0.0 and absf(sum - all) < 1e-6 * all, "trade: %s add up to %f of %f" % [key, sum, all])
	# Both lists of an industry add up to their totals.
	for side in ["suppliers", "buyers"]:
		var list: Dictionary = api.economy_links(2, 5)[side]
		var sum: float = list["rest"]
		for x in list["rows"]:
			sum += x["meur"]
		_check(absf(sum - list["total"]) < 1e-6 * maxf(list["total"], 1.0), "trade: the %s add up to %f of %f" % [side, sum, list["total"]])
	_check(api.economy_links(m, 0).is_empty() and api.economy_links(0, n).is_empty() and api.economy_links(0, -1).is_empty(), "trade: a list of no industry")
	_check(api.economy_firm_links(0).is_empty() != linked, "trade: links of a firm")
	var kept: Dictionary = economy._cache.duplicate()
	var season: Dictionary = economy._read("season").duplicate(true)
	economy._cache["season"] = season
	_check("trade" in economy.tabs(), "trade: no tab")
	var cell := 2 * n + 5
	var supplier: Dictionary = api.economy_links(2, 5)["suppliers"]["rows"].filter(func(x): return x["kind"] == "cell")[0]
	var from: int = supplier["place"] * n + supplier["product"]
	for kind in ["calm", "direct", "passed", "firm"]:
		# The figures of the seasons are made up, because a check does not play to a failure.
		var causes := PackedFloat64Array([0, 0, 0, 0, 0, 0, 0, 0])
		var losses := {"cells": [], "links": [], "firms": [], "closed": [], "imports": []}
		if kind != "calm":
			causes[1] = 40.0
			losses["cells"].append({"cell": from, "loss": 40.0, "causes": causes.duplicate()})
			for k in 14:
				var c := (from + 1 + k) % (n * m)
				if c != cell:
					losses["cells"].append({"cell": c, "loss": 1.0, "causes": PackedFloat64Array([0, 0, 0, 0, 0, 0, 1, 0])})
					losses["imports"].append({"cell": c, "product": 5, "meur": 1.0})
		if kind in ["passed", "firm"]:
			causes[4] = 6.0
			losses["cells"].append({"cell": cell, "loss": 6.0, "causes": PackedFloat64Array([0, 0, 0, 0, 6, 0, 0, 0])})
			losses["links"].append({"cell": cell, "supplier": from, "meur": 6.0})
		if kind == "firm":
			var failed := {"name": "Musterwerk 1 GmbH", "fictional": false, "product": supplier["product"], "state": supplier["place"]}
			losses["firms"].append(failed.merged({"cell": cell, "meur": 5.0}))
			losses["closed"].append(failed.merged({"share": 0.4}))
		losses["cells"].sort_custom(func(a, b): return a["loss"] > b["loss"])
		season["causes"] = causes
		season["loss"] = causes[1] + causes[4]
		economy._cache.merge({"season": season, "chain_losses": losses}, true)
		var line: String = Economy.Trade.headline(season, Economy.LEAST_LOSS)
		# The whole loss and the part that was passed on, each by its name.
		var words: String = {"calm": "without a loss", "direct": "40 million EUR of output lost this season, nothing"}.get(kind, "46 million EUR of output lost this season, 6.0 of it")
		_check(line.contains(words), "trade, %s: headline %s" % [kind, line])
		for state in [-1, 2]:
			for group in [0, 3]:
				economy._state = state
				economy._trade._group = group
				economy._trade._product = 5
				economy.tab = "trade"
				panels.open_window("economy")
				await _walk(main, "trade, %s, state %d, products %d" % [kind, state, group])
				await _trade_tables(economy, panels, "trade, %s, state %d" % [kind, state], kind, linked, m)
				panels._close_window()
	# A click on a state of the map shows its deliveries, a second one all again; so do the links of the table.
	economy._state = -1
	economy._trade._product = -1
	panels.open_window("economy")
	for i in 4:
		await tree.process_frame
	var map: Control = panels._window_body.find_children("Flows", "Control", true, false)[0]
	for want in [1, -1]:
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = true
		click.position = map._state_at[1]
		_check(map._get_tooltip(click.position) != "", "trade: a state without a tooltip")
		map._gui_input(click)
		for i in 4:
			await tree.process_frame
		_check(economy._state == want, "trade: a click on a state chooses %d" % economy._state)
		map = panels._window_body.find_children("Flows", "Control", true, false)[0]
	_check(map._bands.size() > 10 and map._bands.all(func(b): return b["width"] <= map.WIDEST + 0.01), "trade: %d flows on the map" % map._bands.size())
	for b in map._bands:
		var words: PackedStringArray = map.describe(b)
		_check(words.size() == 3, "trade: a flow without its value")
		if economy.Language.current() == "de":
			for i in 3:
				_check(not "Euro area" in words[0] and (i == 0 or economy.Language.text(words[i]) != words[i]), "trade: \"%s\" is not German" % words[i])
	panels._close_window()
	economy._cache = kept
	economy._trade._group = 0
	economy.tab = "overview"


func _trade_tables(economy, panels, where: String, kind: String, linked: bool, m: int) -> void:
	var found: Array = panels._window_body.find_children("*", "Control", true, false)
	var labels: Array = found.filter(func(c): return c is Label).map(func(l): return l.text)
	_check(labels.any(func(t): return t.contains("nobody measures it")), where + ": the line that the trade is an estimate")
	_check(labels.has(Style.units(Economy.Trade.NOTE)), where + ": the line about the year of the deliveries")
	var count := func(key: String) -> int: return found.filter(func(c): return c.has_meta(key)).size()
	_check(count.call("state") == (m if economy._state < 0 else 0), where + ": the table of the states")
	_check(count.call("partner") == (m + Economy.Trade.GROUPS.size() if economy._state >= 0 else 0), where + ": the table of the partners")
	var losers: int = count.call("loser")
	_check(losers == 0 if kind == "calm" else (losers == 10 or economy._state >= 0), "%s: %d industries with a loss" % [where, losers])
	_check(count.call("side") > 12, where + ": the suppliers and buyers")
	# Four or five tables, each with the units of its columns.
	_check(found.filter(func(c): return c.has_meta("figures")).size() >= 3, where + ": tables without units")
	for r in found.filter(func(c): return c.has_meta("figures")):
		_check(r.get_meta("figures") >= 1, where + ": a table without units")
	if economy._state == 2 and kind in ["passed", "firm"]:
		var cause := "Supplier Musterwerk 1 GmbH (simulated) failed" if kind == "firm" else "Missing deliveries from "
		_check(labels.any(func(t): return t.begins_with(cause)), "%s: the cause \"%s\"" % [where, cause])
		_check(count.call("overlay") >= 1, where + ": the loss of the supplier in the list")
	# Links of firms: only where failures pass through them, with their note, and a real name never without its mark.
	_check(labels.has(Style.units(Economy.Trade.FIRM_NOTE)) == linked, where + ": the links of firms")
	_check(count.call("closed") == int(linked and kind == "firm"), where + ": the failed firm")
	var real := {}
	for f in economy._read("firms")["firms"]:
		if not f["fictional"]:
			real[f["name"]] = true
	for t in labels:
		_check(not real.has(t), "%s: %s stands without its mark" % [where, t])


func _firms(economy, panels) -> void:
	economy.tab = "firms"
	economy.failures = [[2030.0, "Musterwerk 1 GmbH", false, "Chemicals", "Tirol"], [2031.0, "Alfels Werke GmbH", true, "Chemicals", "Tirol"]]
	for i in 12:
		economy.failures.append([2032.0 + i, "Alfels Werke GmbH", true, "Chemicals", "Tirol"])
	economy._open["failures"] = true
	economy.Language.add_names(PackedStringArray(["Alfels Werke GmbH"]))
	economy._cache["season"]["time"] += 100.0
	economy._all_firms = true
	panels.open_window("economy")
	await _walk(main, "firms, all")
	economy._cache["season"]["time"] -= 100.0
	economy.failures = []
	var real: Array = economy._read("firms")["firms"].filter(func(f): return not f["fictional"])
	for f in real:
		_check(not f.has("equity") and not f.has("cash"), "firms: the accounts of " + f["name"])
		_check(Economy.firm_name(f["name"], false).ends_with("(simulated)"), "firms: a real name without its mark")
	for l in panels._window_body.find_children("*", "Label", true, false):
		for f in real:
			_check(l.text != f["name"], "firms: %s stands without its mark" % f["name"])
	var all: int = economy.found_firms().size()
	economy._search = "werk 12"
	_check(economy.found_firms().size() > 0 and economy.found_firms().size() < all, "firms: the search")
	economy._search = "zzzz"
	panels.refill()
	await _walk(main, "firms, none found")
	economy._search = ""
	economy._all_firms = false
	economy._open.clear()
	panels._close_window()


func _map(economy, panels) -> void:
	for key in Economy.MAPS:
		if economy._largest(key) <= 0.0:
			continue
		economy.show_map(key)
		_check(main.views.finding and economy._chip.visible, "map %s: no colours" % key)
		await _walk(main, "map of " + key)
		var free: Rect2 = main.layout.region.get_global_rect().grow(3.0)
		var chip: Rect2 = economy._chip.get_global_rect()
		_check(chip.position.x >= free.position.x and chip.end.x <= free.end.x, "map %s: the note is wider than the free map (%s in %s)" % [key, chip, free])
	# A search takes the map over, and the window takes it back.
	main.analysis._start("", [["people", 500.0]], true)
	_check(main.views.finding and not economy._chip.visible and economy.map_shows == "", "map: the search does not take over")
	economy.show_map("jobs")
	_check(main.views.finding and economy._chip.visible and not main.analysis.active(), "map: the window does not take over")
	main.analysis.refresh()
	_check(main.views.finding, "map: the search ended the colours of the window")
	economy.clear_map()
	_check(not main.views.finding and not economy._chip.visible, "map: the colours stay")
	panels._close_window()


func _build_panel(economy) -> void:
	for tool in ["wells", "flood_protection"]:
		if not main.actions.tool_available(tool):
			continue
		main.actions.select_tool(tool)
		main.action_panels._on_hover(0)
		var text: String = economy.exposure_text(tool, PackedInt32Array([0]))
		_check("million EUR" in text, "build panel, %s: %s" % [tool, text])
		await _walk(main, "build panel, " + tool)
		main.actions.select_tool("")
	_check(economy.exposure_text("station", PackedInt32Array([0])) == "", "build panel: a station has no exposure")
