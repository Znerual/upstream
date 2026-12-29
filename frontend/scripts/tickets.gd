extends RefCounted
## The flat-rate tickets of public transport: a part of the tab "Travel this season" of the Economy window (travel.gd) and the preview of
## a price in the Law window (action_panels.gd); docs/modules/economy.md, section 5e. Only in a game that runs the model of the tickets.
## It reads `UpstreamActions.economy_ticket_list` and its neighbours (sim/upstream-godot/src/ticket_api.rs) and changes nothing.
##
## The tables have one row for each ticket of the list, so another ticket needs no new layout. The tickets of the states have tables of their own,
## because their travel is that of railway, buses and trams inside the state, and the evidence is another one. The record does not prove an effect on
## travel: travel gained and saved always stand as "low to high" (`span`), never as one figure.
## The holders say where they come from (`BASIS`): a count, the last count, a count moved by the simulation, or a range. The outlook of a ticket
## that nobody ever counted gives every figure as a range, so the draw of the campaign shows only after the law.

const Style := preload("res://scripts/style.gd")
const TransportMap := preload("res://scripts/transport_map.gd")
const TravelMap := preload("res://scripts/travel_map.gd")

const SEASONS := ["winter", "spring", "summer", "autumn"]
const LINES := 5
const NONE := "No flat-rate ticket is in force. You can pass one in the Law window, under Public transport."
const RECORDED := "%s: in force since %s, as in the record. Its price follows the record until you change it."
const OWN := "%s: you decided on this price in %d. It holds since %s."
const REPEALED := "%s: repealed. The last tickets run out within a year."
const EFFECT := "The record does not prove that the tickets change how people travel. Travel gained and saved are therefore ranges."
const NO_NATIONAL := "The national ticket is not in force."
const STATE_OWN := "%s, price decided by you in %d, holds since %s."
const STATE_REPEALED := "%s, repealed by you: the last tickets run out within a year."
const STATE_OLD := "%s, repealed by you: the old yearly pass is sold again for %s EUR."
const STATE_SCOPE := "A ticket of a state is valid only inside it. Who has the national ticket needs no other, so nobody counts twice. Travel gained and saved stand against the old yearly pass, or no pass where there was none."
const STATE_EFFECT := "The record does not prove that these tickets make people travel more: after the price cut of 2012 Vienna had 1.4 % more passengers than other causes explain, but anything from 2.4 % less to 5.6 % more fits the record."
const STATE_BEYOND := "Below %.0f EUR a year, in prices of 2020, no ticket of a state was ever sold. These figures lie outside all evidence from Austria: read the direction, not the amount."
const STATE_EVIDENCE := "How the simulation reacts to a price below the record follows eight cities and states where a price was cut. The range from half to twice had one test on new figures, the free ticket for pupils in Berlin in 2019: the count was twice the prediction, just outside the range. One case is too few for a verdict. These tickets are an optional part of the simulation."
const MONEY := "This money is only reported: no purse of the game pays or receives it. So a ticket does not change anybody's approval either."
const EVIDENCE := "After the price rises of 2025 and 2026 the number of holders at full price fell by 9.0 %, close enough to the predicted 10.4 % to pass the test."
const HOLDERS := "Holders are counted ones up to the last count. The simulation gives only what your own price or date changes. For a ticket that comes before its record there is no count: the simulation gives a range from half to twice its figure, and chance decides where in it the number falls."
## A game without the travel of persons (`travel` false): the holders and what they pay, and why there is no more.
const HOLDERS_ONLY := "The game does not simulate how much more the holders travel, nor the fares that railways and buses lose. When buses became free, towns gained anything from a few percent to twice as many passengers, and no rule for the difference passed a test."
const HOLDERS_TESTED := "If you change a price, the simulation moves the last count. The rule was tested on four passes that it had never seen, in Lisbon, Porto, Reutlingen and Budapest, and passed. No national ticket was among them."
const HOLDERS_PREVIEW := "Both columns show the third year from now for a law that acts at once, with the people of today."
const HOLDERS_COLUMNS := [
	["Price", 78, "EUR a year, prices of 2020", "The full price without the inflation since 2020, so that prices of different years can be compared. Young people and seniors pay three quarters of it."],
	["Passed", 58, "year", ""],
	["Holders", 74, "thousand people", ""],
	["Known from", 92, "", "Whether the holders were counted or come from the simulation."],
	["Paid by holders", 104, "million EUR a season", "Without tax, at the prices of 2020."],
]
## By `basis` of a ticket: word in the table and explanation.
const BASIS := {
	"record": ["a count", "The holders were counted. Between two counts the number follows a straight line."],
	"after": ["last count", "After the last count. Only recorded changes of the price move the number."],
	"response": ["adjusted count", "A price or date of yours, for this ticket or the national one, differs from the record. The simulation moves the count."],
	"range": ["a range", "No ticket was counted at this time. The number was drawn between half and twice the figure of the simulation."],
}
const AT_RECORD := "With the recorded price and date: %s thousand."
const IN_RANGE := "The range: %s thousand."
const PREVIEW_RANGE := "This ticket would come before its record. How many people buy it is known only within a factor of two, so every figure of the ticket is a range."
const MARK := "OUTSIDE EVIDENCE"
const BEYOND := "Below %.0f EUR a year, in prices of 2020, the national ticket was never sold. These figures lie outside all evidence from Austria: read the direction, not the amount."
const CROWDED := "Railway lines with more than 60 %% of their seats taken: %d. With every seat taken: %d."
const FILLS := "A cheaper ticket fills the trains when no more of them run. How many travellers of a single line came with the ticket is not known. The figures are those of a mean day, not of the rush hour. Above 100 % people stand, or the trains there have more seats than the estimate of 350."
const PREVIEW_BASIS := "Both columns show the third year from now for a law that acts at once, with the people, incomes and trains of today. They rest on the same unknown effect on travel: compare low with low and high with high."
## Tables: head, width, unit, tooltip.
const TRAVEL_COLUMNS := [
	["Price", 78, "EUR a year, prices of 2020", "The full price without the inflation since 2020, so that prices of different years can be compared. Young people and seniors pay three quarters of it."],
	["Passed", 58, "year", ""],
	["Holders", 74, "thousand people", ""],
	["Known from", 92, "", "Whether the holders were counted or come from the simulation."],
	["Railway travel gained", 104, "million km a season", "One person who travels one km counts as one km."],
	["Car travel saved", 104, "million km a season", "One person who travels one km counts as one km."],
]
const MONEY_COLUMNS := [
	["Paid by holders", 104, "million EUR a season", "Without tax, at the prices of 2020."],
	["Fares lost", 104, "million EUR a season", "Fares for the journeys that the holders would have made without the ticket too."],
	["Compensation", 104, "million EUR a season", "What railways and buses would get for all journeys of the holders."],
	["Cost of sales", 104, "million EUR a season", "Selling and running the tickets."],
]
## The states: the gain is that of all public transport, and the model has no cost of sales for them.
const STATE_COLUMNS := [
	["Price", 78, "EUR a year, prices of 2020", "The full price without the inflation since 2020, so that prices of different years can be compared. Young people and seniors pay three quarters of it."],
	["Passed", 58, "year", ""],
	["Holders", 74, "thousand people", ""],
	["Known from", 92, "", "Whether the holders were counted or come from the simulation."],
	["Public transport gained", 104, "million km a season", "Railway, buses and trams inside the state. One person who travels one km counts as one km."],
	["Car travel saved", 104, "million km a season", "One person who travels one km counts as one km."],
]
const STATE_MONEY_COLUMNS := [
	["Paid by holders", 104, "million EUR a season", "Without tax, at the prices of 2020."],
	["Fares lost", 104, "million EUR a season", "Fares for the journeys that the additional holders would have made without the ticket too."],
	["Compensation", 104, "million EUR a season", "What railways and buses would get for all journeys of the holders."],
]


