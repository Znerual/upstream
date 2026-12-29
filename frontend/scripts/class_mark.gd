extends RefCounted
## The mark of a feature of class B or C (docs/design/feature-classes.md): "From the record" for figures without a model behind them,
## "Untested range" for a value that the game takes from comparable cases and that no test has confirmed. Two more kinds are for older
## rules only: "Estimate, fewer than five cases" (E) and "Failed its test" (F). Any view puts it beside the
## figure with `ClassMark.add(parent, "id")`. The tooltip says what the class means, with the range and the number of cases; a click
## opens a note with the cases, the way a value is drawn and the source. All of it comes from `regions/common/feature_classes.toml`.
## A test (feature_classes.rs) holds the table and the calls in the scripts together, so the id stands in the call as a plain string.

const Style := preload("res://scripts/style.gd")
const Native := preload("res://scripts/native.gd")

const MARK_WORDS := {"B": "From the record", "C": "Untested range", "E": "Estimate, fewer than five cases", "F": "Failed its test"}
const SHOWN := "A record, shown without a model behind it. It changes nothing in the game."
const USED := "A record without a model behind it. The game works with these figures as they are."
const RANGE := "The game assumes a value between %s and %s %s, from %d comparable cases. No test on unseen data has confirmed it."
const RANGE_SHOWN := "The comparable cases lie between %s and %s %s; there are %d of them. No test on unseen data has confirmed the range, and it changes nothing in the game."
const ESTIMATE := "An estimate that rests on fewer than five comparable cases. The game works with it, because leaving it out would be less true."
const FAILED := "This rule failed its test on unseen data. The game works with it all the same, because no better rule was found."
const YEARS := "Years of the record: %s."
const CASES := "Cases: %d %s."
const SOURCE := "Source: %s."
const CLICK := "Click: cases and source"
const OLDER := ["E", "F"]
const WIDTH := 420.0
const EDGE := 8.0  # pixels kept free between the note and the edge of the window
const OUTSIDE := Vector2(-5000.0, 0.0)

static var _features := {}  # id -> entry of the table


static func feature(id: String) -> Dictionary:
	if _features.is_empty():
		for f in Native.make("UpstreamFeatures").table():
			_features[f["id"]] = f
	return _features[id]


## The mark of the feature `id` as the last child of `parent`.
static func add(parent: Control, id: String) -> Button:
	var f := feature(id)
	var b := Button.new()
	b.name = "ClassMark"
	b.set_meta("feature", id)
	b.theme_type_variation = "LinkLikeButton"
	b.text = MARK_WORDS[f["class"]]
	b.tooltip_text = "%s\n%s" % [meaning(f), CLICK]
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", 12)
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.pressed.connect(open.bind(b))
	parent.add_child(b)
	return b


## What the class of a feature says about its figure.
static func meaning(f: Dictionary) -> String:
	if f["class"] == "B":
		return USED if f["acts"] else SHOWN
	if f["class"] in OLDER:
		return "%s\n%s" % [ESTIMATE if f["class"] == "E" else FAILED, f["because"]]
	var text: String = (RANGE if f["acts"] else RANGE_SHOWN) % [number(f["low"]), number(f["high"]), f["unit"], f["cases"]]
	return text if f["because"] == "" else "%s\n%s" % [text, f["because"]]


## The sentences of the note behind the mark.
static func note(f: Dictionary) -> PackedStringArray:
	var out := PackedStringArray([meaning(f), f["what"]])
	if f["class"] == "B":
		out.append(YEARS % f["years"])
	elif f["class"] == "C":
		out.append(f["draw"])
		out.append(CASES % [f["cases"], f["cases_are"]])
	out.append(SOURCE % f["source"])
	return out


## Opens the note below the mark; Escape or a click beside it closes it.
static func open(mark: Button) -> PopupPanel:
	var f := feature(mark.get_meta("feature"))
	var popup := PopupPanel.new()
	popup.name = "ClassNote"
	popup.add_theme_stylebox_override("panel", Style.ink_box(Style.PAPER, Style.INK, 1.1, Style.InkBox.Edge.ALL, 10))
	mark.add_child(popup)
	var box := VBoxContainer.new()
	box.custom_minimum_size = Vector2(WIDTH, 0)
	box.add_theme_constant_override("separation", Style.SPACE_1)
	popup.add_child(box)
	Style.text(box, MARK_WORDS[f["class"]], "kicker")
	Style.text(box, f["name"], "title", true)
	for text in note(f):
		Style.text(box, text, "small", true)
	for label in box.get_children():
		label.custom_minimum_size = Vector2(WIDTH, 0)
	popup.popup_hide.connect(popup.queue_free)
	popup.popup(Rect2i(Vector2i(OUTSIDE), Vector2i.ZERO))
	_place(popup, mark)
	return popup


## Moves the note below its mark and into the window. A wrapped text knows its height only one frame after it has its width, so the note
## waits outside the window until then.
static func _place(popup: PopupPanel, mark: Button) -> void:
	await mark.get_tree().process_frame
	if not is_instance_valid(popup) or popup.is_queued_for_deletion():
		return
	popup.reset_size()
	var at := mark.get_global_transform_with_canvas() * Vector2(0.0, mark.size.y + 2.0)
	var room := mark.get_viewport_rect().size - Vector2(popup.size) - Vector2(EDGE, EDGE)
	popup.position = Vector2i(at.min(room).max(Vector2(EDGE, EDGE)))


## 0.6, 5, 14: a decimal only where there is one.
static func number(v: float) -> String:
	return "%d" % int(v) if is_equal_approx(v, roundf(v)) else "%.1f" % v
