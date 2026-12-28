extends RefCounted
## The cases of the travel of persons: its accessors, the tab "Travel this season" (travel.gd) and the readings "Load" and "Condition" of the
## map layer "Transport" (travel_map.gd). economy_window_checks.gd runs them in the game of the economy fixture, in English and in German,
## once without the travel (every view says so in one line) and once with it (market_fixture.py). What a season seldom has (a new line, a
## worn line, a large loss) is made up on the lines of the package.

const Travel := preload("res://scripts/travel.gd")
const TravelMap := preload("res://scripts/travel_map.gd")
const TicketHistory := preload("res://scripts/ticket_history.gd")
const Language := preload("res://scripts/language.gd")

const FIELDS := ["id", "mode", "link", "from", "to", "a", "b", "km", "abroad", "open", "new", "counted", "persons", "light", "heavy", "share", "hours",
	"usual_hours", "condition", "days_closed", "days_slow", "lost_kh"]

var cases  # economy_window_checks.gd
var main: Node
var economy
var layer


func _check(ok: bool, what: String) -> void:
	cases._check(ok, "travel: " + what)


func run(p_cases) -> void:
	cases = p_cases
	main = cases.main
	economy = main.economy
	layer = main.transport
	var api = main.actions.api
	# In the first year there is nothing to compare with.
	_check(api.economy_travel_change().is_empty(), "a comparison in the first year")
	main._advance()
	main.hud.hide_summary()
	var before = cases._campaign()
	_check("travel" in economy.tabs(), "no tab")
	_check(layer.reading == "closures", "the layer does not start with the closures")
	# The model of the flat-rate tickets is off here (ticket_window_checks.gd has it on): nothing of it shows.
	_check(api.economy_tickets().is_empty() and not api.economy_tickets_on() and api.economy_ticket_list().is_empty() and api.economy_ticket_lines().is_empty() and api.economy_state_tickets().is_empty(), "a ticket without its model")
	_check(not main.explain.has_cause("ticket") and api.policies().all(func(p): return not p["kind"] in ["NationalTicket", "StateTicket"]), "a law or a page on the ticket without its model")
	_check(api.economy_travel_on() == (OS.get_environment("UPSTREAM_MARKET_CHECK") == "on"), "the switch")
	if api.economy_travel_on():
		_accessors(api)
		await _tab()
		await _readings()
	else:
		await _without(api)
	layer.read("closures")
	layer.set_enabled(false)
	_check(cases._campaign() == before, "a view changed the campaign")


## The coupling is off: one line, and no figure.
func _without(api) -> void:
	for d in [api.economy_travel(), api.economy_travel_lines(), api.economy_travel_change()]:
		_check(d.is_empty(), "off: a figure")
	_check(not main.explain.has_cause("travel"), "off: a page Why")
	var body := await _open("off")
	_check(_words(body).filter(func(w): return Language.text(TravelMap.OFF) == w or TravelMap.OFF == w).size() == 1, "off: the tab does not say so")
	_check(body.find_child("LossBar", true, false) == null and body.find_child("TicketPart", true, false) == null, "off: a chart without figures")
	main.action_panels._close_window()
	layer.set_enabled(true)
	for reading in ["load", "condition"]:
		layer.read(reading)
		await cases._walk(main, "travel, off, " + reading)
		_check(_has(layer._body, TravelMap.OFF) and layer._drawing.links.is_empty(), "off: the reading " + reading)


func _accessors(api) -> void:
	var lines: Array = economy._read("travel_lines")["lines"]
	_check(lines.size() > 10, "%d lines" % lines.size())
	for l in lines:
		_check(FIELDS.all(func(f): return l.has(f)), "a line without %s" % [FIELDS.filter(func(f): return not l.has(f))])
	_check(lines.any(func(l): return l["counted"]) and lines.any(func(l): return not l["counted"]), "counted and other lines")
	_check(lines.any(func(l): return l["abroad"]) and lines.any(func(l): return l["persons"] > 0.0 and l["share"] > 0.0), "loads")
	var links: Array = economy._read("transport")["links"]
	_check(lines.all(func(l): return l["link"] < 0 or links[l["link"]]["id"] == l["id"]), "the place of a line in the links of the freight")
	var s: Dictionary = economy._read("travel")
	for mode in Travel.MODES:
		_check(s["trips"][mode] > 0.0 and s["km"][mode] > 0.0, "nobody travels by " + mode)
	_check(["lost_k", "switched_k", "cost_meur", "without_path"].all(func(f): return s.has(f)) and Travel.LOSSES.keys().all(func(f): return s[f] >= 0.0), "the losses")
	var c: Dictionary = api.economy_travel_change()
	for mode in Travel.MODES:
		var parts := 0.0
		for cause in ["people", "income", "prices", "tickets", "state_tickets", "trains", "lines"]:
			parts += c[cause][mode] if c.has(cause) else 0.0
		_check(absf(parts - (c["now"][mode] - c["before"][mode])) < 1e-9, "the parts of the change of " + mode)
		_check(absf(c["now"][mode] - s["km"][mode]) < 1e-9 and absf(c["trips_now"][mode] - s["trips"][mode]) < 1e-9, "two figures for " + mode)


