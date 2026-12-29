extends RefCounted
## Tab "Travel this season" of the Economy window (economy.gd; docs/modules/economy.md, "Window"): how much people travelled by car,
## railway and other public transport against a year ago, the hours they lost and by what, and the lines with the largest loss, each
## leading to its place on the map. It reads `UpstreamActions.economy_travel` and its neighbours through the cache of economy.gd and
## changes nothing. A game without the travel of persons says so in one line. The flat-rate tickets (tickets.gd) stand below the ways to travel;
## a game without their model, which is the default, shows them as a record (ticket_history.gd).

const Style := preload("res://scripts/style.gd")
const Parts := preload("res://scripts/panel_parts.gd")
const TransportMap := preload("res://scripts/transport_map.gd")
const TravelMap := preload("res://scripts/travel_map.gd")
const Tickets := preload("res://scripts/tickets.gd")
const TicketHistory := preload("res://scripts/ticket_history.gd")

const MODES := {"car": "Car", "rail": "Railway", "transit": "Other public transport"}
## Hours lost: key of the accessor -> name and colour. Red only for closures, as on the map.
const LOSSES := {
	"congestion_mh": ["Dense roads", Style.INK_3],
	"closure_mh": ["Closed lines", Style.ALERT],
	"slow_mh": ["Slow lines", Style.RAMP_USE[1]],
	"fault_mh": ["Broken and buckled rails", Style.CAUTION],
}
const ROWS := 5
## Least loss of a line worth a row, thousand hours.
const LEAST_KH := 0.05
const TESTS := "The figures come from a simulation. Its railway travel grew by 8.7 % from 2015 to 2019, the record by 9.5 %. A test on 14 steps of fares abroad failed: the direction was right in 10 of them, and 11 were needed."
const ABROAD := "Travellers from abroad are missing."
const DRAWN := "Which rail breaks is drawn by chance and is no forecast for a line."
const EARLY := "The years before 2024 are only a rough background: travel grows too slowly in them against the record."
const BASE_YEAR := 2024.0


static func fill(economy, body: Control) -> void:
	if not economy.api.economy_travel_on():
		Style.text(body, TravelMap.OFF, "body", true)
		Tickets.fill(economy, body)
		TicketHistory.fill(economy, body)
		return
	var data: Dictionary = economy._read("travel")
	_modes(economy, body, data)
	Tickets.fill(economy, body)
	TicketHistory.fill(economy, body)
	Style.gap(body, Style.SPACE_2)
	_losses(economy, body, data)
	Style.gap(body, Style.SPACE_2)
	_lines(economy, body)
	if data["without_path"] >= 0.5:
		Style.text(body, "Goods trains a day that find no free path: %.0f. The freight of the simulation does not react to it." % data["without_path"], "small", true)
	Style.text(body, " ".join([TESTS, ABROAD, DRAWN]), "small", true)
	if economy._read("season")["time"] < BASE_YEAR:
		Style.text(body, EARLY, "small", true)
	if economy.transport != null and economy.transport.available():
		economy._button(economy._line(body), "Show the load on the map", _to_map.bind(economy, ""), "LinkLikeButton").name = "ToMap"


static func _to_map(economy, id: String) -> void:
	if economy.panels != null:
		economy.panels._close_window()
	economy.transport.show_travel(id)


## Trips and person-km by mode against the same season a year before.
static func _modes(economy, body: Control, data: Dictionary) -> void:
	var change: Dictionary = economy._read("travel_change")
	var title: Control = economy._line(body)
	Style.text(title, "How people travelled", "title").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	economy._why(title, "travel")
	var head: Control = economy._line(body)
	economy._cell(head, "", 0, "small")
	economy._cell(head, "Journeys, million", 130, "small")
	economy._cell(head, "Against a year ago", 130, "small", "Against the same season of the year before.")
	economy._cell(head, "Billion km", 100, "small", "All journeys of the season together: one person who travels one km counts as one km.")
	economy._cell(head, "Against a year ago", 130, "small", "Against the same season of the year before.")
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for mode in MODES:
		var row: Control = economy._line(body)
		row.set_meta("travel_mode", mode)
		economy._cell(row, MODES[mode], 0)
		economy._cell(row, Style.grouped(data["trips"][mode]), 130)
		economy._cell(row, _against(change, "trips_now", "trips_before", mode), 130)
		economy._cell(row, "%.2f" % data["km"][mode], 100)
		economy._cell(row, _against(change, "now", "before", mode), 130)
		Style.rule(body, Style.HAIRLINE, Style.RULE)
	if change.is_empty():
		Style.text(body, "The comparison begins after the first year.", "small")


