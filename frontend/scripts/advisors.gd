extends RefCounted
## The advisors in the season report (docs/modules/explain.md): what they say about the season
## without being asked (none, one or two who contradict each other), all five on request, and the
## switch. Rules and sentences: regions/common/advisors.toml; evaluation: explain/advisors.rs.

const Style := preload("res://scripts/style.gd")
const Words := preload("res://scripts/explain_words.gd")

const TEXTS := {
	"title": "Your advisors",
	"ask": "Ask all five advisors",
	"hide": "Hide the advisors",
	"silent": "Nobody asked to speak this season.",
	"off": "They speak only when you ask.",
	"switch": "Advisors may speak without being asked",
	"show": "Show on the map",
	"window": "Open the window",
	"window:research": "Open Research",
	"window:law": "Open Law",
	"window:supply": "Open Supply",
	"window:budget": "Open Budget",
	"window:energy": "Open Energy",
	"window:food": "Open Food",
	"window:health": "Open Health",
	"law": "Open the law",
	"tool": "Go to the order",
	"cause": "Follow the causes",
	"view": "Show the map view",
	"climate": "Open the climate window",
}

var api
var explain  # explain.gd
var asked := false  # all five are shown


func _init(p_api, p_explain) -> void:
	api = p_api
	explain = p_explain


## Adds the section to the season report; `changed` redraws the report.
func fill(parent: Control, changed: Callable) -> void:
	var on: bool = api.advisors_enabled()
	var list: Array = api.advisors_council() if asked else api.advisors_said()
	Style.gap(parent, Style.SPACE_2)
	Style.text(parent, TEXTS["title"], "kicker")
	Style.rule(parent, Style.HAIRLINE, Style.INK)
	if list.is_empty():
		Style.text(parent, TEXTS["silent"] if on else TEXTS["off"], "small", true)
	for a in list:
		_voice(parent, a)
	var ask := _link(parent, TEXTS["hide"] if asked else TEXTS["ask"], func():
		asked = not asked
		changed.call_deferred())
	ask.name = "AskAdvisors"
	if asked:
		var box := CheckBox.new()
		box.text = TEXTS["switch"]
		box.button_pressed = on
		box.toggled.connect(func(value: bool):
			api.set_advisors_enabled(value)
			changed.call_deferred())
		parent.add_child(box)


func _voice(parent: Control, a: Dictionary) -> void:
	var quiet: bool = a["rule"] == ""
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", Style.ink_box(Color.TRANSPARENT, Style.RULE if quiet else Style.INK_2, 1.4, Style.InkBox.Edge.LEFT, Style.SPACE_2))
	parent.add_child(panel)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 0)
	panel.add_child(box)
	Style.text(box, a["name"], "kicker")
	Style.text(box, "“%s”" % Words.places(a["text"], explain.sites), "story", true, Style.INK_2 if quiet else Style.INK)
	var target: String = a["open"]
	var units: PackedInt32Array = a["units"]
	if quiet:
		return
	var row := HFlowContainer.new()
	row.add_theme_constant_override("h_separation", Style.SPACE_3)
	box.add_child(row)
	if not units.is_empty():
		_link(row, TEXTS["show"], func(): explain.focus_requested.emit(units, a["name"], ""))
	if target != "":
		_link(row, TEXTS.get(target, TEXTS.get(target.get_slice(":", 0), TEXTS["window"])), func(): explain.open_target(target, units))


func _link(parent: Control, text: String, callback: Callable) -> Button:
	var b := Button.new()
	b.theme_type_variation = "LinkLikeButton"
	b.text = text
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	b.pressed.connect(callback)
	parent.add_child(b)
	return b
