extends CanvasLayer
## Start screen: continue the newest save, start a new campaign on the map the game was started
## with, or load another save. Shown in interactive games (MapDetail.interactive), before anything
## is loaded; UPSTREAM_START=1 shows it in automated runs (with UPSTREAM_SCREENSHOT the screen is
## saved and the game quits), UPSTREAM_START=0 skips it.

## `path` is the save to load with the package in `dir`; "" starts a new campaign.
signal decided(path: String, dir: String)

const Style := preload("res://scripts/style.gd")
const Store := preload("res://scripts/save_store.gd")
const SaveList := preload("res://scripts/save_list.gd")
const MapDetail := preload("res://scripts/map_detail.gd")
const ENV_VAR := "UPSTREAM_START"

var _menu: VBoxContainer
var _load_box: VBoxContainer
var _list


static func wanted() -> bool:
	var flag := OS.get_environment(ENV_VAR)
	if flag != "":
		return flag != "0"
	return MapDetail.interactive() and OS.get_environment(MapDetail.ENV_VAR) != "ask"


## Builds the screen for the package in `dir` titled `title`.
func setup(title: String, dir: String) -> void:
	layer = Style.LAYER_LOADING
	var back := ColorRect.new()
	back.color = Style.PAPER
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(back)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(centre)
	var page := VBoxContainer.new()
	page.custom_minimum_size = Vector2(620, 0)
	page.add_theme_constant_override("separation", Style.SPACE_2)
	centre.add_child(page)
	Style.text(page, "A game about water", "kicker")
	Style.text(page, "Upstream", "display")
	Style.rule(page, 2.2, Style.INK)
	Style.gap(page, Style.SPACE_2)
	_menu = VBoxContainer.new()
	_menu.add_theme_constant_override("separation", Style.SPACE_2)
	page.add_child(_menu)
	var entries: Array = Store.list(dir)
	var newest := Store.latest(entries)
	if not newest.is_empty():
		_card("Continue", Store.summary(newest), "Continue", "PrimaryButton", func(): _continue(newest))
	_card("New campaign", "%s, from the first season of the record." % title, "Start", "PrimaryButton" if newest.is_empty() else "", func(): _decide("", dir))
	if not entries.is_empty():
		_card("Load a campaign", "%d saved %s." % [entries.size(), "campaign" if entries.size() == 1 else "campaigns"], "Choose", "", show_saves)
	_load_box = VBoxContainer.new()
	_load_box.add_theme_constant_override("separation", Style.SPACE_2)
	_load_box.visible = false
	page.add_child(_load_box)
	var header := HBoxContainer.new()
	_load_box.add_child(header)
	Style.text(header, "Load a campaign", "title").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var back_button := Button.new()
	back_button.text = "Back"
	back_button.pressed.connect(show_menu)
	header.add_child(back_button)
	_list = SaveList.new()
	var scroll: ScrollContainer = _list.scrolling()
	scroll.custom_minimum_size = Vector2(620, 420)
	_load_box.add_child(scroll)
	_list.package_dir = dir
	_list.load_chosen.connect(_decide)


func _card(title: String, line: String, action: String, kind: String, callback: Callable) -> void:
	var card := PanelContainer.new()
	card.add_theme_stylebox_override("panel", Style.ink_box(Style.PAPER_PANEL, Style.INK_3, 1.2, 0, Style.SPACE_3))
	_menu.add_child(card)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	card.add_child(row)
	var words := VBoxContainer.new()
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(words)
	Style.text(words, title, "title")
	Style.text(words, line, "small", true)
	var button := Button.new()
	button.text = action
	button.custom_minimum_size = Vector2(110, 0)
	if kind != "":
		button.theme_type_variation = kind
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	button.pressed.connect(callback)
	row.add_child(button)


## Continue: at once, or through the list when something has changed since the save.
func _continue(e: Dictionary) -> void:
	show_saves()
	_list.ask_load(e["path"])


func show_saves() -> void:
	_list.fill()
	_menu.visible = false
	_load_box.visible = true


func show_menu() -> void:
	_load_box.visible = false
	_menu.visible = true


func _decide(path: String, dir: String) -> void:
	decided.emit(path, dir)
	queue_free()
