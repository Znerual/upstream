extends RefCounted
## The cases of the map layer "Transport" (transport_map.gd) and of its links in the tab "Trade", on the page Why and in the season
## report; economy_window_checks.gd runs them in the game of the economy fixture, in English and in German. The closures are made up on
## the links of the package, because which season closes a link is chance; the accessors are tested in Rust.

const Economy := preload("res://scripts/economy.gd")
const Language := preload("res://scripts/language.gd")
const TransportMap := preload("res://scripts/transport_map.gd")

## The made-up slow links are nine from here on; in the other states some of them are closed too.
const SLOW_FROM := 2

var cases  # economy_window_checks.gd
var main: Node
var tree: SceneTree


func _check(ok: bool, what: String) -> void:
	cases._check(ok, what)


func run(p_cases) -> void:
	cases = p_cases
	main = cases.main
	tree = cases.tree
	var layer = main.transport
	var economy = main.economy
	var api = main.actions.api
	_check(api.economy_transport_on() and layer.available(), "transport: no links in the game")
	_check(main.views._overlays.any(func(o): return o["name"] == TransportMap.TITLE), "transport: no entry in Map views")
	var real: Dictionary = economy._read("transport")
	_check(real["links"].size() > 10, "transport: %d links" % real["links"].size())
	_check(not economy._cache.has("transport_detours"), "transport: the detours are read before the layer is on")
	layer.set_enabled(true)
	await cases._walk(main, "transport, as played")
	_check(layer._drawing.links.size() == real["links"].size(), "transport: links on the map")
	var detours: Dictionary = economy._read("transport_detours")
	for kind in ["open", "slow", "closed", "record", "early"]:
		var time: float = economy._cache["season"]["time"]
		economy._cache["transport"] = _made(real, kind)
		economy._cache["transport_detours"] = {} if kind in ["open", "slow"] else {0: 260.0, 1: 60.0, 2: -1.0}
		if kind == "early":
			economy._cache["season"]["time"] = economy._cache["season"]["structure_from"] - 1.0
		layer._listed = kind in ["closed", "slow"]
		layer.refresh()
		await cases._walk(main, "transport, " + kind)
		_look(layer, kind)
		economy._cache["season"]["time"] = time
		if kind != "early":
			await _trade(economy, layer, kind)
	economy._cache["transport"] = real
	economy._cache["transport_detours"] = detours
	layer._listed = false
	# A target of the page Why turns the layer on, at its link.
	layer.set_enabled(false)
	_check(not layer._panel.visible and not layer._drawing.visible, "transport: the layer stays")
	var id: String = real["links"][0]["id"]
	main.explain.open_target("transport:" + id)
	_check(layer.enabled and layer.highlighted == id, "transport: a link of the page Why leads to \"%s\"" % layer.highlighted)
	# So does the story of a large closure in the newspaper.
	layer.set_enabled(false)
	var paper := VBoxContainer.new()
	main.add_child(paper)
	main.news._link(paper, "transport:" + id)
	var link: Button = paper.get_node_or_null("Link")
	_check(link != null and link.text == "Show on the map", "transport: no link in the newspaper")
	if link != null:
		link.pressed.emit()
	_check(layer.enabled and layer.highlighted == id, "transport: the newspaper leads to \"%s\"" % layer.highlighted)
	paper.queue_free()
	layer.set_quiet(true)
	_check(not layer._panel.visible and layer._drawing.visible, "transport: the panel stays while something is built")
	layer.set_quiet(false)
	layer.set_enabled(false)


## The links of the package with closures of every cause; the second link is one whose tonnes are not shown.
func _made(real: Dictionary, kind: String) -> Dictionary:
	var out := real.duplicate(true)
	var causes: Array = TransportMap.CAUSES
	for i in out["links"].size():
		var l: Dictionary = out["links"][i]
		l["closures"] = []
		l["blocked"] = []
		l["slowed"] = []
		if kind != "open" and i >= SLOW_FROM and i < SLOW_FROM + 9:
			l["slowed"] = [{"cause": "snow", "days": 1.0 + i - SLOW_FROM, "speed": 0.98 - 0.04 * (i - SLOW_FROM), "capacity": 0.9, "meur": 0.1 * (i - SLOW_FROM)}]
		if kind != "open" and i == SLOW_FROM + 2:
			l["blocked"] = [{"cause": "heavy snowfall", "hours": 6.4, "meur": 0.01}]
		l["closed"] = false
		l["kt_year"] = -1.0 if i == 1 else 12000.0
		if kind not in ["open", "slow"] and i < 2 * causes.size():
			var left := 12.4 if i % 2 == 0 else 0.0
			l["closed"] = left > 0.0
			l["closures"] = [{"cause": causes[i % causes.size()], "days": 20.0 + left, "days_now": 20.0 - i, "days_left": left,
				"kt": -1.0 if i == 1 else 340.0, "meur": 1.0 + i}]
	out["works"] = [] if kind == "open" else range(8).map(func(i): return {"link": i, "value_meur": 20.0 - i, "days": 300.0, "days_left": 40.0 * (i % 2), "new": i == 1})
	out["works_payer"] = "ASFINAG"
	out["active"] = kind != "record"
	out.merge({"extra_meur": 3.4, "transit_meur": 0.6, "detour_kt": 812.0, "stopped_kt": 55.0, "lost_meur": 4.1, "delay_meur": 0.0 if kind == "open" else 1.2,
		"snow_lines": 0 if kind in ["open", "slow"] else 2, "snowfalls": 0 if kind in ["open", "slow"] else 1}, true)
	return out


