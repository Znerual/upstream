extends "res://scripts/economy_window_checks.gd"
## The cases of the recorded tickets (ticket_history.gd; docs/modules/economy.md, section 5e) and of the tickets without the travel of persons
## (tickets.gd), the game as it is shipped (economy_fixture.py and ticket_fixture.py, scenario `ticket-history`), run by ticket_history_checks.gd (design rules, English)
## and ticket_history_language_checks.gd (German). It plays from 2021, before the national ticket, to 2027, after the last count: in every season
## no date lies after the date of the game and every figure has its source; the tab shows the last price and count, their marks, the
## details behind a click and the sentence that the game simulates no effect on travel; a ticket cannot be passed before its record; the holders
## and what they pay, a price of the player and its preview, without any figure about travel; and looking changes nothing.

const History := preload("res://scripts/ticket_history.gd")
const Language := preload("res://scripts/language.gd")
const Tickets := preload("res://scripts/tickets.gd")
const LAW := "national_ticket"
const CHEAP := 600.0
const START := 2021
## Date on which the player looks, with the tickets on sale and the least number of counted ones by then.
const LOOKS := {
	"summer 2021": ["2021-06-01", 1, 1],
	"winter 2022": ["2021-12-01", 6, 2],
	"spring 2025": ["2025-03-01", 10, 10],
	"spring 2027": ["2027-03-01", 10, 10],
}
const LONGEST := 40


func _with_model() -> void:
	var api = main.actions.api
	_check(int(main.sim.current_year()) == START, "history: the campaign starts in %s" % main.sim.current_year())
	_check(api.economy_tickets_on() and not api.economy_travel_on() and api.policies().any(func(p): return p["kind"] == "NationalTicket"), "history: no law on the national ticket")
	_check(api.plan_policy(LAW, CHEAP, "").contains("nobody has counted"), "holders: a ticket before its record")
	if not tree.failures.is_empty():
		return
	for look in LOOKS:
		for i in LONGEST:
			if main.sim.current_date() >= LOOKS[look][0]:
				break
			main._advance()
			main.hud.hide_summary()
			_clipped(api.economy_ticket_history())
		_check(main.sim.current_date() == LOOKS[look][0], "history: %s begins on %s" % [look, main.sim.current_date()])
		await _look(look, LOOKS[look])
	await _own_price(api)


## A price of the player: the preview, the table and the page Why hold holders and money, and nothing about travel.
func _own_price(api) -> void:
	var before := _campaign()
	var data: Dictionary = api.economy_ticket_preview(LAW, CHEAP)
	_check(data["then"]["holders_k"] > 1.2 * data["now"]["holders_k"] and data["now"]["revenue_meur"] > 0.0 and not data["then"].has("rail_gained"), "holders: the preview %s" % [data])
	await main.action_panels.show_law_transport()
	var box := VBoxContainer.new()
	main.action_panels._window_body.add_child(box)
	Tickets.preview(box, api, LAW, CHEAP, api.policy_level_text(LAW, CHEAP))
	await _walk(main, "holders, preview")
	var rows := Tickets.rows(data["now"], data["then"])
	var grid := box.find_child("TicketPreview", true, false)
	_check(grid != null and grid.get_child_count() == 4 * (rows.size() + 1) and rows.all(func(r): return not "" in r and not r[0].contains("travel")), "holders: the rows %s" % [rows])
	_check(_says(box, Tickets.HOLDERS_ONLY) and _says(box, Tickets.HOLDERS_TESTED), "holders, preview: what is not simulated")
	main.action_panels._close_window()
	_check(_campaign() == before, "holders: a view changed the campaign")
	_check(api.plan_policy(LAW, CHEAP, "") == "", "holders: the law is refused")
	for i in LONGEST:
		if not api.economy_ticket_list().is_empty() and api.economy_ticket_list()[0]["price"] == CHEAP:
			break
		main._advance()
		main.hud.hide_summary()
	var t: Dictionary = api.economy_ticket_list()[0]
	_check(t["price"] == CHEAP and t["own"] and t["basis"] == "response" and t["holders_k"] > t["recorded_k"] * 0.5, "holders: a price of the player %s" % [t])
	var body := await _open("a price of the player")
	_check(_rows(body, "ticket_travel").size() == api.economy_ticket_list().size() and _says(body, Tickets.HOLDERS_ONLY) and _says(body, Tickets.MONEY), "holders: the table")
	main.action_panels._close_window()
	main.explain.open("ticket")
	await _walk(main, "holders, page Why")
	_check(main.explain._page.find_children("*", "Label", true, false).all(func(l): return not l.text.contains("million km")), "holders: travel on the page Why")
	main.explain.close()


