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
	"outlook": "The next election",
	"lead": "{party} leads the next government in {p} of 100 cases. The bars show where 80 of 100 results of the model lie. This is a spread and no poll.",
	"range": "{a} to {b} %",
	"president": "Federal President",
	"next_president": "The next election is in {year}.",
	"judged": "This part of the model could not be judged: the record has only four second rounds.",
}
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
	var o: Dictionary = api.election_outlook()
	if not o.is_empty():
		_outlook(panels, body, o, party)
	_president(panels, body, e["president"])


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
	panels._label(body, say("water", {"party": party, "n": _signed(h["water"])}), 12, Style.INK_2, true)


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
