## Diplomacy window: every neighbour with its relation and trust, where it lies on the rivers, the
## treaties in force with what can be known about them, the treaties that can be proposed with their
## chance and the reasons, and the single steps (payment, complaint, sanction). Orders are carried
## out when the season ends. All figures come from `UpstreamActions.diplomacy`
## (`sim/upstream-godot/src/levers_api.rs`, `actions/diplomacy.rs`); the window never says more about
## a breach than a gauge, a laboratory or shared data of the player shows.
extends RefCounted

const Style := preload("res://scripts/style.gd")
const Audio := preload("res://scripts/audio.gd")
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2
const BAD := Style.ALERT

## Largest side payment of the slider, million EUR, and its step.
const MAX_PAYMENT := 50.0

var api  # UpstreamActions or null
var selected := ""  # id of the neighbour shown in detail
var _payment := 0.0
var _panels


func _init(p_api) -> void:
	api = p_api
	# Screenshots: the neighbour shown in detail.
	selected = OS.get_environment("UPSTREAM_NEIGHBOUR")


func fill(panels, body: VBoxContainer) -> void:
	_panels = panels
	var all: Array = api.diplomacy() if api != null else []
	if all.is_empty():
		panels._label(body, "This country has no neighbours in the game.", 12, DIM_TEXT, true)
		return
	panels._label(body, "Neighbours answer when the season ends. Good relations and trust make them agree, and keep their word.", 12, DIM_TEXT, true)
	if not all.any(func(n): return n["id"] == selected):
		selected = all[0]["id"]
	var head: HBoxContainer = panels._row(body)
	for c in [["Neighbour", 150.0], ["Relations", 190.0], ["Trust", 170.0], ["Treaties", 60.0]]:
		panels._cell(head, c[0], c[1], DIM_TEXT)
	for n in all:
		_neighbour_row(body, n)
	for n in all:
		if n["id"] == selected:
			_detail(body, n)


func _neighbour_row(body: VBoxContainer, n: Dictionary) -> void:
	var row: HBoxContainer = _panels._row(body)
	var pick: Button = _panels._button(row, n["name"], func():
		selected = n["id"]
		_payment = 0.0
		_panels.refresh(), true)
	pick.set_pressed_no_signal(n["id"] == selected)
	pick.custom_minimum_size = Vector2(150, 0)
	# Relations run from -100 (hostile) to 100 (friends).
	row.add_child(_panels._meter(n["relation"] + 100.0, 200.0, _tone(n["relation"], -40.0), 90.0))
	_panels._cell(row, _relation_word(n["relation"]), 92.0)
	row.add_child(_panels._meter(n["trust"], 100.0, _tone(n["trust"], 25.0), 90.0))
	_panels._cell(row, "%.0f of 100" % n["trust"], 72.0)
	_panels._cell(row, "%d" % n["treaties"].size() if not n["treaties"].is_empty() else "none", 50.0, DIM_TEXT)
	var note := PackedStringArray()
	if n["their_sanction"] > 0:
		note.append("sanctions on you")
	if n["our_sanction"] > 0:
		note.append("under your sanctions")
	if n["breach_known"]:
		note.append("breaks a treaty")
	_panels._cell(row, ", ".join(note), 190.0, BAD if n["breach_known"] or n["their_sanction"] > 0 else DIM_TEXT)


func _tone(v: float, alert: float) -> Color:
	return BAD if v < alert else TEXT


func _relation_word(v: float) -> String:
	var word := "hostile"
	for step in [[-40.0, "cool"], [0.0, "correct"], [30.0, "good"], [60.0, "friendly"]]:
		if v >= step[0]:
			word = step[1]
	return "%s (%+.0f)" % [word, v]


