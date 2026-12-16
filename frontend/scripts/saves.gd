extends Node
## Saving and loading in the running game: the window with the saved campaigns (top bar, Saves),
## quick save (F5) and quick load (F9), and the automatic save at the start of every year. The
## files are in save_store.gd, the list in save_list.gd. Saving takes the state at once and writes
## it on another thread; a short notice on the map says when it is done. Loading restarts the
## scene with the save (main.gd `load_save`).
##
## Automated runs do not save by themselves; UPSTREAM_AUTOSAVE=1 switches it on there.

signal load_requested(path: String, dir: String)

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const Store := preload("res://scripts/save_store.gd")
const SaveList := preload("res://scripts/save_list.gd")
const MapDetail := preload("res://scripts/map_detail.gd")

const AUTOSAVE_ENV := "UPSTREAM_AUTOSAVE"
const NOTICE_S := 4.0

var api  # UpstreamActions
var sim  # UpstreamSim
var layout  # layout.gd
var package_dir := ""
var catchment := ""
## Returns the state of the interface to keep in the save (main.gd `interface_state`).
var collect: Callable

var _window: PanelContainer
var _title: Label
var _tabs := {}  # mode -> Button
var _new_row: HBoxContainer
var _name_edit: LineEdit
var _scroll: ScrollContainer
var _list
var _note: Label  # last result, at the foot of the window
var _notice: PanelContainer
var _notice_label: Label
var _notice_until := 0
var _pending := ""  # words for the notice once the running write has finished
var _year := 0
var _autosave := false


func setup(p_api, p_sim, p_layout, p_dir: String, p_catchment: String, p_collect: Callable) -> void:
	api = p_api
	sim = p_sim
	layout = p_layout
	package_dir = p_dir
	catchment = p_catchment
	collect = p_collect
	_year = sim.current_year()
	_autosave = MapDetail.interactive() or OS.get_environment(AUTOSAVE_ENV) == "1"
	_build_window()
	_build_notice()
	var group: HBoxContainer = layout.add_top_group(6)
	var button := Button.new()
	button.text = "Saves"
	button.tooltip_text = "Save the campaign or load another one (F5 quick save, F9 quick load)"
	button.pressed.connect(toggle)
	group.add_child(button)


func _build_window() -> void:
	_window = layout.add_window(Vector2(720, 560), Style.PAPER)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", Style.SPACE_2)
	_window.add_child(outer)
	var header := HBoxContainer.new()
	header.add_theme_constant_override("separation", Style.SPACE_2)
	outer.add_child(header)
	_title = Style.text(header, "Saves", "headline")
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var group := ButtonGroup.new()
	for pair in [["save", "Save"], ["load", "Load"]]:
		var tab := Button.new()
		tab.text = pair[1]
		tab.toggle_mode = true
		tab.button_group = group
		tab.theme_type_variation = "QuietButton"
		tab.pressed.connect(open.bind(pair[0]))
		header.add_child(tab)
		_tabs[pair[0]] = tab
	var close_button := Button.new()
	close_button.text = "Close"
	close_button.pressed.connect(close)
	header.add_child(close_button)
	Style.rule(outer)
	_new_row = HBoxContainer.new()
	_new_row.add_theme_constant_override("separation", Style.SPACE_2)
	outer.add_child(_new_row)
	_name_edit = LineEdit.new()
	_name_edit.max_length = 60
	_name_edit.placeholder_text = "Name of the save"
	_name_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_name_edit.text_submitted.connect(func(_text): _save_new())
	_new_row.add_child(_name_edit)
	var save := Button.new()
	save.text = "Save"
	save.theme_type_variation = "PrimaryButton"
	save.pressed.connect(_save_new)
	_new_row.add_child(save)
	_list = SaveList.new()
	_scroll = _list.scrolling()
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	outer.add_child(_scroll)
	_list.package_dir = package_dir
	_list.running = true
	_list.load_chosen.connect(func(path: String, dir: String): load_requested.emit(path, dir))
	_list.overwrite_chosen.connect(func(e: Dictionary): _save_to(e["path"], e["label"]))
	_note = Style.text(outer, "", "small", true)


