extends "res://scripts/economy_window_checks.gd"
## The cases of the flat-rate ticket (tickets.gd; docs/modules/economy.md, section 5e) in a game that begins in 2023 with the recorded ticket in
## force (economy_fixture.py and ticket_fixture.py, scenario `ticket-check`), run by ticket_checks.gd (design rules, English) and
## ticket_language_checks.gd (German): the tables of the tab "Travel this season" are filled and have units, travel gained and saved are always
## a range, the mark of a price without evidence comes and goes with the price, the preview of a price in the Law window, the page Why, a
## repeal, and that looking changes nothing. With UPSTREAM_STATE_TICKETS=on the game also runs the tickets of the nine states, and `_with_states`
## looks at their rows, their preview beside that of the economy, their evidence and the old pass after a repeal.

const Tickets := preload("res://scripts/tickets.gd")
const Language := preload("res://scripts/language.gd")
const LAW := "national_ticket"
const WorkPreview := preload("res://scripts/work_preview.gd")
const VIENNA := "state_ticket_vienna"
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
	var states := OS.get_environment("UPSTREAM_STATE_TICKETS") == "on"
	_check(api.economy_state_tickets_on() == states, "ticket: the switch of the states")
	if states:
		await _with_states(api)
		return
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
	_check(t["basis"] == "response", "ticket: the holders at a price of the player come from %s" % t["basis"])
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
	_check(t["basis"] == "record", "ticket: the recorded ticket comes from %s" % t["basis"])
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
	_check(body.find_child("StateTicketPart", true, false) == null, state + ": tickets of the states without their switch")
	_check(travel.size() == count and money.size() == count, "%s: %d and %d rows for %d tickets" % [state, travel.size(), money.size(), count])
	var gone := state == "repealed"
	for row in travel:
		var cells := _cells(row, Tickets.TRAVEL_COLUMNS.size())
		_check(cells.slice(4).all(func(c): return _range.search(c) != null), "%s: a single figure for the travel: %s" % [state, cells])
		_check(cells.all(func(c): return c != "" and (c != "-" or gone)), "%s: an empty cell: %s" % [state, cells])
		_check((row.find_child("TicketMark", true, false) != null) == marked, state + ": the mark")
	for row in money:
		var cells := _cells(row, Tickets.MONEY_COLUMNS.size())
		_check(cells.all(func(c): return c != "" and (c != "-" or gone)), "%s: an empty cell: %s" % [state, cells])
	var units := body.find_children("Units*", "HBoxContainer", true, false).filter(func(u): return u.has_meta("figures"))
	_check(units.any(func(u): return u.get_meta("figures") == Tickets.TRAVEL_COLUMNS.filter(func(c): return c[2] != "").size()) and units.any(func(u): return u.get_meta("figures") == Tickets.MONEY_COLUMNS.size()), state + ": a column without a unit")
	_check((body.find_child("BeyondNote", true, false) != null) == marked, state + ": the sentence on the evidence")
	for text in [Tickets.EFFECT, Tickets.EVIDENCE, Tickets.HOLDERS, Tickets.MONEY]:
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
		await _preview("National ticket", eur)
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


## Moves the slider of a law and asks for its preview: the table of the ticket and under it that of the economy, both right below the button.
func _preview(law: String, eur: float) -> void:
	var nodes: Array = main.action_panels._window_body.find_children("*", "Control", true, false)
	var at := -1
	for i in nodes.size():
		if nodes[i] is Label and nodes[i].text == law:
			at = i
			break
	_check(at >= 0, "preview: no law " + law)
	if at < 0:
		return
	var after := nodes.slice(at)
	after.filter(func(n): return n is HSlider)[0].value = eur
	var button: Button = after.filter(func(n): return n is Button and n.text == "Preview effect")[0]
	button.pressed.emit()
	var box: Control = main.action_panels._law_preview_box
	_check(box.get_index() == button.get_parent().get_index() + 1, "preview of %s: not under its button" % law)
	var economy: Array = box.get_children().filter(func(n): return n is WorkPreview)
	_check(economy.size() == 1, "preview of %s: %d tables of the economy" % [law, economy.size()])
	for i in 100000:
		if economy.is_empty() or not economy[0].running():
			break
		await main.get_tree().process_frame
	_check(economy[0]._status.text.contains("law were in force"), "preview of %s, the economy: %s" % [law, economy[0]._status.text])
	await _walk(main, "ticket, preview of %s at %.0f" % [law, eur])


