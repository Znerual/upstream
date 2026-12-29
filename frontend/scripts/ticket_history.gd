extends RefCounted
## "Tickets of the record": the flat-rate tickets of public transport as history, a part of the tab "Travel this season" of the Economy window
## (travel.gd) in a game that does not run the model of the tickets, which is the default (docs/modules/economy.md, section 5e). It reads
## `UpstreamActions.economy_ticket_history` (sim/upstream-godot/src/ticket_history_api.rs), which knows nothing from after the date of the game,
## and changes nothing: no law, no price to set, no effect on travel. A click on a ticket unfolds its prices by year and its counts, each with
## its source.

const Style := preload("res://scripts/style.gd")
const ClassMark := preload("res://scripts/class_mark.gd")

const TITLE := "Tickets of the record"
const NO_EFFECT := "The game does not simulate an effect of these tickets on travel, because the model for it failed its tests."
const NONE := "The record holds no flat-rate ticket up to now."
const NO_NATIONAL := "There is no national ticket up to now."
const NATIONAL := "National ticket"
const EXPENSE := "The national ticket cost %s million EUR in %d. Its holders paid %s million of it, the federal budget %s million. Source: %s."
## Quoted figures (docs/design/tickets.md, sections 3 and 5), shown from the year of the last of them on, so that the player reads nothing from the future.
const QUOTES_FROM := "2026"
const TRAVEL_RANGE := "In Austria the national ticket changed travel by railway by anything between 9 % less and 18 % more. The best estimates lie between 1 % less and 7 % more."
const PAYMENTS := "The federal budget paid 627 million EUR for flat-rate tickets in 2024 by its provisional accounts: 413 million for the national ticket and 214 million to the states for theirs. The sale of the national ticket brought in 260 million. The drafts of the budget hold 780 million for 2025 and 815 million for 2026. Source: Budgetdienst of the Austrian parliament."
const TWO_SOURCES := "The two sources do not agree on what the national ticket cost the federal budget in 2024: 182 million EUR after the Court of Audit, 153 million after the Budgetdienst (413 less 260). The reason was not checked."
const PRICES_END := "The record of the prices ends in %d."
const NO_COUNT := "no count yet"
const LAST_COUNT := "no later count"
## By mark of a figure: word in the table and explanation below it.
const MARKS := {
	"estimated": ["estimate", "Estimate: the source rounds, gives a mean or a least number, or the date is inferred."],
	"press": ["press", "Press: the figure is known from newspapers and broadcasters, not from an official source."],
	"mean": ["mean price", "Mean price: Upper Austria sells variants of its ticket at different prices. The price is their mean by the tickets sold."],
	"split": ["shared count", "Shared count: Burgenland and Lower Austria were counted together. The count is divided by their people."],
	"doubtful": ["doubtful", "Doubtful: the figures for Styria in 2021 and 2022 are tickets sold until then. The later ones can hardly be the same kind of count."],
}
## In the row of a ticket, which has a price and a count: the word for the one and for the other.
const ROW_MARKS := {"estimated": ["estimated price", "estimated count"], "press": ["price from the press", "count from the press"]}
const MONTHS := ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
## Tables: head, width, unit, tooltip.
const REAL := "Without the inflation since 2020, so that prices of different years can be compared."
const COLUMNS := [
	["Since", 128, "", ""],
	["Price", 78, "EUR a year", "The full price as sold."],
	["Price", 96, "prices of 2020", REAL],
	["Holders", 78, "thousand people", ""],
	["Counted on", 136, "", ""],
	["Remarks", 170, "", ""],
]
const PRICE_COLUMNS := [
	["Since", 128, "", ""],
	["Price", 78, "EUR a year", "The full price as sold."],
	["Price", 96, "prices of 2020", REAL],
	["Remarks", 100, "", ""],
	["Source", 300, "", ""],
]
const COUNT_COLUMNS := [
	["Holders", 78, "thousand people", ""],
	["Remarks", 190, "", ""],
	["Source", 300, "", ""],
]


## Whether the game has the part: the tables are there and the model of the tickets does not run.
static func on(economy) -> bool:
	return not economy._read("ticket_history").is_empty()


static func fill(economy, body: Control) -> void:
	if not on(economy):
		return
	var data: Dictionary = economy._read("ticket_history")
	var list: Array = data["tickets"]
	Style.gap(body, Style.SPACE_2)
	var title: Control = economy._line(body)
	title.name = "TicketHistory"
	Style.text(title, TITLE, "title").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ClassMark.add(title, "ticket_history")
	economy._why(title, "ticket_history")
	Style.text(body, NO_EFFECT, "body", true)
	var quotes: bool = data["date"] >= QUOTES_FROM
	if quotes:
		Style.text(body, TRAVEL_RANGE, "body", true)
	if list.is_empty():
		Style.text(body, NONE, "body", true)
		return
	if list[0]["area"] != 0:
		Style.text(body, NO_NATIONAL, "body", true)
	_head(economy, body, "Ticket", COLUMNS)
	var marks := {}
	for t in list:
		_ticket(economy, body, t, marks)
	for x in data["expense"]:
		Style.text(body, EXPENSE % [_meur(x["meur"]), x["year"], _meur(x["sales_meur"]), _meur(x["budget_meur"]), x["source"]], "body", true).name = "TicketExpense"
	if quotes:
		Style.text(body, PAYMENTS, "body", true)
		Style.text(body, TWO_SOURCES, "body", true)
	var notes := PackedStringArray()
	for mark in MARKS:
		if marks.has(mark):
			notes.append(MARKS[mark][1])
	if data["year"] > data["prices_to"]:
		notes.append(PRICES_END % data["prices_to"])
	if not notes.is_empty():
		Style.text(body, " ".join(notes), "small", true)