## The part of the tab; nothing in a game without the model of the tickets.
static func fill(economy, body: Control) -> void:
	if not economy.api.economy_tickets_on():
		return
	var list: Array = economy._read("tickets")["list"]
	Style.gap(body, Style.SPACE_2)
	var title: Control = economy._line(body)
	title.name = "TicketPart"
	Style.text(title, "Flat-rate tickets", "title").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	economy._why(title, "ticket")
	if list.is_empty():
		Style.text(body, NONE, "body", true)
		_law_link(economy, body)
		return
	var national := list.filter(func(t): return not t.has("state"))
	var states := list.filter(func(t): return t.has("state"))
	if not list[0]["travel"]:
		_holders_only(economy, body, national, states)
		return
	if national.is_empty():
		Style.text(body, NO_NATIONAL, "body", true)
	else:
		_table(economy, body, "travel", "Ticket", TRAVEL_COLUMNS, national, _travel_cells)
		_beyond(body, national)
		for t in national:
			Style.text(body, since(t), "small", true)
		Style.text(body, " ".join([HOLDERS, EVIDENCE, EFFECT]), "small", true)
		Style.gap(body, Style.SPACE_1)
		_table(economy, body, "money", "Money of the season", MONEY_COLUMNS, national, _money_cells)
		Style.text(body, MONEY, "small", true)
	if not states.is_empty():
		_states(economy, body, states)
	Style.gap(body, Style.SPACE_1)
	# The seats are those of all travellers, so the count belongs to no single ticket.
	var lines: Array = economy._read("ticket_lines")["lines"]
	Style.text(body, CROWDED % [lines.filter(func(l): return l["crowded"]).size(), lines.filter(func(l): return l["taken"] > 1.0).size()], "body", true)
	var box: Control = economy._fold(body, "fullest_trains", "The fullest trains")
	if box != null:
		_lines(economy, box)
	_law_link(economy, body)