func _detail(body: VBoxContainer, n: Dictionary) -> void:
	body.add_child(HSeparator.new())
	_panels._label(body, n["name"], 18)
	_panels._label(body, n["position"], 12, TEXT, true)
	for key in [["their_sanction", "Its trade sanctions against you last %d more seasons."], ["our_sanction", "Your sanctions against it last %d more seasons."]]:
		if n[key[0]] > 0:
			_panels._label(body, key[1] % n[key[0]], 12, BAD if key[0] == "their_sanction" else TEXT, true)
	if not n["treaties"].is_empty():
		_panels._label(body, "Treaties in force", 15)
		for t in n["treaties"]:
			_treaty(body, n, t)
	_panels._label(body, "Treaties you can propose", 15)
	if n["offers"].is_empty():
		_panels._label(body, "None: every treaty that can act here is in force.", 12, DIM_TEXT, true)
	else:
		_payment_row(body, n)
		for o in n["offers"]:
			_offer(body, n, o)
	if not n["not_here"].is_empty():
		# One line for treaties that share a reason.
		var by_reason := {}
		for x in n["not_here"]:
			if not by_reason.has(x["why"]):
				by_reason[x["why"]] = PackedStringArray()
			by_reason[x["why"]].append(x["name"].to_lower())
		for why in by_reason:
			_panels._label(body, "Not possible here: %s (%s)." % ["; ".join(by_reason[why]), why], 11, DIM_TEXT, true)
	_steps(body, n)


func _treaty(body: VBoxContainer, n: Dictionary, t: Dictionary) -> void:
	var row: HBoxContainer = _panels._row(body)
	var name: Label = _panels._cell(row, t["name"], 220.0)
	name.tooltip_text = Style.units(t["explain"])
	name.mouse_filter = Control.MOUSE_FILTER_STOP
	_panels._cell(row, "until %d" % t["until_year"], 80.0, DIM_TEXT)
	var step := {"kind": "withdraw", "neighbour": n["id"], "treaty": t["id"]}
	if t["leaving"]:
		_panels._button(row, "Stay in the treaty", func(): _undo(step))
	else:
		var b: Button = _panels._button(row, "Leave", func(): _do(step))
		b.theme_type_variation = "QuietButton"
		b.tooltip_text = "Leaving costs at once: %s." % _change(n["withdrawal"])
	for side in [[n["name"], t["neighbour"], t["neighbour_breach"]], ["You", t["player"], t["player_breach"]]]:
		var text := ""
		var you: bool = side[0] == "You"
		match side[1]:
			"keeps": text = "%s %s it." % [side[0], "keep" if you else "keeps"]
			"new": text = "%s: nothing to judge before the end of the season." % side[0]
			"breaks": text = "%s %s it by %.0f %%." % [side[0], "break" if you else "breaks", 100.0 * side[2]]
			"unknown": text = "Whether %s keep%s it is not known. %s" % [side[0].replace("You", "you"), "" if you else "s", t["to_know"] if not you else "Build a station where the river leaves the country to see it."]
		if text != "":
			_panels._label(body, text, 12, BAD if side[1] == "breaks" else DIM_TEXT, true)


func _payment_row(body: VBoxContainer, n: Dictionary) -> void:
	var row: HBoxContainer = _panels._row(body)
	_panels._cell(row, "Side payment with the proposal", 220.0)
	var slider := HSlider.new()
	slider.max_value = MAX_PAYMENT
	slider.step = 0.5
	slider.value = _payment
	slider.custom_minimum_size = Vector2(200, 20)
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(slider)
	var text: Label = _panels._label(row, "", 12, TEXT)
	var show := func(): text.text = Style.units("none" if _payment <= 0.0 else "%s, paid only if it signs" % _panels.controller.meur(_payment))
	show.call()
	slider.value_changed.connect(func(v: float):
		_payment = v
		show.call()
		for o in n["offers"]:
			var l: Label = body.find_child("Chance_" + o["id"], true, false)
			if l != null and not o["planned"]:
				l.text = _chance(api.treaty_chance(n["id"], o["id"], v)))


func _chance(c: float) -> String:
	return Style.units("chance %.0f %%" % (100.0 * c))


