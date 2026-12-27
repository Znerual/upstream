## Politics window: the choice after an election, the seats, the government, its programme with the
## chance of every bill and what the player can do about it, the promises of a coalition, and the
## laws that fell. Orders are carried out when the season ends. All figures come from
## `UpstreamActions.politics` (`sim/upstream-godot/src/politics_api.rs`); the rules are in
## docs/modules/society.md, section Camps, governments and coalitions.
extends RefCounted

const Style := preload("res://scripts/style.gd")
const ElectionResult := preload("res://scripts/election_result.gd")
const Audio := preload("res://scripts/audio.gd")
const Language := preload("res://scripts/language.gd")
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const WARN := Style.CAUTION

## Every text of this script ({names} are filled by the game and stay as they are in a translation).
const T := {
	"simple": "This run has simple elections: no camps, no programmes and no coalitions. After a lost election laws pass only by motions (window Law).",
	"none": "This run has no elections: there are no camps and no coalitions.",
	"choose": "Choose a partner",
	"choose_note": "Your camp won the election without a majority. A partner gives you one. It asks for laws and rules others out. A kept promise brings political capital, a broken one costs capital and approval and can end the coalition.",
	"choose_none": "If you choose nobody this season, you govern without a majority: every law costs half as much political capital again.",
	"join": "An offer to join the government",
	"join_note": "You lost the election, but the {camp} offers you a place in its government. You then pass the laws on water supply and water rights yourself, and table motions for all others. You get back half of the political capital you lost. You cannot fight the bills of your own government.",
	"join_note_office": "You lost the election, but the government of {camp} offers you a place. Your party gets the water portfolio: you run the water administration and pass the laws on water supply and water rights yourself. You get back half of the political capital you lost. You cannot fight the bills of your own government.",
	"join_note_seat": "You lost the election, but the government of {camp} offers you a place. Another party keeps the water portfolio: you do not run the water administration, but your partners listen to your proposals. You get back half of the political capital you lost. You cannot fight the bills of your own government.",
	"join_none": "If you do not answer this season, you stay in opposition.",
	"together": "{seats} of {all} seats together",
	"asks": "It asks for",
	"asks_nothing": "It asks for no law.",
	"rules_out": "It rules out",
	"capital": "{n} political capital",
	"pick": "Govern with the {camp}",
	"pick_join": "Join the government",
	"picked": "Chosen (cancel)",
	"seats": "Seats in parliament",
	"majority": "majority",
	"election": "The next election is before spring {year}.",
	"no_election": "There is no further election in this run.",
	"governs": "in government",
	"office": "Water administration",
	"office_yours": "Your party runs it since {when}. You decide on works, money, research, treaties and enforcement.",
	"office_theirs": "{party} runs it since {when}. That party decides on works, money, research, treaties and enforcement.",
	"office_count": "You ran it in {own} of {all} seasons so far. The score judges the water of the country in all of them.",
	"works": "Works that the government ordered in {when}",
	"works_none": "The government has ordered no works yet. It decides on them every spring.",
	"works_row": "{n} for {cost}",
	"works_rule": "Each spring the government spends about half of what it may still borrow: first where most people gain for the money. The rest of its policy is its programme below.",
	"means": "What you can do",
	"means_law": "Propose laws in the window Law. You see how each party would vote.",
	"means_bills": "Turn the bills of the government, or trade votes for them. See its programme below.",
	"rally": "Campaign for your party",
	"rally_effect": "costs {capital} political capital, brings about {votes} percentage points at an election now; half of it is forgotten each season",
	"rally_now": "The effect of your campaign so far: {n} of 10 points.",
	"rally_refused": "No election campaign: {why}.",
	"programme": "Programme of the government",
	"programme_note": "The government brings these bills to a vote. You can turn a bill, trade your votes, or let it pass. Select a bill to see what you can do.",
	"programme_junior": "The {n} bills of the government you belong to. You vote for them. You can offer a compromise.",
	"programme_empty": "The government has no more bills before the next election.",
	"vote": "vote at the end of {when}",
	"chance": "passes: {p} %",
	"yours": "a law of yours",
	"agreed": "You have agreed to vote for this bill.",
	"refused": "The government has refused to give this bill up.",
	"stands": "Camps",
	"counter": "Table a motion against it",
	"campaign": "Campaign among {group}",
	"campaign_note": "this group loses {n} points",
	"effect": "costs {capital} political capital, the bill then passes with {p} %",
	"planned": "ordered",
	"done": "done",
	"cancel": "Cancel",
	"trade": "Compromise: the government gives this bill up, and you vote for another one",
	"trade_for": "Vote for: {bill}",
	"trade_effect": "costs {capital} political capital, the government agrees with {p} %",
	"nothing": "No group loses by this bill, so there is no campaign against it.",
	"promises": "Your promises",
	"promise_open": "until the end of {when}",
	"promise_veto": "for the whole term",
	"promise_kept": "kept",
	"promise_broken": "broken",
	"no_promises": "Your partner holds you to no promise in this term.",
	"fallen": "Laws that other governments took back",
	"governments": "Governments so far",
	"from": "from {when}",
	"law_stands": "Camps: {list}.",
	"law_for": "{camp} for it ({n})",
	"law_against": "{camp} against it ({n})",
	"law_neutral": "{camp} indifferent",
	"law_governs": ", in government",
	"law_breaks": "This breaks your promise to the {camp}: it costs capital and approval and can end the coalition.",
	"law_keeps": "This keeps your promise to the {camp} and costs half the capital.",
	"law_bill": "The government has a bill on this law: {bill}.",
}