## Both kinds of ticket in a game without the travel of persons: one table each, and what is not simulated.
static func _holders_only(economy, body: Control, national: Array, states: Array) -> void:
	if national.is_empty():
		Style.text(body, NO_NATIONAL, "body", true)
	else:
		_table(economy, body, "travel", "Ticket", HOLDERS_COLUMNS, national, _holders_cells)
		_beyond(body, national)
		for t in national:
			Style.text(body, since(t), "small", true)
	if not states.is_empty():
		Style.gap(body, Style.SPACE_1)
		var title: Control = economy._line(body)
		title.name = "StateTicketPart"
		Style.text(title, "Tickets of the states", "title").size_flags_horizontal = Control.SIZE_EXPAND_FILL
		economy._why(title, "state_tickets")
		_table(economy, body, "travel", "Ticket", HOLDERS_COLUMNS, states, _holders_cells)
		_beyond(body, states)
		for t in states:
			if t.get("own", false):
				Style.text(body, state_since(t), "small", true)
	Style.text(body, " ".join([HOLDERS_TESTED, HOLDERS_ONLY, MONEY]), "small", true)
	_law_link(economy, body)


static func _holders_cells(t: Dictionary) -> Array:
	var cells := _state_cells(t) if t.has("state") else _travel_cells(t)
	return cells.slice(0, 4) + [[_meur(t["revenue_meur"]), ""]]


## The tickets of the states: one row each. Only the changes of the player get a sentence, and the money is folded.
static func _states(economy, body: Control, list: Array) -> void:
	Style.gap(body, Style.SPACE_1)
	var title: Control = economy._line(body)
	title.name = "StateTicketPart"
	Style.text(title, "Tickets of the states", "title").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	economy._why(title, "state_tickets")
	_table(economy, body, "travel", "Ticket", STATE_COLUMNS, list, _state_cells)
	_beyond(body, list)
	for t in list:
		if t.get("own", false):
			Style.text(body, state_since(t), "small", true)
	Style.text(body, " ".join([STATE_SCOPE, STATE_EFFECT, STATE_EVIDENCE]), "small", true)
	var box: Control = economy._fold(body, "state_ticket_money", "Money of the state tickets")
	if box != null:
		_table(economy, box, "money", "Money of the season", STATE_MONEY_COLUMNS, list, _state_money_cells)
		Style.text(box, MONEY, "small", true)


static func _beyond(body: Control, list: Array) -> void:
	for t in list:
		if t["beyond_evidence"]:
			Style.text(body, (STATE_BEYOND if t.has("state") else BEYOND) % t["evidence_from"], "body", true).name = "BeyondNote"
			return


static func _law_link(economy, body: Control) -> void:
	if economy.panels != null:
		economy._button(economy._line(body), "Change the price in the Law window", func():
			economy.panels._close_window()
			economy.panels.show_law_transport(), "LinkLikeButton").name = "ToLaw"


static func _table(economy, body: Control, kind: String, first: String, columns: Array, list: Array, cells: Callable) -> void:
	var head: Control = economy._line(body)
	economy._cell(head, first, 0, "small").size_flags_vertical = Control.SIZE_SHRINK_END
	var units := [["", 0.0]]
	for c in columns:
		var l: Label = economy._cell(head, c[0], c[1], "small", c[3])
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.size_flags_vertical = Control.SIZE_SHRINK_END
		units.append([c[2], c[1]])
	economy._units(body, units)
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for t in list:
		var row: Control = economy._line(body)
		row.set_meta("ticket_" + kind, t["id"])
		economy._cell(row, t["name"], 0)
		if kind == "travel" and t["beyond_evidence"]:
			_mark(row)
		var texts: Array = cells.call(t)
		for i in columns.size():
			economy._cell(row, texts[i][0], columns[i][1], "data", texts[i][1])
		Style.rule(body, Style.HAIRLINE, Style.RULE)