# ---------------------------------------------------------------------------------------------
# The tickets of the states
# ---------------------------------------------------------------------------------------------

func _with_states(api) -> void:
	var before := _campaign()
	var list: Array = api.economy_ticket_list()
	_check(list.size() == 10 and list[0]["id"] == LAW and list.slice(1).all(func(t): return t.has("state")), "states: %d tickets" % list.size())
	for t in list.slice(1):
		_check(t["price"] > 200.0 and not t["own"] and not t["beyond_evidence"] and t["passed"] >= 2012 and t["passed"] <= 2022 and t["national_k"] > 0.0, "states: the recorded one %s" % [t])
	var vienna: Dictionary = _vienna(list)
	_check(vienna["passed"] == 2012 and vienna["holders_k"] > 300.0 and vienna["public_gained"]["high"] > 0.0 and vienna["public_gained"]["low"] == 0.0, "states: Vienna %s" % [vienna])
	await _state_tab("states, recorded", [])
	_check(main.explain.has_cause("state_tickets"), "states: no page Why")
	main.explain.open("state_tickets")
	await _walk(main, "states, page Why")
	main.explain.close()
	await main.action_panels.show_law_transport()
	for eur in [CHEAP, 400.0, 2510.0]:
		await _preview("State ticket: Vienna", eur)
		var data: Dictionary = api.economy_ticket_preview(VIENNA, eur)
		var box: Control = main.action_panels._law_preview_box
		var grid := box.find_child("TicketPreview", true, false)
		var rows := Tickets.rows(data["now"], data["then"])
		_check(grid != null and grid.get_child_count() == 4 * (rows.size() + 1) and rows.all(func(r): return r[1] != "" and r[2] != "" and r[3] != ""), "states, preview at %.0f: rows, units" % eur)
		for r in rows.filter(func(r): return r[0].contains("in the state")):
			_check(_range.search(r[1]) != null and (_range.search(r[2]) != null or eur == 2510.0), "states, preview at %.0f: no range: %s" % [eur, r])
		_check((box.find_child("TicketMark", true, false) != null) == (eur == CHEAP), "states, preview at %.0f: the mark" % eur)
		_check(_says(box, Tickets.STATE_EFFECT) and _says(box, Tickets.STATE_EVIDENCE), "states, preview: the evidence")
		_check(eur != 2510.0 or rows[0][2].contains("old pass"), "states, preview: the old pass comes back: %s" % [rows[0]])
	# A cheaper national ticket takes holders from the states: nobody has both.
	await _preview("National ticket", CHEAP)
	var both: Dictionary = api.economy_ticket_preview(LAW, CHEAP)
	_check(both["then"]["states_k"] < both["now"]["states_k"], "states: a cheaper national ticket")
	main.action_panels._close_window()
	_check(_campaign() == before, "states: a view changed the campaign")
	_check(api.plan_policy(VIENNA, CHEAP, "") == "", "states: the law is refused")
	_until(func(l): return _vienna(l)["price"] == CHEAP, "the new price of Vienna")
	vienna = _vienna(api.economy_ticket_list())
	_check(vienna["own"] and vienna["beyond_evidence"] and vienna["passed"] == 2024, "states: a price of the player %s" % [vienna])
	await _state_tab("states, cheap", [VIENNA])
	_check(api.plan_repeal(VIENNA) == "", "states: the repeal is refused")
	_until(func(l): return _vienna(l).get("price", 0.0) < 0.0, "the repeal in Vienna")
	var body := await _state_tab("states, repealed", [])
	_check(_says(body, "the old yearly pass is sold again"), "states: nothing says that the old pass is back")
	main.action_panels._close_window()


