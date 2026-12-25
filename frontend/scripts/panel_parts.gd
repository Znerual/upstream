extends RefCounted
## Parts that the panels of the map layers and the Economy window share, so that all keys and all rows of buttons look and behave the same
## (docs/ui-design.md, "Panels of the map layers"): the key of colours and signs, and the row of buttons that ends with "Hide".

const Style := preload("res://scripts/style.gd")

const HIDE := "Hide"
const HIDE_TIP := "The Escape key does the same."


## A key; its entries wrap as a whole.
static func key(parent: Control) -> HFlowContainer:
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", Style.SPACE_3)
	flow.add_theme_constant_override("v_separation", 2)
	parent.add_child(flow)
	return flow


## An entry of a key: the swatch, then its word in "small". Returns the entry, for a figure behind the word.
static func entry(in_key: Control, swatch: Control, word: String) -> HBoxContainer:
	var box := HBoxContainer.new()
	box.add_theme_constant_override("separation", 4)
	in_key.add_child(box)
	swatch.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	swatch.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(swatch)
	Style.text(box, word, "small").size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return box


## The buttons of a panel, below its content.
static func actions(parent: Control) -> HFlowContainer:
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", Style.SPACE_3)
	parent.add_child(flow)
	return flow


static func button(parent: Control, text: String, callback: Callable) -> Button:
	var b := Button.new()
	b.theme_type_variation = "LinkLikeButton"
	b.text = Style.units(text)
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", 13)
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	# The callback may fill the panel again and with it remove the button.
	b.pressed.connect(func(): callback.call_deferred())
	parent.add_child(b)
	return b


## The last button of the row.
static func hide(parent: Control, callback: Callable) -> Button:
	var b := button(parent, HIDE, callback)
	b.name = "Hide"
	b.tooltip_text = HIDE_TIP
	return b


## A wash of one colour in a pen outline.
class Wash:
	extends Control

	var color: Color

	func _init(p_color: Color) -> void:
		color = p_color
		custom_minimum_size = Vector2(26, 14)

	func _draw() -> void:
		draw_rect(Rect2(Vector2.ZERO, size), color)
		draw_rect(Rect2(Vector2.ZERO, size), Style.RULE, false, 1.0)