## Nothing from after the date of the game, and a source for every figure.
func _clipped(data: Dictionary) -> void:
	var today: String = main.sim.current_date()
	_check(data["date"] == today, "history: the record knows %s on %s" % [data["date"], today])
	for t in data["tickets"]:
		for p in t["prices"]:
			_check(p["since"] <= today and p["source"] != "" and p["nominal"] > 0.0 and p["real"] > 0.0, "history, %s: a price %s" % [today, p])
		for c in t["counts"]:
			_check(c["date"] <= today and c["source"] != "" and c["holders_k"] > 0.0, "history, %s: a count %s" % [today, c])
	for x in data["expense"]:
		_check("%d-12-31" % x["year"] < today and x["source"] != "", "history, %s: an expense %s" % [today, x])


func _look(look: String, wanted: Array) -> void:
	var economy = main.economy
	var before := _campaign()
	var data: Dictionary = economy._read("ticket_history")
	_check("travel" in economy.tabs(), look + ": no tab")
	var body := await _open(look)
	_check(_says(body, History.NO_EFFECT) and body.find_child("TicketPart", true, false) != null, look + ": what the game does not simulate")
	for quote in [History.TRAVEL_RANGE, History.PAYMENTS, History.TWO_SOURCES]:
		_check(_says(body, quote) == (wanted[0] > "2026"), "%s: the quoted figures: %s" % [look, quote])
	_check(body.find_child("ClassMark", true, false) != null, look + ": no mark of the record")
	_check(_says(body, "There is no national ticket up to now.") == (wanted[0] < "2021-10-26"), look + ": the national ticket")
	var rows := _rows(body, "ticket_history")
	_check(rows.size() == wanted[1] and data["tickets"].filter(func(t): return not t["counts"].is_empty()).size() >= wanted[2], "%s: %d tickets" % [look, rows.size()])
	_check((body.find_child("TicketExpense", true, false) != null) == (wanted[0] >= "2025"), look + ": the expense of 2024")
	_check(_says(body, "The record of the prices ends in 2026.") == (wanted[0] >= "2027"), look + ": the end of the prices")
	for i in rows.size():
		var last: String = rows[i].get_child(rows[i].get_child_count() - 1).text
		_check(data["tickets"][i]["last_count"] == (wanted[0] >= "2027") and last.contains(History.LAST_COUNT) == (wanted[0] >= "2027"), "%s: no later count: %s" % [look, last])
		_check(last.contains(History.NO_COUNT) == data["tickets"][i]["counts"].is_empty(), "%s: no count: %s" % [look, last])
	# Every mark in sight is explained; Styria has its doubtful counts only until the end of 2023.
	for mark in History.MARKS:
		var seen: bool = rows.any(func(r): return r.get_child(r.get_child_count() - 1).text.contains(History.MARKS[mark][0]))
		_check(_says(body, History.MARKS[mark][1]) == seen, "%s: the note on %s" % [look, mark])
	# The details of a ticket: every price and count with its source.
	for k in rows.size():
		var t: Dictionary = data["tickets"][k]
		_rows(main.action_panels._window_body, "ticket_history")[k].get_child(0).pressed.emit()
		await _walk(main, "history, %s, ticket %d" % [look, t["area"]])
		body = main.action_panels._window_body
		var prices := _rows(body, "ticket_price")
		var counts := _rows(body, "ticket_count")
		_check(prices.size() == t["prices"].size() and counts.size() == t["counts"].size(), "%s: the details of ticket %d" % [look, t["area"]])
		for row in prices + counts:
			var source: String = row.get_child(row.get_child_count() - 1).text
			_check((t["prices"] + t["counts"]).any(func(f): return f["source"] == source), "%s: a figure without its source as cited: %s" % [look, source])
		_rows(body, "ticket_history")[k].get_child(0).pressed.emit()
		await _walk(main, "history, " + look)
		_check(_rows(main.action_panels._window_body, "ticket_price").is_empty(), look + ": the details do not close")
	main.action_panels._close_window()
	_check(main.explain.has_cause("ticket_history") and main.explain.has_cause("ticket") == (wanted[0] > "2021-12-01"), look + ": the page Why")
	main.explain.open("ticket_history")
	await _walk(main, "history, page Why")
	main.explain.close()
	_check(_campaign() == before, look + ": a view changed the campaign")


func _open(look: String) -> Control:
	main.economy.tab = "travel"
	main.action_panels.open_window("economy")
	await _walk(main, "history, " + look)
	return main.action_panels._window_body


func _rows(body: Control, meta: String) -> Array:
	return body.find_children("*", "HBoxContainer", true, false).filter(func(r): return r.has_meta(meta))


## The text is a part of a label, as when several notes stand in one paragraph.
func _says(node: Node, text: String) -> bool:
	return node.find_children("*", "Label", true, false).any(func(l): return l.text.contains(text) or l.text.contains(Language.text(text)))