func _open(state: String) -> Control:
	economy.tab = "travel"
	main.action_panels.open_window("economy")
	await cases._walk(main, "travel, " + state)
	return main.action_panels._window_body


## The tab as played, in a first year, and with a season of many losses.
func _tab() -> void:
	var real: Dictionary = economy._read("travel")
	var change: Dictionary = economy._read("travel_change")
	var lines: Dictionary = economy._read("travel_lines")
	for kind in ["played", "first year", "losses", "quiet"]:
		economy._cache["travel_change"] = change
		if kind == "first year":
			economy._cache["travel_change"] = {}
		elif kind == "losses":
			economy._cache["travel"] = real.merged({"congestion_mh": 23.0, "closure_mh": 0.2, "slow_mh": 5.4, "fault_mh": 0.01, "without_path": 3.2, "lost_k": 27.4, "cost_meur": 71.0}, true)
			economy._cache["travel_lines"] = _made(lines)
		elif kind == "quiet":
			economy._cache["travel"] = real.merged({"congestion_mh": 0.0, "closure_mh": 0.0, "slow_mh": 0.0, "fault_mh": 0.0}, true)
			economy._cache["travel_lines"] = {"lines": lines["lines"].map(func(l): return l.merged({"lost_kh": 0.0}, true))}
		var body := await _open(kind)
		_check(_rows(body, "travel_mode").size() == 3, kind + ": rows of the ways to travel")
		_check(body.find_child("TicketPart", true, false) == null, kind + ": a part on the tickets without their model")
		_check(body.find_child("TicketHistory", true, false) != null and _has(body, TicketHistory.NONE), kind + ": the recorded tickets, none in 1950")
		for text in [Travel.TESTS, Travel.ABROAD]:
			_check(_says(body, text), kind + ": what is not known")
		_check(_has(body, "The comparison begins after the first year.") == (kind == "first year"), kind + ": the comparison")
		_check(_has(body, Travel.EARLY), kind + ": the years before 2024")  # the fixture plays in 1950
		var bar: Travel.LossBar = body.find_child("LossBar", true, false)
		var widths := bar.widths()
		if kind == "losses":
			_check(widths.all(func(w): return w >= Travel.LossBar.LEAST) and absf(widths.reduce(func(a, b): return a + b) - bar.size.x) < 0.1, "the bar: %s" % [widths])
			var worst := _rows(body, "travel_line")
			_check(worst.size() == Travel.ROWS and worst[0].get_meta("travel_line") == Travel.worst(economy)[0]["id"], "the worst lines")
			_check(_words(body).any(func(w): return w.contains("3") and w.contains(": 3.") and not w.contains("%.0f")), "goods trains without a path")
			var id: String = worst[0].get_meta("travel_line")
			worst[0].find_children("*", "Button", true, false)[0].pressed.emit()
			_check(layer.enabled and layer.reading == "load" and layer.picked == id and main.action_panels._open_window == "", "a line does not lead to the map")
			layer.set_enabled(false)
		elif kind == "quiet":
			_check(widths.max() == 0.0 and _rows(body, "travel_line").is_empty() and _has(body, "No line was closed, slow or broken this season."), "quiet: a loss")
		elif kind == "played":
			_check(main.explain.has_cause("travel"), "no page Why")
			main.action_panels._close_window()
			main.explain.open("travel")
			await cases._walk(main, "travel, page Why")
			main.explain.close()
		main.action_panels._close_window()
	economy._cache.merge({"travel": real, "travel_change": change, "travel_lines": lines}, true)


