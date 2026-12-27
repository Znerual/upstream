extends "res://scripts/economy_window_checks.gd"
## The cases of the flat-rate ticket (tickets.gd; docs/modules/economy.md, section 5e) in a game that begins in 2023 with the recorded ticket in
## force (economy_fixture.py and ticket_fixture.py, scenario `ticket-check`), run by ticket_checks.gd (design rules, English) and
## ticket_language_checks.gd (German): the tables of the tab "Travel this season" are filled and have units, travel gained and saved are always
## a range, the mark of a price without evidence comes and goes with the price, the preview of a price in the Law window, the page Why, a
## repeal, and that looking changes nothing.

const Tickets := preload("res://scripts/tickets.gd")
const Language := preload("res://scripts/language.gd")
const LAW := "national_ticket"
const CHEAP := 200.0
## Seasons that a law may take until it acts.
const PATIENCE := 12

var _range := RegEx.create_from_string("^-?[\\d.,]+ (to|bis) -?[\\d.,]+$")


func _with_model() -> void:
	var api = main.actions.api
	_check(api.economy_tickets_on(), "ticket: the model does not run (UPSTREAM_REGIONS, UPSTREAM_DATA)")
	_check(int(main.sim.current_year()) == 2023, "ticket: the campaign starts in %s" % main.sim.current_year())
	_check(api.economy_ticket_list().is_empty() and api.economy_ticket_preview(LAW, CHEAP).is_empty(), "ticket: figures before the first season")
	if not tree.failures.is_empty():
		return
	for i in 4:
		_season()
	var before := _campaign()
	_accessors(api)
	await _tab("recorded", false)
	await _fold_lines()
	await _why_page()
	await _law(api)
	await _several()
	_check(_campaign() == before, "ticket: a view changed the campaign")
	# The player sets a price below every Austrian ticket.
	_check(api.plan_policy(LAW, CHEAP, "") == "", "ticket: the law is refused")
	_until(func(t): return not t.is_empty() and t[0]["price"] == CHEAP, "the new price")
	var t: Dictionary = api.economy_ticket_list()[0]
	_check(t["own"] and t["beyond_evidence"] and t["passed"] == 2024 and t["since_year"] >= 2024, "ticket: a price of the player %s" % [t])
	await _tab("cheap", true)
	await _why_page()
	_check(api.plan_repeal(LAW) == "", "ticket: the repeal is refused")
	_until(func(l): return l.is_empty() or l[0]["price"] < 0.0, "the repeal")
	if not api.economy_ticket_list().is_empty():
		await _tab("repealed", false)
	_until(func(l): return l.is_empty(), "the last tickets")
	var body := await _open("none")
	_check(_says(body, Tickets.NONE) and body.find_child("ToLaw", true, false) != null, "ticket: nothing says that there is none")
	_check(_rows(body, "ticket_travel").is_empty(), "ticket: a row without a ticket")
	main.action_panels._close_window()


func _season() -> void:
	main._advance()
	main.hud.hide_summary()


func _until(done: Callable, what: String) -> void:
	for i in PATIENCE:
		if done.call(main.actions.api.economy_ticket_list()):
			return
		_season()
	_check(done.call(main.actions.api.economy_ticket_list()), "ticket: %s does not come" % what)


func _accessors(api) -> void:
	var season: Dictionary = api.economy_tickets()
	var list: Array = api.economy_ticket_list()
	_check(list.size() == 1, "ticket: %d tickets" % list.size())
	var t: Dictionary = list[0]
	_check(season.keys().all(func(k): return str(t[k]) == str(season[k])), "ticket: the list differs from economy_tickets")
	_check(t["id"] == LAW and t["price"] > 800.0 and t["holders_k"] > 10.0 and not t["own"] and t["passed"] == 2021, "ticket: the recorded one %s" % [t])
	for key in ["rail_gained", "car_avoided", "rail_percent", "car_percent"]:
		_check(t[key]["low"] == 0.0 and t[key]["high"] > 0.0, "ticket: the range %s %s" % [key, t[key]])
	_check(t["rail_percent"]["high"] < 40.0, "ticket: the upper end %s" % t["rail_percent"]["high"])
	# The fullest trains agree with the numbers of the season.
	var lines: Array = api.economy_ticket_lines()
	_check(lines.filter(func(l): return l["crowded"]).size() == t["crowded"] and lines.filter(func(l): return l["taken"] > 1.0).size() == t["full"], "ticket: crowded lines")
	_check(t["crowded"] > 0, "ticket: the fixture has no crowded train")
	for i in range(1, lines.size()):
		_check(lines[i - 1]["taken"] >= lines[i]["taken"], "ticket: the order of the lines")
	_check(api.economy_ticket_preview("tariff", 1.0).is_empty(), "ticket: a preview of another law")


func _open(state: String) -> Control:
	main.economy.tab = "travel"
	main.action_panels.open_window("economy")
	await _walk(main, "ticket, " + state)
	return main.action_panels._window_body