func _vienna(list: Array) -> Dictionary:
	var found := list.filter(func(t): return t["id"] == VIENNA)
	return found[0] if not found.is_empty() else {}


## The tables of the states with their money open; `marked`: laws with the mark.
func _state_tab(state: String, marked: Array) -> Control:
	main.economy._open["state_ticket_money"] = true
	var body := await _open(state)
	_check(body.find_child("StateTicketPart", true, false) != null, state + ": no part on the states")
	var list: Array = main.economy._read("tickets")["list"].filter(func(t): return t.has("state"))
	for kind in ["ticket_travel", "ticket_money"]:
		var rows := _rows(body, kind).filter(func(r): return r.get_meta(kind) != LAW)
		_check(rows.size() == list.size() and rows.size() == 9, "%s: %d rows" % [state, rows.size()])
		for row in rows:
			var cells := _cells(row, Tickets.STATE_COLUMNS.size() if kind == "ticket_travel" else Tickets.STATE_MONEY_COLUMNS.size())
			_check(not "" in cells, "%s: an empty cell: %s" % [state, cells])
			if kind == "ticket_travel":
				_check(cells.slice(4).all(func(c): return _range.search(c) != null), "%s: a single figure for the travel: %s" % [state, cells])
				_check((row.find_child("TicketMark", true, false) != null) == (row.get_meta(kind) in marked), state + ": the mark")
	var units := body.find_children("Units*", "HBoxContainer", true, false).filter(func(u): return u.has_meta("figures"))
	_check(units.any(func(u): return u.get_meta("figures") == Tickets.STATE_MONEY_COLUMNS.size()), state + ": a column without a unit")
	for text in [Tickets.STATE_SCOPE, Tickets.HOLDERS, Tickets.STATE_EFFECT, Tickets.STATE_EVIDENCE, Tickets.MONEY]:
		_check(_says(body, text), state + ": what is not known: " + text)
	return body


## Ten tickets keep the layout: the list grows by rows. One of them has a range instead of a count.
func _several() -> void:
	var real: Dictionary = main.economy._read("tickets")
	var list := []
	for i in 10:
		list.append(real["list"][0].merged({"id": "t%d" % i, "beyond_evidence": i == 3}, true))
	# One that was never counted, and its preview: every figure that rests on the holders is a range.
	var never := {"basis": "range", "holders_range": {"low": 90.0, "high": 360.0}}
	list[5].merge(never, true)
	main.economy._cache["tickets"] = {"list": list}
	var body := await _open("ten tickets")
	_check(_rows(body, "ticket_travel").size() == 10 and body.find_children("TicketMark", "PanelContainer", true, false).size() == 1, "ticket: ten rows")
	var known := _rows(body, "ticket_travel").map(func(r): return _cells(r, Tickets.TRAVEL_COLUMNS.size())[3])
	_check(known[5] != known[4] and known.count(known[5]) == 1, "ticket: the range is not named: %s" % [known])
	var now: Dictionary = main.actions.api.economy_ticket_preview(LAW, 1000.0)["now"]
	var rows := Tickets.rows(now, now.merged({"spread": {"low": 0.5, "high": 2.0}}, true))
	for r in rows.filter(func(r): return r[0].begins_with("Holders") or r[0] == "Paid by holders" or r[0].contains("travel")):
		_check(_range.search(r[2]) != null, "ticket: a single figure without a count: %s" % [r])
	main.action_panels._close_window()
	main.economy._cache["tickets"] = real


func _rows(body: Control, meta: String) -> Array:
	return body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta(meta))


## The last `n` texts of a row.
func _cells(row: Control, n: int) -> Array:
	return row.get_children().filter(func(c): return c is Label).slice(-n).map(func(l): return l.text)


func _says(node: Node, text: String) -> bool:
	return node.find_children("*", "Label", true, false).any(func(l): return l.text.contains(Style.units(text)))
