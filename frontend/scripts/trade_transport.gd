extends RefCounted
## Section "Transport this season" of the tab "Trade" (trade.gd; docs/modules/economy.md, "Window"): the roads, railways and river
## sections that the simulated weather closed or slowed, the freight that took another way or found none, and what it cost. It reads
## `UpstreamActions.economy_transport` through the cache of economy.gd and changes nothing; the lines lead to the map layer
## (transport_map.gd). Nothing is shown in a game without the links.

const Style := preload("res://scripts/style.gd")
const TransportMap := preload("res://scripts/transport_map.gd")
const ClassMark := preload("res://scripts/class_mark.gd")

const ROWS := 6
const SLOW_ROWS := 4
const WORK_ROWS := 5
## Place of the cause "Interrupted transport" in the order of the model.
const CAUSE := 8


static func fill(economy, body: Control) -> void:
	var data: Dictionary = economy._read("transport")
	if data.is_empty():
		return
	Style.gap(body, Style.SPACE_1)
	Style.text(body, "Transport this season", "title")
	var closed := TransportMap.closed_list(data)
	var slowed := TransportMap.slowed_list(data)
	var hindered := TransportMap.hindered_texts(data)
	if closed.is_empty() and hindered.is_empty():
		Style.text(body, "All roads, railways and river sections of the model were open.", "body", true)
	else:
		_figures(economy, body, data)
		if closed.is_empty():
			Style.text(body, "No line was closed for a day or longer.", "body", true)
		else:
			_table(economy, body, closed)
		for text in hindered:
			Style.text(body, text, "body", true)
		if TransportMap.blocked_count(data) > 0:
			ClassMark.add(body, "snow_blocked")
		if not slowed.is_empty():
			_slow_table(economy, body, slowed)
		var snow := TransportMap.snowfall_text(data)
		if snow != "":
			Style.text(body, snow, "small")
	_works(economy, body, data)
	Style.text(body, TransportMap.NOTE, "small", true)
	var row: Control = economy._line(body, Style.SPACE_3)
	if economy.transport != null:
		var b: Button = economy._button(row, "Show on the map", _to_map.bind(economy, ""), "LinkLikeButton")
		b.name = "ToMap"
	economy._why(row, "transport" if not (closed.is_empty() and hindered.is_empty()) else "")


static func _to_map(economy, id: String) -> void:
	if economy.panels != null:
		economy.panels._close_window()
	economy.transport.show_link(id)


static func _figures(economy, body: Control, data: Dictionary) -> void:
	var lines: int = data["links"].filter(func(l): return not l["closures"].is_empty()).size()
	var figures: Control = economy._line(body, Style.SPACE_5)
	economy._figure(figures, "Closed lines", str(lines), "this season", "Links of the graph that were closed for a part of the season, without those that snow blocked for some hours only.")
	economy._figure(figures, "Detours", _thousand(data["detour_kt"]), "thousand t", "Freight that took a longer way around the closed lines, without the transit through the country.")
	economy._figure(figures, "No way left", _thousand(data["stopped_kt"]), "thousand t", "Freight that had no other way on its road, railway or river and did not arrive in these weeks.")
	economy._figure(figures, "Cost of the detours", economy._lost(data["extra_meur"] - data.get("delay_meur", 0.0)), "million EUR", "The longer ways, and the waiting at lines that were blocked for hours, cost the buyers of the goods this much more.")
	if data.get("delay_meur", 0.0) >= 0.05:
		economy._figure(figures, "Cost of slow lines", economy._lost(data["delay_meur"]), "million EUR", "Snow makes lorries and trains slower until the winter service has cleared the lines. The buyers of the goods pay for the time.")
	economy._figure(figures, "Lost output", economy._lost(data["lost_meur"]), "million EUR", "Output lost through closed and slow lines: the cost of the detours, of the longer time, and the goods that did not arrive.")
	if data["transit_meur"] >= economy.LEAST_LOSS:
		Style.text(body, "Freight that only crosses the country paid %s million EUR more for its detours. This is not part of the loss." % economy.meur(data["transit_meur"]), "small", true)
	if not data["active"]:
		Style.text(body, TransportMap.RECORD, "small", true)


static func _thousand(kt: float) -> String:
	return "-" if kt < 0.5 else Style.grouped(kt)