const CHANCE_WIDTH := 90.0

var api  # UpstreamActions or null
var selected := -1  # bill shown in detail
var _refusal := ""  # why the last order was not possible
var _panels


func _init(p_api) -> void:
	api = p_api
	Language.add_names(api.election_names())


static func say(key: String, values := {}) -> String:
	return Style.units(String(T[key]).format(values))


static func _first_up(s: String) -> String:
	return s.substr(0, 1).to_upper() + s.substr(1)


func fill(panels, body: VBoxContainer) -> void:
	_panels = panels
	var p: Dictionary = api.politics() if api != null else {}
	if p.is_empty():
		var run: Dictionary = api.run_status() if api != null else {}
		panels._label(body, say("simple" if run.get("next_election_year", 0) > 0 else "none"), 13, DIM_TEXT, true)
		return
	if _refusal != "":
		panels._label(body, Style.units(_first_up(_refusal) + "."), 13, WARN, true)
		_refusal = ""
	if not p["offers"].is_empty():
		_offers(body, p)
	_government(body, p)
	if p.has("office"):
		_office(body, p)
	if p["role"] in ["opposition", "junior"]:
		_programme(body, p)
	elif p["role"] == "coalition":
		_promises(body, p["promises"])
	ElectionResult.fill(panels, body, api)
	_history(body, p)


func _head(body: Control, text: String) -> void:
	Style.gap(body, Style.SPACE_1)
	Style.text(body, text, "title", true)
	Style.rule(body)


# ---------------------------------------------------------------------------------------------
# The choice after an election
# ---------------------------------------------------------------------------------------------

func _offers(body: VBoxContainer, p: Dictionary) -> void:
	var junior: bool = p["offers"][0]["junior"]
	_head(body, say("join" if junior else "choose"))
	_panels._label(body, say(_join_key(p) if junior else "choose_note", {"camp": p["offers"][0]["name"]}), 13, TEXT, true)
	var cards := GridContainer.new()
	cards.columns = 2
	cards.add_theme_constant_override("h_separation", Style.SPACE_3)
	cards.add_theme_constant_override("v_separation", Style.SPACE_3)
	body.add_child(cards)
	for o in p["offers"]:
		_offer(cards, p, o)
	_panels._label(body, say("join_none" if junior else "choose_none"), 12, DIM_TEXT, true)


## With real parties the water portfolio decides what a junior partner gets.
static func _join_key(p: Dictionary) -> String:
	if not p.has("office"):
		return "join_note"
	return "join_note_office" if p["office"]["with_offer"] else "join_note_seat"