static func _travel_cells(t: Dictionary) -> Array:
	return [
		[price(t["price"]), ""],
		[str(t["passed"]) if t.has("passed") else "-", ""],
		[thousand(t["holders_k"] + t["reduced_k"]), "%s thousand at the full price, %s thousand at the reduced price." % [thousand(t["holders_k"]), thousand(t["reduced_k"])]],
		_basis(t),
	] + ([] if not t["travel"] else [
		[span(t["rail_gained"], 1000.0), "%s %% of the railway travel without the ticket" % span(t["rail_percent"])],
		[span(t["car_avoided"], 1000.0), "%s %% of the car travel without the ticket" % span(t["car_percent"])],
	])


static func _state_cells(t: Dictionary) -> Array:
	var old: bool = t["price"] < 0.0
	return [
		[price(t["before"] if old else t["price"]), "Price of the old yearly pass" if old and t["before"] >= 0.0 else ""],
		[str(t["passed"]) if t.has("passed") else "-", when(t) if t.has("since_year") else ""],
		[thousand(t["holders_k"]), "%s thousand more people in the state have the national ticket." % thousand(t["national_k"]) if t["national_k"] >= 0.05 else ""],
		_basis(t),
	] + ([] if not t["travel"] else [
		[span(t["public_gained"], 1000.0), ""],
		[span(t["car_avoided"], 1000.0), ""],
	])


## Where the holders come from, with the count or the range to compare in the tooltip.
static func _basis(t: Dictionary) -> Array:
	var words: Array = BASIS[t["basis"]]
	var more := ""
	if t.has("holders_range"):
		more = " " + IN_RANGE % span(t["holders_range"])
	elif t["basis"] == "response" and t["recorded_k"] > 0.0:
		more = " " + AT_RECORD % thousand(t["recorded_k"])
	return [words[0], words[1] + more]


static func _state_money_cells(t: Dictionary) -> Array:
	return ["revenue_meur", "lost_fares_meur", "compensation_meur"].map(func(k): return [_meur(t[k]), ""])


static func _money_cells(t: Dictionary) -> Array:
	return ["revenue_meur", "lost_fares_meur", "compensation_meur", "sales_meur"].map(func(k): return [_meur(t[k]), ""])


## The mark of a price below every Austrian ticket: what is uncertain is no alarm, so it is ink and not an alert colour.
static func _mark(parent: Control) -> void:
	var box := PanelContainer.new()
	box.name = "TicketMark"
	var look := Style.ink_box(Color.TRANSPARENT, Style.INK_2, 1.0, Style.InkBox.Edge.ALL, 3)
	look.content_margin_left = 6
	look.content_margin_right = 6
	box.add_theme_stylebox_override("panel", look)
	box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	parent.add_child(box)
	Style.text(box, MARK, "kicker")


## Since when a ticket stands as it is.
static func since(t: Dictionary) -> String:
	var name: String = t["name"]
	if t["price"] < 0.0:
		return REPEALED % name
	if not t.has("since_year"):
		return name
	return OWN % [name, t["passed"], when(t)] if t["own"] else RECORDED % [name, when(t)]


static func state_since(t: Dictionary) -> String:
	if t["price"] >= 0.0:
		return STATE_OWN % [t["name"], t["passed"], when(t)]
	return STATE_OLD % [t["name"], price(t["before"])] if t["before"] >= 0.0 else STATE_REPEALED % t["name"]


## The season from which a ticket acts. A winter counts to the year of its January.
static func when(t: Dictionary) -> String:
	var season: int = t["since_season"]
	return "%s %d/%02d" % [SEASONS[0], t["since_year"] - 1, t["since_year"] % 100] if season == 0 else "%s %d" % [SEASONS[season], t["since_year"]]


static func price(eur: float) -> String:
	return "-" if eur < 0.0 else Style.grouped(eur)


static func thousand(k: float) -> String:
	return "-" if k < 0.05 else "%.1f" % k if k < 10.0 else Style.grouped(k)


