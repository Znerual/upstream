extends VBoxContainer
## New game: the player's party, where the voter model holds the elections (docs/modules/politics-voters.md, section 17). The player leads
## a party of the record, splits from one or founds a new one. All figures come from `UpstreamActions.party_choices`; mode_screen.gd puts
## the choice into the dictionary of `UpstreamActions.configure_run` (`party`, `party_name`).
##
## Environment variable (screenshots): UPSTREAM_PARTY=CAMP|split:CAMP|outside[=NAME]  the choice when the page opens; in an automated run
##   without the page mode_screen.gd passes it on

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const ENV_VAR := "UPSTREAM_PARTY"
const LIST_WIDTH := 330.0
const NAME_WIDTH := 240.0
const NAME_LENGTH := 30

var _info := {}
var _ids: Array[String] = []
var _list: OptionButton
var _name: LineEdit
var _note: Label
## Kept while the pages of New game change.
var _state := {}


## `state` holds `party` and `party_name` between two openings of the page.
func setup(info: Dictionary, state: Dictionary) -> void:
	_info = info
	_state = state
	for p in _info["parties"]:
		Language.add_names(PackedStringArray([p["name"], p["long"], p["leader"]]))
	add_theme_constant_override("separation", Style.SPACE_1)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	add_child(row)
	Style.text(row, "Your party", "label").size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_list = OptionButton.new()
	_list.name = "Party"
	_list.custom_minimum_size = Vector2(LIST_WIDTH, 0)
	row.add_child(_list)
	for p in _info["parties"]:
		_add(p["id"], "%s, %d seats, in government" % [p["name"], p["seats"]] if p["governs"] else "%s, %d seats, in opposition" % [p["name"], p["seats"]])
	for p in _info["parties"]:
		_add("split:" + p["id"], "New party, split from %s" % p["name"])
	_add("outside", "New party, founded outside parliament")
	_name = LineEdit.new()
	_name.name = "PartyName"
	_name.placeholder_text = "Name of the party"
	_name.max_length = NAME_LENGTH
	_name.custom_minimum_size = Vector2(NAME_WIDTH, 0)
	row.add_child(_name)
	_note = Style.text(self, "", "small", true)
	if _state.is_empty():
		var asked := from_env()
		_state["party"] = asked.get("party", _head())
		_state["party_name"] = asked.get("party_name", "")
	_list.select(maxi(_ids.find(_state["party"]), 0))
	_name.text = _state["party_name"]
	_list.item_selected.connect(func(i):
		_state["party"] = _ids[i]
		_show())
	_name.text_changed.connect(func(t): _state["party_name"] = t)
	_show()


## The choice of the environment as keys of `configure_run`; empty without one.
static func from_env() -> Dictionary:
	var value := OS.get_environment(ENV_VAR)
	if value == "":
		return {}
	return {"party": value.get_slice("=", 0), "party_name": value.get_slice("=", 1) if "=" in value else ""}


func _add(id: String, text: String) -> void:
	_list.add_item(text)
	_ids.append(id)


## The party that governs with the most seats: the start without a choice.
func _head() -> String:
	for p in _info["parties"]:
		if p["governs"]:
			return p["id"]
	return _ids[0]


func _party(id: String) -> Dictionary:
	for p in _info["parties"]:
		if p["id"] == id:
			return p
	return {}


func _show() -> void:
	var id: String = _state["party"]
	var new := id == "outside" or id.begins_with("split:")
	_name.visible = new
	_note.add_theme_color_override("font_color", Style.INK_2)
	if id == "outside":
		_note.text = "You begin in opposition without a seat. The chance to win seats at the first election is %s, as the record has it: there is no bonus for you." % _chance(_info["outside"])
	elif new:
		var p := _party(id.get_slice(":", 1))
		_note.text = "Some deputies of %s leave the party with you, and you begin in opposition. The chance to win seats at the first election is %s, as after the splits of the record." % [p["name"], _chance(p["split"])]
	else:
		var p := _party(id)
		var words := "%s: %.1f percent at the last election." % [p["long"], p["share"]]
		if p["leader"] != "":
			words = "%s: %.1f percent at the last election, led by %s." % [p["long"], p["share"], p["leader"]]
		_note.text = words + (" " + _role(p))


static func _role(p: Dictionary) -> String:
	return "You begin in government." if p["governs"] else "You begin in opposition: the government runs the water administration, you propose laws and campaign."


static func _chance(x: float) -> String:
	return "below 1 percent" if x < 0.01 else "%.0f percent" % (100.0 * x)


## The keys for `configure_run`.
func choice() -> Dictionary:
	return {"party": _state["party"], "party_name": _name.text}


## Says why the choice cannot stand and returns whether it can. `refused` is the answer of `UpstreamActions.party_refused`.
func accept(refused: String) -> bool:
	if refused == "":
		return true
	_note.text = "This does not work: %s." % refused
	_note.add_theme_color_override("font_color", Style.CAUTION)
	_name.grab_focus()
	return false