func _offer(cards: Control, p: Dictionary, o: Dictionary) -> void:
	var card := PanelContainer.new()
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.add_theme_stylebox_override("panel", Style.ink_box(Style.PAPER_PANEL, Style.INK if o["planned"] else Style.INK_3, 2.0 if o["planned"] else 1.2, 0, Style.SPACE_3))
	cards.add_child(card)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", Style.SPACE_1)
	card.add_child(box)
	Style.text(box, o["name"], "title")
	_panels._label(box, say("together", {"seats": o["seats"], "all": p["seats"]}), 12, DIM_TEXT)
	if not o["junior"]:
		var wants: Array = o["promises"].filter(func(x): return not x["veto"])
		if wants.is_empty():
			_panels._label(box, say("asks_nothing"), 13, TEXT, true)
		else:
			Style.text(box, say("asks"), "label")
			for x in wants:
				_panels._label(box, "%s (%s)" % [_first_up(x["text"]), say("capital", {"n": "%.0f" % x["capital"]})], 13, TEXT, true)
		var vetoes: Array = o["promises"].filter(func(x): return x["veto"])
		if not vetoes.is_empty():
			Style.text(box, say("rules_out"), "label")
			for x in vetoes:
				_panels._label(box, _first_up(x["text"]), 13, TEXT, true)
	var order := {"kind": "accept", "camp": o["camp"]}
	var push := Control.new()
	push.size_flags_vertical = Control.SIZE_EXPAND_FILL
	box.add_child(push)
	var b: Button
	if o["planned"]:
		b = _panels._button(box, say("picked"), func(): _undo(order))
	else:
		b = _panels._button(box, say("pick_join" if o["junior"] else "pick", {"camp": o["name"]}), func(): _do(order))
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN


# ---------------------------------------------------------------------------------------------
# Seats and government
# ---------------------------------------------------------------------------------------------

func _government(body: VBoxContainer, p: Dictionary) -> void:
	_head(body, p["government"])
	var year: int = p["next_election_year"]
	_panels._label(body, say("election", {"year": year}) if year > 0 else say("no_election"), 12, DIM_TEXT, true)
	var bar := SeatsBar.new()
	bar.camps = p["camps"]
	bar.seats = p["seats"]
	bar.majority = p["majority"]
	body.add_child(bar)
	for c in p["camps"]:
		var row: HBoxContainer = _panels._row(body)
		_panels._cell(row, c["name"], 150.0)
		_panels._cell(row, "%d" % c["seats"], 40.0)
		_panels._cell(row, say("governs") if c["governs"] else "", 110.0, DIM_TEXT)
		_panels._cell(row, c["about"], 420.0, DIM_TEXT)


## Who runs the water administration, what the government did with it, and the means of a party without it.
func _office(body: VBoxContainer, p: Dictionary) -> void:
	var o: Dictionary = p["office"]
	_head(body, say("office"))
	_panels._label(body, say("office_yours" if o["player"] else "office_theirs", {"party": o["holder"], "when": o["since"]}), 13, TEXT if o["player"] else WARN, true)
	if o["handover"] != "":
		_panels._label(body, o["handover"], 12, DIM_TEXT, true)
	if o["seasons"] > 0:
		_panels._label(body, say("office_count", {"own": o["own_seasons"], "all": o["seasons"]}), 12, DIM_TEXT, true)
	if not o["player"]:
		if o["works"].is_empty():
			_panels._label(body, say("works_none"), 12, DIM_TEXT, true)
		else:
			Style.text(body, say("works", {"when": o["when"]}), "label")
			for w in o["works"]:
				var row: HBoxContainer = _panels._row(body)
				_panels._cell(row, w["name"], 230.0)
				_panels._cell(row, say("works_row", {"n": w["count"], "cost": _panels.controller.meur(w["meur"])}), 170.0)
				var why: Label = _panels._label(row, _first_up(w["reason"]), 12, DIM_TEXT, true)
				why.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_panels._label(body, say("works_rule"), 12, DIM_TEXT, true)
		Style.text(body, say("means"), "label")
		_panels._label(body, say("means_law"), 13, TEXT, true)
		if p["role"] == "opposition" and not p["bills"].is_empty():
			_panels._label(body, say("means_bills"), 13, TEXT, true)
	var c: Dictionary = o["campaign"]
	if c["refused"] == "":
		var m := {"done": false, "planned": c["planned"], "capital": c["capital"], "chance": 0.0}
		_means(body, say("rally"), "", m, {"kind": "election"}, say("rally_effect", {"capital": "%.0f" % c["capital"], "votes": "%.1f" % c["votes"]}))
	elif not o["player"]:
		_panels._label(body, say("rally_refused", {"why": c["refused"]}), 12, DIM_TEXT, true)
	if c["now"] > 0.0:
		_panels._label(body, say("rally_now", {"n": "%.1f" % c["now"]}), 12, DIM_TEXT, true)