static func _meur(v: float) -> String:
	return "-" if v < 0.05 else "%.1f" % v if v < 10.0 else Style.grouped(v)


## "0 to 550": both ends with two digits, never one figure.
static func span(ends: Dictionary, scale := 1.0) -> String:
	return "%s to %s" % [_two_digits(scale * ends["low"]), _two_digits(scale * ends["high"])]


## A figure of a ticket without a record at both ends of its range.
static func _ends(d: Dictionary, key: String) -> String:
	return span({"low": d[key] * d["spread"]["low"], "high": d[key] * d["spread"]["high"]})


static func _two_digits(v: float) -> String:
	if absf(v) < 0.05:
		return "0"
	if absf(v) < 10.0:
		return "%.1f" % v
	var step := pow(10.0, floorf(log(absf(v)) / log(10.0)) - 1.0)
	return Style.grouped(snappedf(v, step))


static func _lines(economy, body: Control) -> void:
	var list: Array = economy._read("ticket_lines")["lines"].slice(0, LINES)
	var head: Control = economy._line(body)
	economy._cell(head, "Railway line", 0, "small")
	economy._cell(head, "Persons a day", 130, "small")
	economy._cell(head, "Seats taken", 100, "small", "Of all trains of a mean day, with 350 seats each (an estimate).")
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for l in list:
		var row: Control = economy._line(body)
		row.set_meta("ticket_line", l["id"])
		var text: String = TransportMap.link_name(l.merged({"mode": "rail"}))
		if economy.transport == null or not economy.transport.available():
			economy._cell(row, text, 0)
		else:
			var b: Button = economy._button(row, text, _to_map.bind(economy, l["id"]), "LinkLikeButton")
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b.tooltip_text = "Click: show it on the map"
		if not l["counted"]:
			economy._cell(row, "without a count", 100, "caption", TravelMap.RULE_LINE)
		economy._cell(row, TravelMap.persons_text(l), 130, "data", TravelMap.NEW_LINE if l["new"] else "")
		# A new line has a range of persons, from half to twice the figure, and so of seats.
		var seats: float = 100.0 * l["taken"]
		economy._cell(row, "%.0f to %.0f %%" % [0.5 * seats, 2.0 * seats] if l["new"] else "%.0f %%" % seats, 100)
		Style.rule(body, Style.HAIRLINE, Style.RULE)
	Style.text(body, FILLS, "small", true)


static func _to_map(economy, id: String) -> void:
	economy.panels._close_window()
	economy.transport.show_travel(id)


# ---------------------------------------------------------------------------------------------
# The preview in the Law window
# ---------------------------------------------------------------------------------------------

## What the ticket `id` does at the price `eur` against the law as it is. `text`: the setting as a sentence.
static func preview(parent: Control, api, id: String, eur: float, text: String) -> void:
	# The units at the right end keep clear of the scroll bar.
	var margin := MarginContainer.new()
	margin.add_theme_constant_override("margin_right", Style.SPACE_4)
	margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(margin)
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 6)
	margin.add_child(body)
	var data: Dictionary = api.economy_ticket_preview(id, eur)
	if data.is_empty():
		Style.text(body, "The first figures come with the first season.", "body", true)
		return
	var now: Dictionary = data["now"]
	var then: Dictionary = data["then"]
	Style.text(body, "What it would do: %s" % text, "title", true)
	var grid := GridContainer.new()
	grid.name = "TicketPreview"
	grid.columns = 4
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	grid.add_theme_constant_override("v_separation", 3)
	body.add_child(grid)
	for head in ["In the third year", "Law as it is", "With the change", ""]:
		var l := Style.text(grid, head, "small")
		if head != "In the third year":
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	for r in rows(now, then):
		Style.text(grid, r[0], "label").size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for k in [1, 2]:
			var value := Style.text(grid, r[k], "data")
			value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			value.custom_minimum_size = Vector2(120, 0)
		Style.text(grid, r[3], "small")
	if then["beyond_evidence"]:
		var line := HBoxContainer.new()
		line.add_theme_constant_override("separation", Style.SPACE_2)
		body.add_child(line)
		_mark(line)
		Style.text(line, (STATE_BEYOND if now.has("national_k") else BEYOND) % data["evidence_from"], "body", true).size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if then.has("spread"):
		Style.text(body, PREVIEW_RANGE, "body", true).name = "RangeNote"
	if not now["travel"]:
		Style.text(body, " ".join([HOLDERS_TESTED, HOLDERS_ONLY, HOLDERS_PREVIEW, MONEY]), "small", true)
		return
	Style.text(body, " ".join([STATE_EFFECT, STATE_EVIDENCE, PREVIEW_BASIS, MONEY] if now.has("public_gained") else [EFFECT, PREVIEW_BASIS, MONEY]), "small", true)


