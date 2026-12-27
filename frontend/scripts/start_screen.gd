extends CanvasLayer
## Start screen: continue the newest save, start a new game on the map the game was started with
## (campaign, scenario or sandbox, mode_screen.gd), or load another save. Shown in interactive games (MapDetail.interactive), before anything
## is loaded; UPSTREAM_START=1 shows it in automated runs (with UPSTREAM_SCREENSHOT the screen is
## saved and the game quits), UPSTREAM_START=0 skips it.

## `path` is the save to load with the package in `dir`; "" starts a new game in the mode of
## `run_setup`.
signal decided(path: String, dir: String)

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Store := preload("res://scripts/save_store.gd")
const SaveList := preload("res://scripts/save_list.gd")
const MapDetail := preload("res://scripts/map_detail.gd")
const ModeScreen := preload("res://scripts/mode_screen.gd")
const Actions := preload("res://scripts/actions.gd")
const Native := preload("res://scripts/native.gd")
const Tutorial := preload("res://scripts/tutorial.gd")
const Licence := preload("res://scripts/licence.gd")
const ENV_VAR := "UPSTREAM_START"
const MENU_WIDTH := 620
const TOUR_TITLE := "Your first game"
const TOUR_LINE := "A guided tour in a small valley. You can leave it at any time."
const TOUR_AGAIN := "First time here? Take the guided tour in a small valley."

## Mode of the new game (`UpstreamActions.configure_run`); {} for the standard campaign.
var run_setup := {}

var _page: VBoxContainer
var _menu: VBoxContainer
var _new_box: VBoxContainer
var _modes
var _load_box: VBoxContainer
var _list


static func wanted() -> bool:
	var flag := OS.get_environment(ENV_VAR)
	if flag != "":
		return flag != "0"
	if ModeScreen.asked():
		return true
	return OS.get_environment(ModeScreen.ENV_VAR) == "" and MapDetail.interactive() and OS.get_environment(MapDetail.ENV_VAR) != "ask"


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
	_page = page
	page.custom_minimum_size = Vector2(MENU_WIDTH, 0)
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
	# The guided tour: a card of its own the first time, later under New game.
	var tour := Tutorial.package_dir(dir)
	var first_time := tour != "" and newest.is_empty() and not Tutorial.was_offered()
	if not newest.is_empty():
		_card("Continue", Store.summary(newest), "Continue", "PrimaryButton", func(): _continue(newest))
	# The map that plays (a map with several details: the remembered one).
	var map := MapDetail.resolve(dir)
	var info: Dictionary = Native.make("UpstreamActions").modes_info(map if map != "" else dir, Actions.regions_dir(), Actions.region())
	var kind := "PrimaryButton" if newest.is_empty() and not first_time else ""
	if first_time:
		_card(TOUR_TITLE, TOUR_LINE, "Start", "PrimaryButton", func(): _tour(tour))
	if info.get("available", false) and not info.has("error"):
		_card("New game", "%s: a campaign, a scenario from the record or the sandbox." % title, "Choose", kind, show_modes)
	else:
		_card("New game", "%s, from the first season of the record." % title, "Start", kind, func(): _decide("", dir))
	if not entries.is_empty():
		_card("Load a campaign", "%d saved %s." % [entries.size(), "campaign" if entries.size() == 1 else "campaigns"], "Choose", "", show_saves)
	Language.choice_into(_menu).alignment = BoxContainer.ALIGNMENT_END
	if Licence.line() != "":
		Style.text(_menu, Licence.line(), "small").horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_new_box = VBoxContainer.new()
	_new_box.add_theme_constant_override("separation", Style.SPACE_2)
	_new_box.visible = false
	page.add_child(_new_box)
	_box_header(_new_box, "New game: %s" % title)
	_modes = ModeScreen.new()
	if info.get("available", false) and not info.has("error"):
		info["parties"] = Native.make("UpstreamActions").party_choices(Actions.regions_dir(), Actions.region(), info["first_year"])
		_modes.setup(info)
	_modes.chosen.connect(func(setup_dict: Dictionary):
		run_setup = setup_dict
		_decide("", dir))
	_new_box.add_child(_modes)
	if tour != "":
		var again := Button.new()
		again.theme_type_variation = "LinkLikeButton"
		again.text = TOUR_AGAIN
		again.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		again.pressed.connect(func(): _tour(tour))
		_new_box.add_child(again)
	_load_box = VBoxContainer.new()
	_load_box.add_theme_constant_override("separation", Style.SPACE_2)
	_load_box.visible = false
	page.add_child(_load_box)
	_box_header(_load_box, "Load a campaign")
	_list = SaveList.new()
	var scroll: ScrollContainer = _list.scrolling()
	scroll.custom_minimum_size = Vector2(620, 420)
	_load_box.add_child(scroll)
	_list.package_dir = dir
	_list.load_chosen.connect(_decide)
	if ModeScreen.asked():
		show_modes()


## Title of a page behind the menu, with the way back.
func _box_header(box: VBoxContainer, title: String) -> void:
	var header := HBoxContainer.new()
	box.add_child(header)
	Style.text(header, title, "title").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var back_button := Button.new()
	back_button.text = "Back"
	back_button.pressed.connect(show_menu)
	header.add_child(back_button)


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


## A new standard game on the smallest map with the guided tour (tutorial.gd).
func _tour(dir: String) -> void:
	Tutorial.requested = true
	run_setup = {}
	_decide("", dir)


## Continue: at once, or through the list when something has changed since the save.
func _continue(e: Dictionary) -> void:
	show_saves()
	_list.ask_load(e["path"])


func show_saves() -> void:
	_list.fill()
	_show(_load_box, MENU_WIDTH)


## New game: the modes.
func show_modes(page := "") -> void:
	if page != "":
		_modes.show_page(page)
	_show(_new_box, ModeScreen.PAGE_SIZE.x)


func show_menu() -> void:
	_show(_menu, MENU_WIDTH)


func _show(box: Control, width: float) -> void:
	for b in [_menu, _new_box, _load_box]:
		b.visible = b == box
	_page.custom_minimum_size.x = width


func _decide(path: String, dir: String) -> void:
	Tutorial.set_offered()
	decided.emit(path, dir)
	queue_free()