## The seats as one ruled bar, the government first and shaded, with the mark of the majority.
class SeatsBar extends Control:
	const HEIGHT := 46.0
	const BAR := 22.0
	var camps: Array = []
	var seats := 100
	var majority := 51

	func _init() -> void:
		custom_minimum_size = Vector2(0, HEIGHT)
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func _draw() -> void:
		var font := Style.font("sans")
		var top := HEIGHT - BAR - 2.0
		var x := 0.0
		# Between the last seat of a minority and the first of a majority.
		var at := size.x * (float(majority) - 0.5) / float(seats)
		var crossed := false
		for c in camps:
			var w: float = size.x * float(c["seats"]) / float(seats)
			var box := Rect2(x, top, w, BAR)
			if c["governs"]:
				draw_rect(box, Style.INK_3)
			draw_rect(box, Style.INK, false, 1.2)
			var label := place(c, x, w, at)
			if not label.is_empty():
				draw_string(font, Vector2(label["x"], top + BAR - 6.0), label["text"], HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Style.PAPER if c["governs"] else Style.INK)
				crossed = crossed or (at > label["x"] - 3.0 and at < label["x"] + label["width"] + 3.0)
			x += w
		# Where a label has no other place the mark leaves the bar free.
		draw_line(Vector2(at, top - 6.0), Vector2(at, top if crossed else top + BAR + 2.0), Style.CAUTION, 2.0)
		if crossed:
			draw_line(Vector2(at, top + BAR), Vector2(at, top + BAR + 2.0), Style.CAUTION, 2.0)
		var word := Language.text("%s %d" % [T["majority"], majority])
		var long := font.get_string_size(word, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x
		draw_string(font, Vector2(at + 5.0 if at + 5.0 + long < size.x else at - 5.0 - long, top - 4.0), word, HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Style.INK_2)

	## Label of a part of the bar from `x` with the width `w`: name and seats, or the seats alone, before or behind the mark at `at`.
	## Empty when nothing fits.
	func place(c: Dictionary, x: float, w: float, at: float) -> Dictionary:
		var font := Style.font("sans")
		var last := {}
		for text in ["%s %d" % [c["name"], c["seats"]], "%d" % c["seats"]]:
			var label := Language.text(text)
			var width := font.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x
			if width > w - 8.0:
				continue
			var here := {"text": label, "x": x + 5.0, "width": width}
			if at < x or at > x + 5.0 + width + 3.0:
				return here
			if at + 5.0 + width < x + w - 3.0:
				here["x"] = at + 5.0
				return here
			if last.is_empty():
				last = here
		return last


# ---------------------------------------------------------------------------------------------
# Programme
# ---------------------------------------------------------------------------------------------

func _programme(body: VBoxContainer, p: Dictionary) -> void:
	var bills: Array = p["bills"]
	_head(body, say("programme"))
	if bills.is_empty():
		_panels._label(body, say("programme_empty"), 12, DIM_TEXT, true)
		return
	_panels._label(body, say("programme_junior" if p["role"] == "junior" else "programme_note", {"n": bills.size()}), 12, DIM_TEXT, true)
	if not bills.any(func(b): return b["id"] == selected):
		# The next vote against a law of the player first.
		selected = bills[0]["id"]
		for b in bills:
			if b["yours"]:
				selected = b["id"]
				break
	for b in bills:
		_bill(body, b)


func _bill(body: VBoxContainer, b: Dictionary) -> void:
	var open: bool = b["id"] == selected
	var row: HBoxContainer = _panels._row(body)
	var name := Button.new()
	name.theme_type_variation = "QuietButton"
	name.alignment = HORIZONTAL_ALIGNMENT_LEFT
	name.text = "%s  %s" % ["▾" if open else "▸", Style.units(_first_up(b["text"]))]
	name.clip_text = true
	name.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	name.tooltip_text = Style.units(_first_up(b["text"]))
	name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	name.pressed.connect(func():
		selected = -2 if open else b["id"]
		_panels.refresh())
	row.add_child(name)
	row.add_child(_panels._meter(b["chance"], 1.0, WARN if b["yours"] else TEXT, CHANCE_WIDTH))
	_panels._cell(row, say("chance", {"p": "%.0f" % (100.0 * b["chance"])}), 90.0)
	var notes := PackedStringArray([say("vote", {"when": b["when"]})])
	if b["reason"] != "":
		notes.append(b["reason"])
	if b["yours"]:
		notes.append(say("yours"))
	_panels._label(body, "      " + _first_up(", ".join(notes)) + ".", 12, WARN if b["yours"] else DIM_TEXT, true)
	if open:
		_responses(body, b)


func _responses(body: VBoxContainer, b: Dictionary) -> void:
	var inset := MarginContainer.new()
	inset.add_theme_constant_override("margin_left", 24)
	inset.add_theme_constant_override("margin_bottom", Style.SPACE_2)
	body.add_child(inset)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", Style.SPACE_1)
	inset.add_child(box)
	if not b["camps"].is_empty():
		_panels._label(box, stands_text(b["camps"]), 12, DIM_TEXT, true)
	if b["agreed"]:
		_panels._label(box, say("agreed"), 12, TEXT, true)
		return
	var id: int = b["id"]
	if not b["counter"].is_empty():
		_means(box, say("counter"), "", b["counter"], {"kind": "counter", "bill": id}, "effect")
		if b["campaigns"].is_empty():
			_panels._label(box, say("nothing"), 12, DIM_TEXT, true)
		for m in b["campaigns"]:
			_means(box, say("campaign", {"group": m["text"]}), say("campaign_note", {"n": "%.0f" % m["loss"]}), m, {"kind": "campaign", "bill": id, "group": m["id"]}, "effect")
	if b["refused"]:
		_panels._label(box, say("refused"), 12, DIM_TEXT, true)
	elif not b["compromises"].is_empty():
		_panels._label(box, say("trade"), 13, TEXT, true)
		for m in b["compromises"]:
			_means(box, say("trade_for", {"bill": m["text"]}), "", m, {"kind": "compromise", "bill": id, "support": int(m["id"])}, "trade_effect")


## One means: its button, what it costs and what it does; `effect` is a key of [constant T] or a sentence.
func _means(box: VBoxContainer, label: String, note: String, m: Dictionary, order: Dictionary, effect: String) -> void:
	var row: HBoxContainer = _panels._row(box)
	if m["done"]:
		_panels._cell(row, label, 300.0, DIM_TEXT)
		_panels._cell(row, say("done"), 200.0, DIM_TEXT)
		return
	var b: Button = _panels._button(row, label if not m["planned"] else "%s: %s" % [say("cancel"), label.substr(0, 1).to_lower() + label.substr(1)], func():
		if m["planned"]:
			_undo(order)
		else:
			_do(order))
	b.custom_minimum_size = Vector2(300, 0)
	b.clip_text = true
	b.tooltip_text = label
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	var text := say("planned") if m["planned"] else effect if not T.has(effect) else say(effect, {"capital": "%.0f" % m["capital"], "p": "%.0f" % (100.0 * m["chance"])})
	if note != "":
		text = note + ", " + text
	var l: Label = _panels._label(row, _first_up(text), 12, TEXT if m["planned"] else DIM_TEXT, true)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL


## Who stands where: "Town camp for it (+4), Countryside camp against it (-12), in government."
static func stands_text(camps: Array) -> String:
	var out := PackedStringArray()
	for c in camps:
		var n: float = c["points"]
		var key := "law_neutral" if absf(n) < 0.5 else ("law_for" if n > 0.0 else "law_against")
		out.append(say(key, {"camp": c["name"], "n": "%+.0f" % n}) + (say("law_governs") if c.get("governs", false) else ""))
	return say("law_stands", {"list": "; ".join(out)})


## How the parties would vote on a proposal: `blocks`, `own_votes` and `petition` of `UpstreamActions.quote_policy`; empty without real parties.
static func vote_text(q: Dictionary) -> String:
	if not q.has("blocks"):
		return ""
	var out := PackedStringArray()
	for b in q["blocks"]:
		var line := "%s (%d seats): %.0f %%" % [b["name"], b["seats"], 100.0 * b["chance"]]
		if b["veto"] != "":
			line = "%s (%d seats): no, it is against the voters of %s" % [b["name"], b["seats"], b["veto"]]
		out.append(line)
	var head := "Your party has too few members for a motion. A petition of the people costs as much as a law." if q["petition"] else "Your %d seats vote for it." % q["own_votes"]
	return "\n%s\nVotes in favour, by chance: %s." % [head, "; ".join(out)]


## Lines for a law change in the law window: promises it touches, a bill on the same law, the camps.
## `q` is `UpstreamActions.quote_policy`; empty with simple elections.
static func law_tail(q: Dictionary) -> String:
	var out := PackedStringArray()
	if not q.has("camps"):
		return ""
	if q["breaks"] != "":
		out.append(say("law_breaks", {"camp": q["breaks"]}))
	elif q["keeps"] != "":
		out.append(say("law_keeps", {"camp": q["keeps"]}))
	if q["bill"] != "":
		out.append(say("law_bill", {"bill": q["bill"]}))
	if not q["camps"].is_empty():
		out.append(stands_text(q["camps"]))
	return vote_text(q) + ("" if out.is_empty() else "\n" + "\n".join(out))


# ---------------------------------------------------------------------------------------------
# Promises and history
# ---------------------------------------------------------------------------------------------

func _promises(body: VBoxContainer, list: Array) -> void:
	_head(body, say("promises"))
	if list.is_empty():
		_panels._label(body, say("no_promises"), 12, DIM_TEXT, true)
	for x in list:
		var row: HBoxContainer = _panels._row(body)
		var l: Label = _panels._label(row, _first_up(x["text"]), 13, TEXT, true)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var state := ""
		match x["state"]:
			"kept": state = say("promise_kept")
			"broken": state = say("promise_broken")
			_: state = say("promise_veto") if x["veto"] else say("promise_open", {"when": x["when"]})
		_panels._cell(row, state, 200.0, WARN if x["state"] == "broken" or (x["state"] == "open" and not x["veto"] and x["seasons"] <= 2) else DIM_TEXT)


func _history(body: VBoxContainer, p: Dictionary) -> void:
	if not p["fallen"].is_empty():
		_head(body, say("fallen"))
		_lines(body, p["fallen"], "{when}")
	if p["governments"].size() > 1:
		_head(body, say("governments"))
		_lines(body, p["governments"], T["from"])


## Lines of `when` and `text`, the latest first.
func _lines(body: VBoxContainer, list: Array, when: String) -> void:
	for i in range(list.size() - 1, -1, -1):
		var row: HBoxContainer = _panels._row(body)
		_panels._cell(row, _first_up(when.format({"when": list[i]["when"]})), 150.0, DIM_TEXT)
		var l: Label = _panels._label(row, list[i]["text"], 12, TEXT, true)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL


func _do(order: Dictionary) -> void:
	var err: String = api.plan_politics(order)
	_refusal = err
	Audio.cue("stamp" if err == "" else "warn")
	_panels.refresh()


func _undo(order: Dictionary) -> void:
	api.unplan_politics(order)
	_panels.refresh()