func _offer(body: VBoxContainer, n: Dictionary, o: Dictionary) -> void:
	var row: HBoxContainer = _panels._row(body)
	_panels._cell(row, o["name"], 220.0)
	var chance: float = o["chance"] if o["planned"] else api.treaty_chance(n["id"], o["id"], _payment)
	var l: Label = _panels._cell(row, _chance(chance), 110.0)
	l.name = "Chance_" + o["id"]
	var step := {"kind": "propose", "neighbour": n["id"], "treaty": o["id"], "meur": _payment}
	if o["planned"]:
		var with := "" if o["payment_meur"] <= 0.0 else " with %s" % _panels.controller.meur(o["payment_meur"])
		_panels._button(row, "Proposed%s (cancel)" % with, func(): _undo(step))
	else:
		_panels._button(row, "Propose", func():
			step["meur"] = _payment
			_do(step))
	_panels._label(body, "%s %s" % [o["explain"], o["duty"]], 12, DIM_TEXT, true)
	if o["warning"] != "":
		_panels._label(body, o["warning"], 12, BAD, true)
	var good := PackedStringArray()
	var bad := PackedStringArray()
	for r in o["reasons"]:
		(good if r["points"] > 0.0 else bad).append(r["text"])
	var why := PackedStringArray()
	if not good.is_empty():
		why.append("Speaks for it: %s." % ", ".join(good))
	if not bad.is_empty():
		why.append("Speaks against it: %s." % ", ".join(bad))
	_panels._label(body, " ".join(why), 12, DIM_TEXT, true)


func _steps(body: VBoxContainer, n: Dictionary) -> void:
	_panels._label(body, "Other steps", 15)
	var id: String = n["id"]
	# Payment without a treaty.
	var row: HBoxContainer = _panels._row(body)
	_panels._cell(row, "Payment to improve relations", 220.0)
	var pay := {"kind": "pay", "neighbour": id}
	if n["payment_meur"] > 0.0:
		_panels._button(row, "%s ordered (cancel)" % _panels.controller.meur(n["payment_meur"]), func(): _undo(pay))
	else:
		for meur in [5.0, 20.0, 50.0]:
			var b: Button = _panels._button(row, _panels.controller.meur(meur), func():
				pay["meur"] = meur
				_do(pay))
			b.tooltip_text = "Relations %+.1f points." % api.payment_effect(id, meur)
	# Complaint.
	row = _panels._row(body)
	_panels._cell(row, "Complaint about a broken treaty", 220.0)
	var complaint := {"kind": "complain", "neighbour": id}
	var note := ""
	if n["complaint_planned"]:
		_panels._button(row, "Ordered (cancel)", func(): _undo(complaint))
	elif n["breach_known"]:
		_panels._button(row, "Complain", func(): _do(complaint))
		note = "You can prove it: the breach stops with a chance of %.0f %%. It costs: %s." % [100.0 * n["complaint_stops"], _change(n["complaint"])]
	elif n["treaties"].is_empty():
		note = "There is no treaty to break."
	else:
		_panels._button(row, "Complain without proof", func(): _do(complaint))
		note = "You cannot prove a breach; it would be dismissed: %s." % _change(n["complaint"])
	_note(row, note)
	# Sanction.
	row = _panels._row(body)
	_panels._cell(row, "Trade sanctions for a year", 220.0)
	var sanction := {"kind": "sanction", "neighbour": id}
	if n["sanction_planned"]:
		_panels._button(row, "Ordered (cancel)", func(): _undo(sanction))
	elif n["our_sanction"] > 0:
		_note(row, "In force.")
	else:
		_panels._button(row, "Impose", func(): _do(sanction))
		_note(row, "They hurt both sides: %s." % _change(n["sanction"]))


func _note(row: HBoxContainer, text: String) -> void:
	if text == "":
		return
	var l: Label = _panels._label(row, text, 12, DIM_TEXT, true)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL


## The changes of a step in words: "relations -15, trust -5".
func _change(c: Dictionary) -> String:
	var out := PackedStringArray()
	for k in [["relation", "relations %+.0f"], ["trust", "trust %+.0f"], ["credibility", "credibility at home %+.0f"], ["standing", "standing in the world %+.0f"]]:
		if absf(c[k[0]]) >= 0.5:
			out.append(k[1] % c[k[0]])
	if absf(c["gdp"]) >= 0.00005:
		out.append("output of your economy %+.2f %%" % (100.0 * c["gdp"]))
	return ", ".join(out) if not out.is_empty() else "nothing at once"


func _do(step: Dictionary) -> void:
	var err: String = api.plan_diplomacy(step)
	if err != "":
		push_warning(err)
	Audio.cue("stamp" if err == "" else "warn")
	_panels.refresh()


func _undo(step: Dictionary) -> void:
	api.unplan_diplomacy(step)
	_panels.refresh()