## A row with the last price and the last count; unfolded, all prices and counts stand below it.
static func _ticket(economy, body: Control, t: Dictionary, marks: Dictionary) -> void:
	var key := "ticket_history:%d" % t["area"]
	var is_open: bool = economy._open.get(key, false)
	var price: Dictionary = t["prices"][-1]
	var count: Dictionary = {} if t["counts"].is_empty() else t["counts"][-1]
	var row: Control = economy._line(body)
	row.set_meta("ticket_history", t["area"])
	var b: Button = economy._button(row, ("▾ " if is_open else "▸ ") + (NATIONAL if t["area"] == 0 else t["name"]), func():
		economy._open[key] = not is_open
		economy._again(), "LinkLikeButton")
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.tooltip_text = "Click: prices by year, counts and their sources"
	var remarks := _remarks(price, marks, 0)
	if count.is_empty():
		remarks.append(NO_COUNT)
	else:
		remarks.append_array(_remarks(count, marks, 1))
		if t["last_count"]:
			remarks.append(LAST_COUNT)
	_cells(economy, row, COLUMNS, [date(t["prices"][0]["since"]), eur(price["nominal"]), eur(price["real"]), "-" if count.is_empty() else thousand(count["holders_k"]),
		"-" if count.is_empty() else date(count["date"]), ", ".join(remarks)])
	Style.rule(body, Style.HAIRLINE, Style.RULE)
	if is_open:
		_details(economy, body, t, marks)


static func _details(economy, body: Control, t: Dictionary, marks: Dictionary) -> void:
	var margin := MarginContainer.new()
	margin.add_theme_constant_override("margin_left", Style.SPACE_4)
	margin.add_theme_constant_override("margin_bottom", Style.SPACE_3)
	margin.set_meta("ticket_details", t["area"])
	body.add_child(margin)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", Style.SPACE_1)
	margin.add_child(box)
	_head(economy, box, "Year", PRICE_COLUMNS)
	for p in t["prices"]:
		var row: Control = economy._line(box)
		row.set_meta("ticket_price", p["since"])
		economy._cell(row, str(p["year"]), 0)
		_cells(economy, row, PRICE_COLUMNS, [date(p["since"]), eur(p["nominal"]), eur(p["real"]), ", ".join(_remarks(p, marks)), p["source"]])
	if t["counts"].is_empty():
		return
	Style.gap(box, Style.SPACE_1)
	_head(economy, box, "Counted on", COUNT_COLUMNS)
	for c in t["counts"]:
		var row: Control = economy._line(box)
		row.set_meta("ticket_count", c["date"])
		economy._cell(row, date(c["date"]), 0)
		_cells(economy, row, COUNT_COLUMNS, [thousand(c["holders_k"]), ", ".join(_remarks(c, marks)), c["source"]])
		if c["reduced_k"] > 0.0:
			economy._tip(row.get_child(1), "%s thousand at the full price, %s thousand at the reduced price." % [thousand(c["holders_k"] - c["reduced_k"]), thousand(c["reduced_k"])])


static func _head(economy, body: Control, first: String, columns: Array) -> void:
	var head: Control = economy._line(body)
	economy._cell(head, first, 0, "small").size_flags_vertical = Control.SIZE_SHRINK_END
	var units := [["", 0.0]]
	for c in columns:
		_side(economy._cell(head, c[0], c[1], "small", c[3]), c[0])
		units.append([c[2], c[1]])
	economy._units(body, units)
	Style.rule(body, Style.HAIRLINE, Style.INK)


static func _cells(economy, row: Control, columns: Array, texts: Array) -> void:
	for i in columns.size():
		var words: bool = columns[i][0] in ["Remarks", "Source"]
		var l: Label = economy._cell(row, texts[i], columns[i][1], "small" if words else "data")
		_side(l, columns[i][0])
		if columns[i][0] == "Source":
			l.text = texts[i]  # as cited: "3707/AB" is no number to group


## Words stand at the left of their column and may take two lines; figures and dates at the right.
static func _side(l: Label, column: String) -> void:
	if column in ["Remarks", "Source"]:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART


## The words for the marks of a figure; `seen` collects the marks for the notes below the table. `place`: 0 the price and
## 1 the count in the row of a ticket, -1 a figure of the details.
static func _remarks(figure: Dictionary, seen: Dictionary, place := -1) -> PackedStringArray:
	var out := PackedStringArray()
	for mark in figure["marks"]:
		seen[mark] = true
		out.append(ROW_MARKS[mark][place] if place >= 0 and ROW_MARKS.has(mark) else MARKS[mark][0])
	return out


## "26 October 2021", or "October 2021" where the source names no day.
static func date(text: String) -> String:
	var parts := text.split("-")
	var month: String = MONTHS[int(parts[1]) - 1]
	return "%d %s %d" % [int(parts[2]), month, int(parts[0])] if parts.size() > 2 else "%s %d" % [month, int(parts[0])]


static func eur(v: float) -> String:
	return Style.grouped(v)


static func thousand(k: float) -> String:
	return "%.1f" % k if k < 100.0 else Style.grouped(k)


static func _meur(v: float) -> String:
	return Style.grouped(v)