func _build_notice() -> void:
	_notice = PanelContainer.new()
	_notice.add_theme_stylebox_override("panel", Style.panel_box(Style.PAPER, Style.SPACE_2))
	_notice.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	_notice.visible = false
	layout.top_slot.add_child(_notice)
	_notice_label = Style.text(_notice, "", "body")


func toggle() -> void:
	if _window.visible:
		close()
	else:
		open("save")


## Opens the window to save or to load.
func open(mode: String) -> void:
	_tabs[mode].set_pressed_no_signal(true)
	_tabs["load" if mode == "save" else "save"].set_pressed_no_signal(false)
	_title.text = "Save the campaign" if mode == "save" else "Load a campaign"
	_new_row.visible = mode == "save"
	_name_edit.text = Language.text(layout.season_name(sim.current_season(), sim.current_year(), sim.current_date()))
	_note.text = "The map, the state of the country, works under construction and your open plan are kept." if mode == "save" else ""
	_list.mode = mode
	_list.fill()
	_scroll.scroll_vertical = 0
	_window.visible = true


func close() -> void:
	_window.visible = false


func is_open() -> bool:
	return _window.visible


func _save_new() -> void:
	var label := _name_edit.text.strip_edges()
	if label == "":
		_note.text = "Give the save a name first."
		return
	# A name that is taken asks before it replaces the older save.
	for e in Store.list(package_dir):
		if e["kind"] == "named" and e["ok"] and e["label"] == label and e["package"] == package_dir.get_file():
			_list._ask_overwrite(_list._cards[e["path"]][0], e)
			_scroll.ensure_control_visible(_list._cards[e["path"]][0])
			return
	_save_to(Store.new_path(), label)


func _save_to(path: String, label: String) -> void:
	# The window shows the new file, so it waits for it.
	var err := _write(path, label, true)
	_list.fill()
	_note.text = "Saved as \"%s\"." % label if err == "" else "Not saved: %s" % err


## Saves to `path`; returns "" or the error. Without `wait` the notice follows.
func _write(path: String, label: String, wait: bool) -> String:
	return api.save_campaign(path, label, catchment, Marshalls.variant_to_base64(collect.call()), wait)


## Mode of the run: campaign, scenario or sandbox.
func _mode() -> String:
	return api.run_status().get("mode", "campaign")


func quick_save() -> void:
	_in_background(Store.quick_path(package_dir, _mode()), "Quick save", "Quick save written (F9 loads it)")


func quick_load() -> void:
	var path := Store.quick_path(package_dir, _mode())
	if not FileAccess.file_exists(path):
		notice("There is no quick save of this map yet. F5 makes one.")
		return
	open("load")
	_list.ask_load(path)
	_scroll.ensure_control_visible.call_deferred(_list._cards[path][0])


## After every season: the automatic save when a new year begins.
func season_played() -> void:
	if sim.current_year() == _year:
		return
	_year = sim.current_year()
	if _autosave:
		# The rotation looks at the files, so the save before has to be on the disk.
		while api.save_result()["busy"]:
			OS.delay_msec(5)
		_in_background(Store.auto_path(package_dir, _mode()), "Automatic save", "Saved automatically")


func _in_background(path: String, label: String, words: String) -> void:
	var err := _write(path, label, false)
	if err != "":
		notice("Not saved: %s" % err)
		return
	_pending = words


## Words on the map for a few seconds.
func notice(words: String) -> void:
	_notice_label.text = words
	_notice.visible = true
	_notice_until = Time.get_ticks_msec() + int(1000.0 * NOTICE_S)


func _process(_delta: float) -> void:
	if _pending != "":
		var r: Dictionary = api.save_result()
		if not r["busy"]:
			notice(_pending if r["ok"] else "Not saved: %s" % r["error"])
			_pending = ""
	if _notice.visible and Time.get_ticks_msec() > _notice_until:
		_notice.visible = false


func _unhandled_key_input(event: InputEvent) -> void:
	if not event.is_pressed() or event.is_echo() or not event is InputEventKey:
		return
	match (event as InputEventKey).keycode:
		KEY_F5:
			quick_save()
		KEY_F9:
			quick_load()
		KEY_ESCAPE:
			if not is_open():
				return
			close()
		_:
			return
	get_viewport().set_input_as_handled()