func _look(layer, kind: String) -> void:
	var words := _words(layer._body)
	_check(_has(words, TransportMap.NOTE) == (kind != "early"), "transport, %s: the note on what is not known" % kind)
	_check(_has(words, TransportMap.RECORD) == (kind == "record"), "transport, %s: the note on the record" % kind)
	_check((layer._drawing.links.is_empty()) == (kind == "early"), "transport, %s: links on the map" % kind)
	var data: Dictionary = layer.economy._cache["transport"]
	_check(TransportMap.hindered_texts(data).size() == (0 if kind == "open" else 2), "transport, %s: %s" % [kind, TransportMap.hindered_texts(data)])
	if kind == "slow":
		# A slow or blocked line is no closed one: no red, and the headline says so.
		_check(_has(words, "No closed lines this season"), "transport, slow: the headline")
		_check(TransportMap.closed_list(data).is_empty() and not layer._drawing.links.any(func(l): return l["closed"]), "transport, slow: a closed line")
		_check(layer._drawing.slow_order.size() == 9 and layer._drawing.slow_order[0] == SLOW_FROM + 8, "transport, slow: the costliest slow line")
		var tip := "".join(TransportMap.describe(layer._drawing.links[SLOW_FROM + 2]))
		_check(tip.contains("7") and tip.contains("90") and tip.contains("3"), "transport, slow: the line under the mouse: %s" % tip)
		_check(layer._body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta("slow")).size() == TransportMap.ROWS, "transport: slow lines in the list")
	if kind != "closed":
		return
	_check(layer._body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta("link")).size() == TransportMap.ROWS, "transport: closures in the list")
	var link: Dictionary = layer._drawing.links[1]
	var tip := TransportMap.describe(link)
	_check(tip.size() == 5 + int(link["snow"]) and not "".join(tip).contains("340"), "transport: tonnes of a small pass: %s" % [tip])
	_check("".join(TransportMap.describe(layer._drawing.links[0])).contains("12"), "transport: tonnes of a main line")
	# The mouse finds a link where it is drawn.
	var drawn: Array = layer._drawing._lines
	for i in drawn.size():
		if not drawn[i].is_empty():
			_check(layer._drawing.nearest(drawn[i][5]) >= 0, "transport: no link under the mouse")
			layer._drawing.hovered = i
			layer._drawing.queue_redraw()
			break


func _trade(economy, layer, kind: String) -> void:
	economy.tab = "trade"
	main.action_panels.open_window("economy")
	await cases._walk(main, "trade, transport " + kind)
	var body = main.action_panels._window_body
	var words := _words(body)
	_check(_has(words, "Transport this season"), "trade, transport %s: no section" % kind)
	var rows: Array = body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta("closed_line"))
	var slow: Array = body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta("slow_line"))
	_check(slow.size() == (0 if kind == "open" else Economy.Trade.TradeTransport.SLOW_ROWS), "trade, transport %s: %d slow lines" % [kind, slow.size()])
	var works: Array = body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta("work_line"))
	_check(works.size() == (0 if kind == "open" else Economy.Trade.TradeTransport.WORK_ROWS), "trade, transport %s: %d works" % [kind, works.size()])
	_check(_has(words, "No line was closed for a day or longer.") == (kind == "slow"), "trade, transport %s: only slow lines" % kind)
	_check(rows.size() == (0 if kind in ["open", "slow"] else Economy.Trade.TradeTransport.ROWS), "trade, transport %s: %d closed lines" % [kind, rows.size()])
	_check(_has(words, TransportMap.NOTE), "trade, transport %s: the note on what is not known" % kind)
	_check(_has(words, TransportMap.snowfall_text({"snow_lines": 2, "snowfalls": 1})) == (kind not in ["open", "slow"]), "trade, transport %s: one snowfall, two lines" % kind)
	if not rows.is_empty():
		layer.set_enabled(false)
		rows[0].get_child(0).pressed.emit()
		_check(layer.enabled and layer.highlighted == rows[0].get_meta("closed_line"), "trade: a closed line does not lead to the map")
	main.action_panels._close_window()


func _words(body: Control) -> Array:
	return body.find_children("*", "Label", true, false).map(func(l): return l.text)


## A text stands in a window as it was written; its translation may come only when it is drawn.
func _has(words: Array, text: String) -> bool:
	return words.has(text) or words.has(Language.text(text))