## The tables of the tab: a value in every cell, a unit over every column, ranges, and the mark.
func _tab(state: String, marked: bool) -> void:
	var body := await _open(state)
	_check(body.find_child("TicketPart", true, false) != null, state + ": no part on the tickets")
	var travel := _rows(body, "ticket_travel")
	var money := _rows(body, "ticket_money")
	var count: int = main.economy._read("tickets")["list"].size()
	_check(travel.size() == count and money.size() == count, "%s: %d and %d rows for %d tickets" % [state, travel.size(), money.size(), count])
	var gone := state == "repealed"
	for row in travel:
		var cells := _cells(row, Tickets.TRAVEL_COLUMNS.size())
		_check(cells.slice(3).all(func(c): return _range.search(c) != null), "%s: a single figure for the travel: %s" % [state, cells])
		_check(cells.all(func(c): return c != "" and (c != "-" or gone)), "%s: an empty cell: %s" % [state, cells])
		_check((row.find_child("TicketMark", true, false) != null) == marked, state + ": the mark")
	for row in money:
		var cells := _cells(row, Tickets.MONEY_COLUMNS.size())
		_check(cells.all(func(c): return c != "" and (c != "-" or gone)), "%s: an empty cell: %s" % [state, cells])
	var units := body.find_children("Units*", "HBoxContainer", true, false).filter(func(u): return u.has_meta("figures"))
	_check(units.any(func(u): return u.get_meta("figures") == Tickets.TRAVEL_COLUMNS.size()) and units.any(func(u): return u.get_meta("figures") == Tickets.MONEY_COLUMNS.size()), state + ": a column without a unit")
	_check((body.find_child("BeyondNote", true, false) != null) == marked, state + ": the sentence on the evidence")
	for text in [Tickets.EFFECT, Tickets.EVIDENCE, Tickets.MONEY]:
		_check(_says(body, text), state + ": what is not known: " + text)
	main.action_panels._close_window()


func _fold_lines() -> void:
	main.economy._open["fullest_trains"] = true
	var body := await _open("fullest trains")
	var rows := _rows(body, "ticket_line")
	_check(rows.size() == Tickets.LINES and _says(body, Tickets.FILLS), "ticket: %d of the fullest trains" % rows.size())
	var id: String = rows[0].get_meta("ticket_line")
	rows[0].find_children("*", "Button", true, false)[0].pressed.emit()
	_check(main.transport.enabled and main.transport.picked == id, "ticket: a line does not lead to the map")
	main.transport.read("closures")
	main.transport.set_enabled(false)
	main.economy._open["fullest_trains"] = false


func _why_page() -> void:
	_check(main.explain.has_cause("ticket"), "ticket: no page Why")
	main.explain.open("ticket")
	await _walk(main, "ticket, page Why")
	var spans: Array = main.explain._page.find_children("*", "Label", true, false).filter(func(l): return l.text.contains(" to ") and l.text.ends_with("million km"))
	_check(spans.size() == 2, "ticket: %d ranges on the page Why" % spans.size())
	main.explain.close()


## The preview in the Law window: at a price without evidence, at a usual one, and without a ticket.
func _law(api) -> void:
	await main.action_panels.show_law_transport()
	await _walk(main, "ticket, Law window")
	for eur in [CHEAP, 1000.0, 2510.0]:
		var slider := _slider()
		slider.value = eur
		_button("Preview effect").pressed.emit()
		await _walk(main, "ticket, preview at %.0f" % eur)
		var box: Control = main.action_panels._law_preview_box
		var grid := box.find_child("TicketPreview", true, false)
		_check(grid != null, "preview at %.0f: no table" % eur)
		if grid == null:
			continue
		var data: Dictionary = api.economy_ticket_preview(LAW, eur)
		var rows := Tickets.rows(data["now"], data["then"])
		_check(grid.get_child_count() == 4 * (rows.size() + 1) and rows.all(func(r): return r[1] != "" and r[2] != "" and r[3] != ""), "preview at %.0f: rows, units" % eur)
		for r in rows.filter(func(r): return r[0].contains("travel")):
			_check(_range.search(r[1]) != null and (_range.search(r[2]) != null) == (eur < 2510.0), "preview at %.0f: no range: %s" % [eur, r])
		_check((box.find_child("TicketMark", true, false) != null) == (eur == CHEAP), "preview at %.0f: the mark" % eur)
		if eur == CHEAP:
			_check(data["then"]["holders_k"] > data["now"]["holders_k"] and data["then"]["rail_gained"]["high"] > data["now"]["rail_gained"]["high"], "preview: a cheaper ticket")
		_check((data["then"]["holders_k"] == 0.0) == (eur == 2510.0), "preview: holders without a ticket")
	main.action_panels._close_window()


## Ten tickets keep the layout: the list grows by rows.
func _several() -> void:
	var real: Dictionary = main.economy._read("tickets")
	var list := []
	for i in 10:
		list.append(real["list"][0].merged({"id": "t%d" % i, "beyond_evidence": i == 3}, true))
	main.economy._cache["tickets"] = {"list": list}
	var body := await _open("ten tickets")
	_check(_rows(body, "ticket_travel").size() == 10 and body.find_children("TicketMark", "PanelContainer", true, false).size() == 1, "ticket: ten rows")
	main.action_panels._close_window()
	main.economy._cache["tickets"] = real


func _slider() -> HSlider:
	for s in main.action_panels._window_body.find_children("*", "HSlider", true, false):
		if s.max_value == 2510.0:
			return s
	return null


## The last button with this text: the section of the ticket is the last one.
func _button(text: String) -> Button:
	return main.action_panels._window_body.find_children("*", "Button", true, false).filter(func(b): return b.text == text)[-1]


func _rows(body: Control, meta: String) -> Array:
	return body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta(meta))


## The last `n` texts of a row.
func _cells(row: Control, n: int) -> Array:
	return row.get_children().filter(func(c): return c is Label).slice(-n).map(func(l): return l.text)


func _says(node: Node, text: String) -> bool:
	return node.find_children("*", "Label", true, false).any(func(l): return l.text.contains(Style.units(text)))
