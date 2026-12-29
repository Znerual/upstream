extends RefCounted
## The last National Council election and the outlook to the next one, a part of the window Politics (politics.gd), where the voter model
## holds the elections (docs/modules/politics-voters.md, section 17). Figures: `UpstreamActions.elections` and `election_outlook`.

const Style := preload("res://scripts/style.gd")

const T := {
	"result": "National Council election {year}",
	"party": "Party",
	"share": "Votes",
	"change": "Gain, loss",
	"seats": "Seats",
	"small": "Small lists",
	"water": "Your water policy moved {party} by {n} points. Most of a result has other causes: the economy, the wear of office, the trend abroad and chance.",
	"campaign": "Your election campaign moved {party} by {n} points. The water policy counted for the party that ran the water administration. Most of a result has other causes: the economy, the wear of office, the trend abroad and chance.",
	"why": "Why the votes moved",
	"why_note": "In points of all votes. Office: who governs loses votes. Abroad: how the same party family does in other countries. Usual level: the way back to the long mean of the party. Chance: all that the model does not know, such as candidates, campaigns and the news of the day.",
	"model": "Elections follow a voter model. On 25 elections it had never seen, its ranges held, and so did the number of parties that came and went. Its forecast was not better than a simple rule by the margin asked for. So it failed its test and is off by default. Over many decades it lets small parties grow too large.",
	"family": "A party stands for its whole family with all offshoots. Except for a party of your own, no new party can overtake one of the same family.",
	"outlook": "The next election",
	"lead": "{party} leads the next government in {p} of 100 cases. The bars show where 80 of 100 results of the model lie. This is a spread and no poll.",
	"range": "{a} to {b} %",
	"states": "Elections in the states",
	"states_note": "They change no office of the nation. Select a state to see its parties. The bars show where 80 of 100 results of the model lie. The spread takes the nation as it stands today.",
	"next": "next in {year}",
	"first": "{party} {n} %",
	"president": "Federal President",
	"next_president": "The next election is in {year}.",
	"limits": "How far to trust the elections",
	"judged": "This part of the model could not be judged: the record has only four second rounds.",
}
## State shown with its parties; "none" when the player closed it.
static var open_state := ""
## Columns of the causes, in the order of `coupling::CAUSES`.
const CAUSES := ["In office", "Economy", "Abroad", "Usual level", "Water policy", "Chance"]
const NAME_WIDTH := 190.0
const CELL := 80.0
const BAR := Vector2(330.0, 14.0)


static func say(key: String, values := {}) -> String:
	return String(T[key]).format(values)


static func fill(panels, body: VBoxContainer, api) -> void:
	var e: Dictionary = api.elections()
	if e.is_empty():
		return
	var party: String = e["party"]["name"]
	if e["party"]["founded"] != "" and e["last"].is_empty():
		panels._label(body, e["party"]["founded"], 13, Style.INK, true)
	if not e["last"].is_empty():
		_result(panels, body, e["last"], party)
		_why(panels, body, e["last"])
	var o: Dictionary = api.election_outlook()
	if not o.is_empty():
		_outlook(panels, body, o, party)
	_states(panels, body, api.state_elections())
	_president(panels, body, e["president"])
	_head(body, T["limits"])
	panels._label(body, T["model"], 12, Style.INK_2, true)
	panels._label(body, T["family"], 12, Style.INK_2, true)


static func _head(body: Control, text: String) -> void:
	Style.gap(body, Style.SPACE_1)
	Style.text(body, text, "title", true)
	Style.rule(body)


static func _number(panels, row: Control, text: String, color := Style.INK) -> void:
	panels._cell(row, text, CELL, color).horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT


## With its sign, zero without one.
static func _signed(x: float) -> String:
	return "0.0" if absf(x) < 0.05 else "%+.1f" % x


static func _result(panels, body: VBoxContainer, h: Dictionary, party: String) -> void:
	_head(body, say("result", {"year": h["year"]}))
	var top: HBoxContainer = panels._row(body)
	panels._cell(top, T["party"], NAME_WIDTH, Style.INK_2)
	for k in ["share", "change", "seats"]:
		_number(panels, top, T[k], Style.INK_2)
	for x in h["lists"]:
		if x["share"] < 0.05 and x["before"] < 0.05:
			continue
		var row: HBoxContainer = panels._row(body)
		var name: Label = panels._cell(row, x["name"] if x["name"] != "" else T["small"], NAME_WIDTH)
		if x["own"]:
			name.add_theme_font_override("font", Style.font("sans_bold"))
		_number(panels, row, "%.1f %%" % x["share"])
		_number(panels, row, _signed(x["share"] - x["before"]), Style.INK_2)
		_number(panels, row, "%d" % x["seats"])
	var cause := "water"
	if h.get("out_of_office", false):
		cause = "campaign"
	panels._label(body, say(cause, {"party": party, "n": _signed(h["water"])}), 12, Style.INK_2, true)


## The parts of the change of every party with seats or votes to speak of; nothing for an election from a save of before.
static func _why(panels, body: VBoxContainer, h: Dictionary) -> void:
	var lists: Array = h["lists"].filter(func(x): return x["causes"].size() == CAUSES.size() and (x["share"] >= 1.0 or x["before"] >= 1.0))
	if lists.is_empty():
		return
	_head(body, T["why"])
	var top: HBoxContainer = panels._row(body)
	panels._cell(top, T["party"], NAME_WIDTH, Style.INK_2)
	for k in CAUSES:
		_number(panels, top, k, Style.INK_2)
	for x in lists:
		var row: HBoxContainer = panels._row(body)
		var name: Label = panels._cell(row, x["name"] if x["name"] != "" else T["small"], NAME_WIDTH)
		if x["own"]:
			name.add_theme_font_override("font", Style.font("sans_bold"))
		for v in x["causes"]:
			_number(panels, row, _signed(v))
	panels._label(body, T["why_note"], 12, Style.INK_2, true)


