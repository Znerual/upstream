extends VBoxContainer
## The list of saved campaigns, used by the save and load windows (saves.gd) and the start screen
## (start_screen.gd). Every save is a card with its name, map, season and date; its buttons load,
## overwrite or delete it. What cannot be undone asks first, inside the card. A save whose map is
## not installed or whose file is damaged says so and can only be deleted.

signal load_chosen(path: String, dir: String)
signal overwrite_chosen(entry: Dictionary)

const Style := preload("res://scripts/style.gd")
const Store := preload("res://scripts/save_store.gd")
const Actions := preload("res://scripts/actions.gd")
const Native := preload("res://scripts/native.gd")

const KIND_WORDS := {"auto": "Automatic save", "quick": "Quick save"}

var package_dir := ""
## "load" or "save" (named saves can be overwritten, the others are only shown to be loaded).
var mode := "load"
## Whether a campaign runs whose seasons since its last save would be lost by loading.
var running := false
var _cards := {}  # path -> [card, entry]


## The list in a scroll area, with room for the scroll bar beside the cards.
func scrolling() -> ScrollContainer:
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	var margin := MarginContainer.new()
	margin.add_theme_constant_override("margin_right", Style.SPACE_3)
	margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	margin.add_child(self)
	scroll.add_child(margin)
	return scroll


## Reads the folder again and shows its saves.
func fill() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	_cards.clear()
	add_theme_constant_override("separation", Style.SPACE_2)
	var entries: Array = Store.list(package_dir)
	if mode == "save":
		entries = entries.filter(func(e): return e["kind"] == "named")
	for e in entries:
		_card(e)
	if entries.is_empty():
		Style.text(self, "No saved campaign yet." if mode == "load" else "No named save yet. Give this one a name above.", "small", true)


func _card(e: Dictionary) -> void:
	var card := PanelContainer.new()
	card.add_theme_stylebox_override("panel", Style.ink_box(Style.PAPER_PANEL, Style.INK_3, 1.2, 0, Style.SPACE_3))
	add_child(card)
	_cards[e["path"]] = [card, e]
	_show_entry(card, e)


func _clear(card: PanelContainer) -> void:
	for child in card.get_children():
		card.remove_child(child)
		child.queue_free()


func _row(card: PanelContainer) -> Array:
	_clear(card)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	card.add_child(row)
	var words := VBoxContainer.new()
	words.add_theme_constant_override("separation", 0)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(words)
	return [row, words]


func _button(row: Control, label: String, callback: Callable, kind := "") -> Button:
	var b := Button.new()
	b.text = label
	if kind != "":
		b.theme_type_variation = kind
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.pressed.connect(callback)
	row.add_child(b)
	return b


func _show_entry(card: PanelContainer, e: Dictionary) -> void:
	var made := _row(card)
	var words: VBoxContainer = made[1]
	var title: String = KIND_WORDS.get(e["kind"], e["label"])
	Style.text(words, title, "title")
	Style.text(words, Store.summary(e), "small", true, Style.INK_2 if e["ok"] else Style.ALERT)
	if e["ok"] and e["dir"] == "":
		Style.text(words, "Its map is not installed here (package %s), so it cannot be loaded." % e["package"], "small", true, Style.CAUTION)
	_button(made[0], "Delete", _ask_delete.bind(card, e), "QuietButton")
	if mode == "save" and e["ok"]:
		_button(made[0], "Overwrite", _ask_overwrite.bind(card, e))
	elif e["ok"] and e["dir"] != "":
		_button(made[0], "Load", ask_load.bind(e["path"]))


## A question in the place of the card, with the answer buttons.
func _ask(card: PanelContainer, e: Dictionary, title: String, lines: PackedStringArray, yes: String, callback: Callable) -> void:
	var made := _row(card)
	Style.text(made[1], title, "title")
	for line in lines:
		Style.text(made[1], line, "small", true)
	_button(made[0], "Cancel", _show_entry.bind(card, e), "QuietButton")
	_button(made[0], yes, callback)


func _ask_delete(card: PanelContainer, e: Dictionary) -> void:
	_ask(card, e, "Delete %s?" % _name(e), ["The file is removed for good."], "Delete", func():
		DirAccess.remove_absolute(e["path"])
		fill())


func _ask_overwrite(card: PanelContainer, e: Dictionary) -> void:
	_ask(card, e, "Overwrite %s?" % _name(e), ["The campaign saved there is replaced by the running one."], "Overwrite", func(): overwrite_chosen.emit(e))


func _name(e: Dictionary) -> String:
	return "\"%s\"" % e["label"] if e["kind"] == "named" else String(KIND_WORDS[e["kind"]]).to_lower()


## Loads the save at `path`: at once, or after a question when the running campaign would be lost
## or the package, the rules or the game have changed since it was made.
func ask_load(path: String) -> void:
	if not _cards.has(path):
		return
	var card: PanelContainer = _cards[path][0]
	var e: Dictionary = _cards[path][1]
	var check: Dictionary = Native.make("UpstreamActions").check_save(path, e["dir"], Actions.regions_dir())
	if not check["ok"]:
		_ask(card, e, "This save cannot be loaded", [check["error"]], "Try again", ask_load.bind(path))
		return
	var lines := PackedStringArray()
	if running:
		lines.append("What you did in the running campaign since its last save is lost.")
	lines.append_array(check["warnings"])
	if lines.is_empty():
		load_chosen.emit(path, e["dir"])
	else:
		_ask(card, e, "Load %s?" % _name(e), lines, "Load" if check["warnings"].is_empty() else "Load anyway", func(): load_chosen.emit(path, e["dir"]))
