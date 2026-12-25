extends CanvasLayer
## Licence screen: asks for the licence key of this copy of the game (licence.gd). Shown by main.gd before
## anything else when the game needs a key and no stored one is valid; with UPSTREAM_SCREENSHOT the screen is
## saved and the game quits.

## A valid key was entered and kept.
signal accepted

const Style := preload("res://scripts/style.gd")
const Licence := preload("res://scripts/licence.gd")
const InkBox := preload("res://scripts/ink_box.gd")
const WIDTH := 620

var _field: TextEdit
var _note: Label


## Builds the screen. `stored` is the result of `Licence.activate_stored()`: its refusal is shown at once
## (a key that has expired), {} leaves the note empty.
func setup(stored: Dictionary) -> void:
	layer = Style.LAYER_LOADING
	var back := ColorRect.new()
	back.color = Style.PAPER
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(back)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(centre)
	var page := VBoxContainer.new()
	page.custom_minimum_size = Vector2(WIDTH, 0)
	page.add_theme_constant_override("separation", Style.SPACE_2)
	centre.add_child(page)
	Style.text(page, "A game about water", "kicker")
	Style.text(page, "Upstream", "display")
	Style.rule(page, 2.2, Style.INK)
	Style.gap(page, Style.SPACE_2)
	Style.text(page, "Licence key", "title")
	Style.text(page, "This copy of the game opens with a personal licence key. Paste the key you received and press Unlock.", "body", true)
	_field = TextEdit.new()
	_field.custom_minimum_size = Vector2(WIDTH, 120)
	_field.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	_field.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	# The theme has no text area: the box of its one-line field (style.gd, LineEdit) and the text font.
	for box in ["normal", "focus", "read_only"]:
		_field.add_theme_stylebox_override(box, Style.ink_box(Style.PAPER, Style.INK if box == "focus" else Style.INK_3, 1.2 if box == "focus" else 0.9, InkBox.Edge.ALL, 6))
	_field.add_theme_font_override("font", Style.font("sans"))
	_field.add_theme_font_size_override("font_size", 14)
	for colour in ["font_color", "caret_color"]:
		_field.add_theme_color_override(colour, Style.INK)
	page.add_child(_field)
	_note = Style.text(page, Licence.message(stored), "small", true, Style.ALERT)
	var row := HBoxContainer.new()
	row.alignment = BoxContainer.ALIGNMENT_END
	row.add_theme_constant_override("separation", Style.SPACE_2)
	page.add_child(row)
	var quit := Button.new()
	quit.text = "Quit"
	quit.pressed.connect(func(): get_tree().quit(0))
	row.add_child(quit)
	var unlock := Button.new()
	unlock.text = "Unlock"
	unlock.theme_type_variation = "PrimaryButton"
	unlock.custom_minimum_size = Vector2(110, 0)
	unlock.pressed.connect(submit)
	row.add_child(unlock)
	_field.grab_focus.call_deferred()


## Checks the text of the field: a valid key ends the screen, a refused one says why.
func submit() -> void:
	var result := Licence.activate(_field.text)
	if result["ok"]:
		accepted.emit()
		queue_free()
		return
	_note.text = Licence.message(result)


## For the checks: the text of the field and the note under it.
func set_key(text: String) -> void:
	_field.text = text


func note() -> String:
	return _note.text