static func _outlook(panels, body: VBoxContainer, o: Dictionary, party: String) -> void:
	_head(body, T["outlook"])
	panels._label(body, say("lead", {"party": party, "p": "%.0f" % (100.0 * o["lead"])}), 12, Style.INK_2, true)
	var most := 10.0
	for x in o["lists"]:
		most = maxf(most, x["p90"])
	for x in o["lists"]:
		# A camp that stood at no election yet has no name that fits the time.
		if x["p50"] < 0.05:
			continue
		var row: HBoxContainer = panels._row(body)
		panels._cell(row, x["name"] if x["name"] != "" else T["small"], NAME_WIDTH)
		_spread(panels, row, x, most)


## Nine rows: the last election, its strongest parties and the year of the next; the open state shows its parties with their spread.
static func _states(panels, body: VBoxContainer, states: Array) -> void:
	if states.is_empty():
		return
	_head(body, T["states"])
	panels._label(body, T["states_note"], 12, Style.INK_2, true)
	if not states.any(func(x): return x["id"] == open_state or open_state == "none"):
		open_state = states.reduce(func(a, b): return a if a["next_year"] <= b["next_year"] else b)["id"]
	for x in states:
		var open: bool = x["id"] == open_state
		var row: HBoxContainer = panels._row(body)
		var name := Button.new()
		name.theme_type_variation = "QuietButton"
		name.alignment = HORIZONTAL_ALIGNMENT_LEFT
		name.text = "%s  %s" % ["▾" if open else "▸", x["name"]]
		name.custom_minimum_size = Vector2(NAME_WIDTH, 0)
		name.pressed.connect(func():
			open_state = "none" if open else x["id"]
			panels.refresh())
		row.add_child(name)
		var first := PackedStringArray()
		for y in x["lists"].filter(func(y): return y["name"] != "").slice(0, 3):
			first.append(say("first", {"party": y["name"], "n": "%.0f" % y["share"]}))
		panels._cell(row, "%d" % x["year"], 60.0, Style.INK_2)
		panels._cell(row, ", ".join(first), 330.0)
		panels._cell(row, say("next", {"year": x["next_year"]}), 120.0, Style.INK_2)
		if open:
			_state(panels, body, x)


static func _state(panels, body: VBoxContainer, x: Dictionary) -> void:
	var inset := MarginContainer.new()
	inset.add_theme_constant_override("margin_left", 24)
	inset.add_theme_constant_override("margin_bottom", Style.SPACE_2)
	body.add_child(inset)
	var box := VBoxContainer.new()
	inset.add_child(box)
	var top: HBoxContainer = panels._row(box)
	panels._cell(top, T["party"], NAME_WIDTH - 24.0, Style.INK_2)
	var known: bool = x["lists"][0]["seats"] >= 0
	for k in ["share", "seats"] if known else ["share"]:
		_number(panels, top, T[k], Style.INK_2)
	var gap := Control.new()
	gap.custom_minimum_size = Vector2(Style.SPACE_2, 0)
	top.add_child(gap)
	panels._cell(top, say("next", {"year": x["next_year"]}), BAR.x, Style.INK_2)
	var most := 10.0
	for y in x["lists"]:
		most = maxf(most, y["p90"])
	for y in x["lists"]:
		if y["share"] < 0.05 and y["p50"] < 0.05:
			continue
		var row: HBoxContainer = panels._row(box)
		panels._cell(row, y["name"] if y["name"] != "" else T["small"], NAME_WIDTH - 24.0)
		_number(panels, row, "%.1f %%" % y["share"])
		if known:
			_number(panels, row, "%d" % y["seats"])
		gap = Control.new()
		gap.custom_minimum_size = Vector2(Style.SPACE_2, 0)
		row.add_child(gap)
		_spread(panels, row, y, most)


## The bar of a list and its range in words.
static func _spread(panels, row: Control, x: Dictionary, most: float) -> void:
	var bar := Spread.new()
	bar.values = [x["p10"] / most, x["p25"] / most, x["p50"] / most, x["p75"] / most, x["p90"] / most]
	row.add_child(bar)
	panels._cell(row, say("range", {"a": "%.0f" % x["p10"], "b": "%.0f" % x["p90"]}), 110.0, Style.INK_2)


static func _president(panels, body: VBoxContainer, p: Dictionary) -> void:
	if not p.has("year"):
		return
	_head(body, T["president"])
	if p["name"] != "":
		panels._label(body, p["name"], 13, Style.INK, true)
	if p["text"] != "":
		panels._label(body, p["text"], 12, Style.INK, true)
	panels._label(body, say("next_president", {"year": p["year"]}) + " " + T["judged"], 12, Style.INK_2, true)


## Range of 80 of 100 results as a line, of 50 as a box, the middle as a mark.
class Spread extends Control:
	var values: Array = [0.0, 0.0, 0.0, 0.0, 0.0]

	func _init() -> void:
		custom_minimum_size = BAR
		size_flags_vertical = Control.SIZE_SHRINK_CENTER

	func _draw() -> void:
		var at := func(i: int) -> float: return size.x * float(values[i])
		var middle := size.y / 2.0
		draw_line(Vector2(at.call(0), middle), Vector2(at.call(4), middle), Style.INK, 1.2)
		var box := Rect2(at.call(1), 2.0, maxf(at.call(3) - at.call(1), 1.0), size.y - 4.0)
		draw_rect(box, Style.INK_3)
		draw_rect(box, Style.INK, false, 1.2)
		draw_line(Vector2(at.call(2), 0.0), Vector2(at.call(2), size.y), Style.CAUTION, 2.0)