static func _table(economy, body: Control, closed: Array) -> void:
	var head: Control = economy._line(body)
	economy._cell(head, "Closed line", 0, "small")
	economy._cell(head, "Cause and days", 0, "small")
	economy._cell(head, "Its freight in this time", 150, "small", "Freight that would have used the line on these days. Only for main lines: on small passes the model is too uncertain.")
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for x in closed.slice(0, ROWS):
		var l: Dictionary = x[0]
		var row: Control = economy._line(body)
		row.set_meta("closed_line", l["id"])
		_link(economy, row, TransportMap.link_name(l), l["id"])
		var cause := VBoxContainer.new()
		cause.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cause.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		cause.add_theme_constant_override("separation", 0)
		row.add_child(cause)
		economy._cell(cause, TransportMap.closure_text(x[1]), 0, "small").autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		if x[1]["cause"] == TransportMap.DANGER:
			ClassMark.add(cause, "snow_closures")
		elif x[1]["cause"] == "debris flow":
			ClassMark.add(cause, "debris_closures")
		elif x[1]["cause"] == "flood":
			ClassMark.add(cause, "flood_closures")
		economy._cell(row, TransportMap.tonnes(x[1]["kt"]) if x[1]["kt"] >= 0.0 else "too uncertain", 150, "small")
		Style.rule(body, Style.HAIRLINE, Style.RULE)
	if closed.size() > ROWS:
		Style.text(body, "More closures on the map: %d" % (closed.size() - ROWS), "small")


## The costliest lines that were open but slower.
static func _slow_table(economy, body: Control, slowed: Array) -> void:
	var head: Control = economy._line(body)
	economy._cell(head, "Slow line", 0, "small")
	economy._cell(head, "Cause and days", 0, "small")
	economy._cell(head, "Usual speed", 110, "small", "Mean share of the usual speed on these days.")
	economy._cell(head, "Usual capacity", 110, "small", "Least share of the usual capacity on these days. It costs nothing in the model yet.")
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for x in slowed.slice(0, SLOW_ROWS):
		var s: Dictionary = x[1]
		var days := int(ceil(s["days"]))
		var row: Control = economy._line(body)
		row.set_meta("slow_line", x[0]["id"])
		_link(economy, row, TransportMap.link_name(x[0]), x[0]["id"])
		economy._cell(row, "%s, slower on %d day%s" % [s["cause"], days, "" if days == 1 else "s"], 0, "small")
		economy._cell(row, "%.0f %%" % (100.0 * s["speed"]), 110, "small")
		economy._cell(row, "%.0f %%" % (100.0 * s["capacity"]), 110, "small")
		Style.rule(body, Style.HAIRLINE, Style.RULE)
	if slowed.size() > SLOW_ROWS:
		Style.text(body, "More slow lines on the map: %d" % (slowed.size() - SLOW_ROWS), "small")


## The renewal works on the motorways that ran in the season, the largest first (class C: shown, without any effect).
static func _works(economy, body: Control, data: Dictionary) -> void:
	var works: Array = data.get("works", [])
	if works.is_empty():
		return
	var title: Control = economy._line(body, Style.SPACE_2)
	Style.text(title, "Works on motorways: %d" % works.size(), "body")
	ClassMark.add(title, "motorway_works")
	Style.text(body, "Usual maintenance, paid by %s from its tolls. The contracts are simulated and change nothing in the game." % data["works_payer"], "small", true)
	var head: Control = economy._line(body)
	economy._cell(head, "Largest works", 0, "small")
	economy._cell(head, "Contract", 140, "small", "Value of the contract in prices of 2024.")
	economy._cell(head, "Duration", 110, "small", "Days from the contract to the end of the works.")
	economy._cell(head, "Still to run", 110, "small")
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for w in works.slice(0, WORK_ROWS):
		var l: Dictionary = data["links"][w["link"]]
		var row: Control = economy._line(body)
		row.set_meta("work_line", l["id"])
		_link(economy, row, TransportMap.link_name(l), l["id"])
		economy._cell(row, "%.1f million EUR" % w["value_meur"], 140, "small")
		economy._cell(row, _days(w["days"]), 110, "small")
		economy._cell(row, "finished" if w["days_left"] <= 0.0 else _days(w["days_left"]), 110, "small")
		Style.rule(body, Style.HAIRLINE, Style.RULE)


static func _days(days: float) -> String:
	var n := int(ceil(days))
	return "%d day%s" % [n, "" if n == 1 else "s"]


## A name that leads to its place on the map.
static func _link(economy, row: Control, text: String, id: String) -> void:
	if economy.transport == null:
		economy._cell(row, text, 0)
		return
	var b: Button = economy._button(row, text, _to_map.bind(economy, id), "LinkLikeButton")
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	b.custom_minimum_size = Vector2(80, 0)
	b.tooltip_text = "Click: show it on the map"


## The costliest closed line of the season, {} without one.
static func costliest(economy) -> Dictionary:
	var best := {}
	var most := -1.0
	for l in economy._read("transport").get("links", []):
		var cost := 0.0
		for c in l["closures"]:
			cost += c["meur"]
		if not l["closures"].is_empty() and cost > most:
			most = cost
			best = l
	return best


## Cell "Main cause" of an industry that lost most through closed lines: the costliest of them, which leads to the map.
static func cause_cell(economy, row: Control) -> void:
	var l := costliest(economy)
	if l.is_empty():
		economy._cell(row, economy.CAUSE_NAMES[CAUSE], 0, "small")
		return
	_link(economy, row, "Closed lines, above all: %s" % TransportMap.link_name(l), l["id"])
