extends RefCounted
## Language of the interface (docs/modules/language.md): English, the language of the source texts, or
## a translation from the catalogues `res://lang/<language>/*.po`.
##
## Scripts, tables and the simulation write English. Every control translates its text when it is drawn
## (Godot's automatic translation asks the `UpstreamLanguage` of the extension, which fills the numbers
## and names of a sentence into the translated one), so a label needs nothing: write English and add the
## entry to the catalogue. Only text that no control shows (`draw_string`, a measured text, the start
## value of a text field) goes through `Language.text`.
##
## The language is, in this order: UPSTREAM_LANG (de, en), English in an automated run
## (map_detail.gd `interactive`), the choice of the player in `user://settings.cfg` (section
## `interface`, key `language`), the language of the system when it has a catalogue, English. It
## changes at once in a running game. Saves hold the English texts and do not depend on it.

const Native := preload("res://scripts/native.gd")
const MapDetail := preload("res://scripts/map_detail.gd")
const ENV_VAR := "UPSTREAM_LANG"
const SETTINGS := "user://settings.cfg"
const FOLDER := "res://lang"
const SOURCE := "en"
## The languages with their own names, which are never translated.
const LANGUAGES := [["en", "English"], ["de", "Deutsch"]]
const CATALOGUES := ["patterns", "scripts", "rules", "simulation"]

## The English words for a kind of works in the names of the packages (sites.rs, sites_export.rs, sites tables).
const WORKS := "^Industrial area near |^Wastewater plant | (coal |district heating )*power plant| (coal|iron ore|salt|lead-zinc) mine( and saline| and brine pipeline)?| lead smelter| magnesite (mine and )?works| (aluminium|steel) works| sugar factory"

## Language -> UpstreamLanguage, filled on first use.
static var _loaded := {}
static var _current := SOURCE
static var _names := PackedStringArray()


## Sets the language of this run. Call it before the first text is shown.
static func setup() -> void:
	_apply(wanted())


static func current() -> String:
	return _current


static func wanted() -> String:
	var env := OS.get_environment(ENV_VAR)
	if env != "":
		return env if _known(env) else SOURCE
	if not MapDetail.interactive():
		return SOURCE
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS) == OK:
		var chosen := str(cfg.get_value("interface", "language", ""))
		if _known(chosen):
			return chosen
	return OS.get_locale_language() if _known(OS.get_locale_language()) else SOURCE


## The choice of the player: at once, and for the next starts.
static func choose(language: String) -> void:
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value("interface", "language", language)
	cfg.save(SETTINGS)
	_apply(language)


## `english` in the language of the interface.
static func text(english: String) -> String:
	if _current == SOURCE or english == "":
		return english
	return _loaded[_current].text(english)


## Every text of `list` through `text`.
static func texts(list: Array) -> Array:
	return list.map(func(t): return text(str(t)))


## Proper names (towns, rivers): the same in every language.
static func add_names(names: PackedStringArray) -> void:
	_names.append_array(names)
	for language in _loaded:
		_loaded[language].add_names(names)


## Names of towns and works. What a work is ("coal mine") has entries in the catalogue (patterns.po), only the
## rest of the name is a name; a bracket ("Kempten (Allgäu)") may get a country on the map and counts alone.
static func add_place_names(names: Array) -> void:
	var kind := RegEx.create_from_string(WORKS)
	var out := PackedStringArray()
	for name in names:
		if kind.search(name) == null:
			out.append(name)
		for piece in kind.sub(name, "(", true).split("("):
			if piece.strip_edges() not in ["", ")"]:
				out.append(piece.strip_edges().trim_suffix(")"))
	add_names(out)


## The translation in use, null for English (language_checks.gd).
static func catalogue() -> Object:
	return _loaded.get(_current)


static func _known(language: String) -> bool:
	return LANGUAGES.any(func(l): return l[0] == language)


static func _apply(language: String) -> void:
	if language != SOURCE and not _loaded.has(language):
		var made = Native.make("UpstreamLanguage")
		if made == null:
			return
		made.locale = language
		for name in CATALOGUES:
			var po: Translation = load("%s/%s/%s.po" % [FOLDER, language, name])
			var faults: PackedStringArray = made.add_messages(po.get_message_list(), po.get_translated_message_list())
			for fault in faults:
				push_error("%s/%s.po: %s" % [language, name, fault])
		made.add_names(_names)
		_loaded[language] = made
		TranslationServer.add_translation(made)
	_current = language
	# Controls translate their text again on the change of the locale; drawn text is drawn again.
	TranslationServer.set_locale(language)
	var tree := Engine.get_main_loop() as SceneTree
	if tree != null:
		tree.root.propagate_call("queue_redraw")


## Adds the choice of the language to `parent`: the start screen and the About window.
static func choice_into(parent: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	parent.add_child(row)
	var label := Label.new()
	label.text = "Language"
	label.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(label)
	var options := OptionButton.new()
	options.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	for i in LANGUAGES.size():
		options.add_item(LANGUAGES[i][1])
	# The start screen and the About window both have the choice: each shows the present language when it opens.
	var show_current := func(): options.select(LANGUAGES.find_custom(func(l): return l[0] == _current))
	show_current.call()
	options.visibility_changed.connect(show_current)
	options.item_selected.connect(func(i: int): choose(LANGUAGES[i][0]))
	row.add_child(options)
	return row
