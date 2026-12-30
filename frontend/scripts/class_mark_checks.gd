extends SceneTree
## Check of the marks of class B and C and of the older rules without cases or with a failed test (class_mark.gd,
## regions/common/feature_classes.toml) in English and German: every feature of the table has its word, its tooltip and its note; a range stands in the tooltip with its number of cases; nothing stays English in German.
## That the views carry the marks is tested in sim/upstream-godot/src/feature_classes.rs. Prints CLASS MARKS OK or CLASS MARKS FAIL.
##   godot --headless --path frontend -s res://scripts/class_mark_checks.gd

const ClassMark := preload("res://scripts/class_mark.gd")
const Language := preload("res://scripts/language.gd")
const WORDS := {"en": {"B": "From the record", "C": "Untested range", "E": "Estimate, fewer than five cases", "F": "Failed its test"},
	"de": {"B": "Aus den Aufzeichnungen", "C": "Ungeprüfte Spanne", "E": "Schätzung aus weniger als fünf Fällen", "F": "Prüfung nicht bestanden"}}

var failures := PackedStringArray()


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	root.size = Vector2i(1440, 810)
	ClassMark.feature("snow_closures")
	_check(ClassMark._features.size() >= 5, "%d features" % ClassMark._features.size())
	for language in WORDS:
		Language._apply(language)
		if language != Language.SOURCE:
			Language.catalogue().take_misses()
		for id in ClassMark._features:
			await _feature(id, language)
		if language != Language.SOURCE:
			for miss in Language.catalogue().take_misses():
				failures.append("%s: not translated in full: %s" % [language, miss])
	if failures.is_empty():
		print("CLASS MARKS OK")
		quit(0)
	else:
		printerr("CLASS MARKS FAIL:\n" + "\n".join(failures))
		quit(1)


func _feature(id: String, language: String) -> void:
	var f: Dictionary = ClassMark.feature(id)
	var parent := VBoxContainer.new()
	root.add_child(parent)
	var mark := ClassMark.add(parent, id)
	var where := "%s, %s" % [language, id]
	_check(Language.text(mark.text) == WORDS[language][f["class"]], "%s: the word \"%s\"" % [where, Language.text(mark.text)])
	var tip := Language.text(mark.tooltip_text)
	if f["class"] == "C":
		var comma := "," if language == "de" else "."
		for part in [ClassMark.number(f["low"]).replace(".", comma), ClassMark.number(f["high"]).replace(".", comma), str(f["cases"])]:
			_check(part in tip, "%s: no %s in \"%s\"" % [where, part, tip])
	if f["because"] != "":
		_check(Language.text(f["because"]) in tip, "%s: the tooltip does not say why: \"%s\"" % [where, tip])
	mark.pressed.emit()
	for i in 3:
		await process_frame
	var popup: PopupPanel = mark.get_node_or_null("ClassNote")
	_check(popup != null and popup.visible, where + ": a click opens no note")
	if popup != null:
		var texts := popup.find_children("*", "Label", true, false).map(func(l): return l.text)
		_check(texts.any(func(t): return f["source"] in t), "%s: no source in %s" % [where, texts])
		for t in texts:
			var shown := Language.text(t)
			_check(language == Language.SOURCE or f["source"] not in shown, "%s: the source stays English: \"%s\"" % [where, shown])
		_check(popup.size.x >= ClassMark.WIDTH and popup.size.y < 400 and Rect2(Vector2.ZERO, root.size).encloses(Rect2(popup.position, popup.size)), "%s: the note is %s at %s" % [where, popup.size, popup.position])
		popup.hide()
		await process_frame
		_check(mark.get_node_or_null("ClassNote") == null, where + ": the note stays")
	parent.queue_free()
	await process_frame


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)