static func _against(change: Dictionary, now: String, before: String, mode: String) -> String:
	if change.is_empty() or change[before][mode] <= 0.0:
		return "-"
	var percent: float = 100.0 * (change[now][mode] / change[before][mode] - 1.0)
	return ("%+.1f %%" % percent) if absf(percent) >= 0.05 else "0.0 %"


static func _losses(economy, body: Control, data: Dictionary) -> void:
	var all := 0.0
	for id in LOSSES:
		all += data[id]
	Style.text(body, "Hours that travellers lost: %.1f million" % all, "title", true)
	var bar := LossBar.new()
	bar.name = "LossBar"
	for id in LOSSES:
		bar.parts.append([data[id], LOSSES[id][1]])
	body.add_child(bar)
	var key := Parts.key(body)
	for id in LOSSES:
		var entry := Parts.entry(key, Parts.Wash.new(LOSSES[id][1]), LOSSES[id][0])
		Style.text(entry, _million(data[id]), "data")
	var figures: Control = economy._line(body, Style.SPACE_5)
	economy._figure(figures, "Value of the lost time", economy._lost(data["cost_meur"]), "million EUR", "Time and journeys lost by closed and slow lines and broken rails. Dense roads are not in it, and the economy of the game does not pay it.")
	economy._figure(figures, "Journeys not made", _thousand(data["lost_k"]), "thousand journeys", "Journeys that closed lines prevented.")
	economy._figure(figures, "Another way to travel", _thousand(data["switched_k"]), "thousand journeys", "Journeys that changed from the road to the railway or back because of closed lines.")


## Million hours with as many digits as they need.
static func _million(v: float) -> String:
	return "%.1f" % v if v >= 1.0 else "%.2f" % v if v >= 0.005 else "-"


static func _thousand(v: float) -> String:
	return "-" if v < 0.05 else "%.1f" % v if v < 10.0 else Style.grouped(v)


## The lines at home on which travellers lost most time, the worst first.
static func worst(economy) -> Array:
	var out: Array = TravelMap.lines(economy).filter(func(l): return not l["abroad"] and l["lost_kh"] >= LEAST_KH)
	out.sort_custom(func(a, b): return a["lost_kh"] > b["lost_kh"])
	return out.slice(0, ROWS)


static func _lines(economy, body: Control) -> void:
	var list := worst(economy)
	if list.is_empty():
		Style.text(body, "No line was closed, slow or broken this season.", "body", true)
		return
	Style.text(body, "Lines with the largest loss", "title")
	var head: Control = economy._line(body)
	economy._cell(head, "Line", 0, "small")
	economy._cell(head, "Days closed", 100, "small")
	economy._cell(head, "Days slower", 100, "small")
	economy._cell(head, "Thousand hours lost", 150, "small", "Without the time lost in dense traffic.")
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for l in list:
		var row: Control = economy._line(body)
		row.set_meta("travel_line", l["id"])
		var text: String = TransportMap.link_name(l)
		if economy.transport == null or not economy.transport.available():
			economy._cell(row, text, 0)
		else:
			var b: Button = economy._button(row, text, _to_map.bind(economy, l["id"]), "LinkLikeButton")
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b.tooltip_text = "Click: show it on the map"
		if not l["counted"]:
			economy._cell(row, "without a count", 100, "caption", TravelMap.RULE_LINE)
		economy._cell(row, TravelMap._days(l["days_closed"]) if l["days_closed"] > 0.0 else "-", 100)
		economy._cell(row, TravelMap._days(l["days_slow"]) if l["days_slow"] > 0.0 else "-", 100)
		economy._cell(row, _thousand(l["lost_kh"]), 150)
		Style.rule(body, Style.HAIRLINE, Style.RULE)


## The lost hours by cause in one bar; a cause with a small part keeps a visible stroke.
class LossBar:
	extends Control

	const LEAST := 3.0

	var parts := []  # [million hours, colour]

	func _init() -> void:
		custom_minimum_size = Vector2(0, 16)
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func widths() -> Array:
		var all: float = parts.reduce(func(sum, p): return sum + p[0], 0.0)
		if all <= 0.0:
			return parts.map(func(_p): return 0.0)
		var out := parts.map(func(p): return maxf(LEAST, size.x * p[0] / all) if p[0] >= 0.005 else 0.0)
		# The largest part gives what the small ones took.
		var most := out.find(out.max())
		out[most] += size.x - out.reduce(func(sum, w): return sum + w, 0.0)
		return out

	func _draw() -> void:
		var x := 0.0
		var w := widths()
		for i in parts.size():
			draw_rect(Rect2(x, 0, w[i], size.y), parts[i][1])
			x += w[i]
		draw_rect(Rect2(Vector2.ZERO, size), Style.INK, false, 1.0)
