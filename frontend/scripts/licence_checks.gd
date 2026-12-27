extends SceneTree
## Check of the licence key in the front end (licence.gd, licence_screen.gd, docs/modules/licence.md): every
## refusal of the library has a sentence, a text that is no key is refused and stores nothing, and the licence
## screen says why and stays. A valid key needs the private key of the owner and is checked by the Rust tests
## (sim/upstream-licence) and by scripts/release_test.sh. Prints LICENCE OK. Run:
##   godot --headless --path frontend -s res://scripts/licence_checks.gd

const Licence := preload("res://scripts/licence.gd")
const LicenceScreen := preload("res://scripts/licence_screen.gd")
const Native := preload("res://scripts/native.gd")
## The refusals of `upstream_licence::Problem::code`.
const PROBLEMS := ["malformed", "signature", "revoked", "expired", "machine"]

var _failed := 0


func _expect(ok: bool, message: String) -> void:
	if not ok:
		printerr("LICENCE FAIL: ", message)
		_failed += 1


func _initialize() -> void:
	await process_frame
	await _run()
	print("LICENCE OK" if _failed == 0 else "LICENCE: %d failed" % _failed)
	quit(1 if _failed > 0 else 0)


func _run() -> void:
	var api = Native.make("UpstreamLicence")
	_expect(api != null, "the library has no UpstreamLicence")
	if api == null:
		return
	for problem in PROBLEMS:
		var result := {"ok": false, "problem": problem, "expires": "2027-03-25"}
		_expect(Licence.MESSAGES.has(problem) and Licence.message(result) != "", "no sentence for " + problem)
	_expect(Licence.message({"ok": false, "problem": "expired", "expires": "2027-03-25"}).contains("2027-03-25"), "the expired sentence lacks the day")
	_expect(Licence.message({}) == "" and Licence.message({"ok": true}) == "", "a sentence without a refusal")
	var had_file := FileAccess.file_exists(Licence.FILE)
	var refused := Licence.activate("UPSTREAM1.not.a-key")
	_expect(not refused["ok"] and refused["problem"] == "malformed", "a text that is no key was not refused as malformed: %s" % refused)
	_expect(FileAccess.file_exists(Licence.FILE) == had_file, "a refused key was stored")
	if not api.required():
		_expect(Licence.line() == "", "a licence line without a licence")
	var screen = LicenceScreen.new()
	root.add_child(screen)
	screen.setup({"ok": false, "problem": "expired", "expires": "2027-03-25"})
	await process_frame
	_expect(screen.note().contains("2027-03-25"), "the screen does not show the stored refusal")
	var accepted := [false]
	screen.accepted.connect(func(): accepted[0] = true)
	screen.set_key("hello")
	screen.submit()
	await process_frame
	_expect(not accepted[0] and is_instance_valid(screen), "the screen accepted a text that is no key")
	_expect(screen.note() == Licence.MESSAGES["malformed"], "the screen does not say why: " + screen.note())
	screen.queue_free()
	await process_frame