## Lines of every kind: new, without a count, worn, full, and with a loss.
func _made(real: Dictionary) -> Dictionary:
	var out := real.duplicate(true)
	var i := 0
	for l in out["lines"]:
		if l["abroad"]:
			continue
		l["persons"] = [900.0, 12000.0, 31000.0, 88000.0][i % 4]
		l["share"] = [0.2, 0.7, 1.4][i % 3]
		l["condition"] = [0.73, 0.5, 0.3][i % 3]
		l["counted"] = i % 2 == 0
		l["new"] = i == 1
		l["days_closed"] = 0.4 if i == 2 else 0.0
		l["days_slow"] = 11.2
		l["lost_kh"] = 0.5 + i
		i += 1
	return out


func _readings() -> void:
	var real: Dictionary = economy._read("travel_lines")
	layer.set_enabled(true)
	for made in [false, true]:
		economy._cache["travel_lines"] = _made(real) if made else real
		for reading in ["load", "condition"]:
			layer._body.get_child(0).get_node("Reading_" + reading).pressed.emit()
			await main.get_tree().process_frame
			await cases._walk(main, "travel, map, " + reading)
			_check(layer.reading == reading and layer._drawing.links.size() == real["lines"].filter(func(l): return l["open"]).size(), reading + ": lines on the map")
			_check(_says(layer._body, TravelMap.NO_RECORD) == (reading == "condition"), reading + ": what it rests on")
			_check(_says(layer._body, TravelMap.ABROAD) == (reading == "load"), reading + ": travellers from abroad")
	# The figures of a line after a click on the map: a new one has a range, never a single number of persons.
	layer.read("load")
	var links: Array = layer._drawing.links
	_check(links.any(func(l): return l["border"]) and not links.any(func(l): return l["border"] and l["abroad"]), "lines to the border")
	for i in links.size():
		var l: Dictionary = links[i]
		layer._drawing.hovered = i
		main.views.ground_clicked.emit(Vector2.ZERO)
		var tip := "\n".join(TravelMap.describe(l, "load"))
		if l["abroad"]:
			_check(layer.picked == "" and tip.count("\n") == 1, "a line abroad has figures: " + tip)
			continue
		_check(layer.picked == l["id"], "a click on a line")
		_check(layer._body.find_child("LineFigures", true, false) != null, "no figures of a line")
		_check(TravelMap.rows(l).all(func(r): return r[2] in ["count", "rule", "estimate", "timetable", "simulated"]), "a figure without its basis")
		_check(_says(layer._body, TravelMap.NEW_LINE) == l["new"], "a new line without its range")
		if l["new"]:
			await cases._walk(main, "travel, a new line")
			var persons: String = TravelMap.rows(l)[1][1]
			_check(persons.contains("6,000") and persons.contains("24,000") and not tip.contains("12,000"), "the range of a new line: " + persons)
		elif not l["counted"]:
			_check(_says(layer._body, TravelMap.RULE_LINE), "a rule passes for a count")
	await cases._walk(main, "travel, a line")
	layer._drawing.hovered = -1
	main.views.ground_clicked.emit(Vector2.ZERO)
	_check(layer.picked == "" and layer._body.find_child("LineFigures", true, false) == null, "a click beside the lines")
	for x in [[4999.0, 0], [5000.0, 1], [50000.0, 3]]:
		_check(TravelMap.width_step(x[0]) == x[1], "width of %s" % [x])
	_check(TravelMap.share_step(0.84) == 1 and TravelMap.share_step(0.85) == 2 and TravelMap.grade(0.65) == 0 and TravelMap.grade(0.44) == 2, "steps")
	var strokes := TravelMap.dashes(PackedVector2Array([Vector2.ZERO, Vector2(10, 0), Vector2(30, 0)]))
	_check(strokes.size() == 3 and strokes[0][-1] == Vector2(9, 0) and strokes[1][0] == Vector2(14, 0), "a broken line: %s" % [strokes])
	economy._cache["travel_lines"] = real
	# The newspaper leads to a new line.
	layer.set_enabled(false)
	main.explain.open_target("travel:" + links[0]["id"])
	_check(layer.enabled and layer.reading == "load" and layer.picked == links[0]["id"], "the story of a new line")


func _rows(body: Control, meta: String) -> Array:
	return body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta(meta))


func _words(node: Node) -> Array:
	return node.find_children("*", "Label", true, false).map(func(l): return l.text)


func _has(node: Node, text: String) -> bool:
	return _words(node).any(func(w): return w == text or w == Language.text(text))


## The text is a part of a label, as when several notes stand in one paragraph.
func _says(node: Node, text: String) -> bool:
	return _words(node).any(func(w): return w.contains(text) or w.contains(Language.text(text)))