## Rows of the preview: name, value now, value then, unit.
static func rows(now: Dictionary, then: Dictionary) -> Array:
	# The travel gained begins at zero, so the range of the holders moves its upper end only.
	var row := func(name: String, unit: String, of: Callable) -> Array:
		return [name, of.call(now), of.call(then), unit]
	var money := func(key: String) -> Callable:
		return func(d): return _ends(d, key) if d.has("spread") else _meur(d[key])
	# Without a ticket and its last holders there is nothing to gain; every other effect is a range.
	var effect := func(key: String, scale: float) -> Callable:
		return func(d): return "-" if d["price"] < 0.0 and d[key]["high"] <= 0.0 else span(d[key], scale * (d["spread"]["high"] if d.has("spread") else 1.0))
	var of_price := func(d: Dictionary) -> String:
		if d["price"] >= 0.0:
			return price(d["price"])
		return "%s, old pass" % price(d["before"]) if d["before"] >= 0.0 else "no ticket"
	var persons := func(key: String) -> Callable:
		return func(d): return thousand(d[key])
	# Holders of the ticket itself; those of another ticket are no part of its range.
	var holders := func(key: String) -> Callable:
		return func(d): return _ends(d, key) if d.has("spread") else thousand(d[key])
	var out := [row.call("Price", "EUR a year, prices of 2020", of_price)]
	if not now["travel"]:
		if now.has("national_k"):
			out.append(row.call("Holders", "thousand people", holders.call("holders_k")))
			out.append(row.call("National ticket instead", "thousand people", persons.call("national_k")))
		else:
			out.append(row.call("Holders at the full price", "thousand people", holders.call("holders_k")))
			out.append(row.call("Holders at the reduced price", "thousand people", holders.call("reduced_k")))
			if now.has("states_k"):
				out.append(row.call("Holders of the tickets of the states", "thousand people", persons.call("states_k")))
		out.append(row.call("Paid by holders", "million EUR a year", money.call("revenue_meur")))
		if now.has("sales_meur"):
			out.append(row.call("Cost of sales", "million EUR a year", money.call("sales_meur")))
		return out
	var crowded := [
		row.call("Trains with more than 60 % of the seats taken", "railway lines", func(d): return str(d["crowded"])),
		row.call("Trains with every seat taken", "railway lines", func(d): return str(d["full"])),
	]
	if now.has("public_gained"):
		return out + [
			row.call("Holders", "thousand people", holders.call("holders_k")),
			row.call("National ticket instead", "thousand people", persons.call("national_k")),
			row.call("Public transport gained in the state", "million km a year", effect.call("public_gained", 1000.0)),
			row.call("Car travel saved in the state", "million km a year", effect.call("car_avoided", 1000.0)),
			row.call("Paid by holders", "million EUR a year", money.call("revenue_meur")),
			row.call("Fares lost", "million EUR a year", money.call("lost_fares_meur")),
			row.call("Compensation", "million EUR a year", money.call("compensation_meur")),
		] + crowded
	out += [
		row.call("Holders at the full price", "thousand people", holders.call("holders_k")),
		row.call("Holders at the reduced price", "thousand people", holders.call("reduced_k")),
	]
	if now.has("states_k"):
		out.append(row.call("Holders of the tickets of the states", "thousand people", persons.call("states_k")))
	return out + [
		row.call("Railway travel gained", "million km a year", effect.call("rail_gained", 1000.0)),
		row.call("Railway travel gained, share", "% of it without the ticket", effect.call("rail_percent", 1.0)),
		row.call("Car travel saved", "million km a year", effect.call("car_avoided", 1000.0)),
		row.call("Car travel saved, share", "% of it without the ticket", effect.call("car_percent", 1.0)),
		row.call("Paid by holders", "million EUR a year", money.call("revenue_meur")),
		row.call("Fares lost", "million EUR a year", money.call("lost_fares_meur")),
		row.call("Compensation", "million EUR a year", money.call("compensation_meur")),
		row.call("Cost of sales", "million EUR a year", money.call("sales_meur")),
	] + crowded
