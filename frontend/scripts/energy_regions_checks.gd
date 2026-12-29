extends SceneTree
## Checks of the section "Federal states and borders" of the Energy window (energy_regions.gd) with figures made up here, because the
## packages of the checks are catchments and have no states. Prints ENERGY REGIONS OK.
##   godot --headless --path frontend -s res://scripts/energy_regions_checks.gd

const Regions := preload("res://scripts/energy_regions.gd")

var failures := PackedStringArray()


## Stands in for UpstreamActions.
class Fake:
	extends RefCounted

	var answer := {"available": false}
	var units := PackedInt32Array([0, 1, -1])

	func power_regions() -> Dictionary:
		return answer

	func power_unit_states() -> PackedInt32Array:
		return units


func _init() -> void:
	var state := {"name": "Tyrol", "demand": 6000.0, "hydro": 7000.0, "wind_solar": 100.0, "thermal": 90.0, "other": 210.0, "surplus": 1400.0}
	var need := {"name": "Vienna", "demand": 9000.0, "hydro": 1000.0, "wind_solar": 40.0, "thermal": 3000.0, "other": 300.0, "surplus": -4660.0}
	var record := {"available": true, "year": 2025, "first_year": 2005, "last_year": 2025, "first_border_year": 1990, "last_border_year": 2024, "states": [state, need],
		"borders": [{"name": "Germany", "season": 2100.0, "year": 9000.0}, {"name": "Italy", "season": -300.0, "year": -1200.0}]}
	var texts := _texts(record)
	for wanted in ["Tyrol", "+1,400", "-4,660", "+2,100", "-1,200", "Four seasons"]:
		_check(wanted in texts, "record: no \"%s\" in %s" % [wanted, texts])
	for case in [["before", "from 2005 on"], ["after", "end in 2025"], ["seasons", "after four seasons"]]:
		var r := record.duplicate()
		r["states"] = []
		r["states_missing"] = case[0]
		var found := _texts(r)
		_check(not found.filter(func(t): return case[1] in t).is_empty(), "%s: no reason in %s" % [case[0], found])
		_check("Tyrol" not in found and "Germany" in found, "%s: states or borders" % case[0])
	var early := record.duplicate()
	early["states"] = []
	early["states_missing"] = "before"
	early["borders"] = []
	_check(not _texts(early).filter(func(t): return "begins in 1990" in t).is_empty(), "before the record of the borders")
	# The lines inside the country are history: nothing of them before their last figure.
	var lines := [Regions.SALZBURG_LINE, Regions.CONGESTION]
	_check(lines.all(func(t): return Regions.Style.units(t) not in texts), "2025: figures of the year in the text")
	early["year"] = 2026
	var later := _texts(early)
	_check(lines.all(func(t): return Regions.Style.units(t) in later), "2026: no lines inside the country in %s" % [later])
	_check(_texts({"available": false}).is_empty(), "switched off: something is shown")
	_check(Regions.largest([state, need]) == 4660.0, "largest balance")
	_check(is_equal_approx(Regions.shade(4660.0, 4660.0), 0.1) and is_equal_approx(Regions.shade(-4660.0, 4660.0), 1.0) \
		and is_equal_approx(Regions.shade(0.0, 4660.0), 0.55), "shades of the map")
	if failures.is_empty():
		print("ENERGY REGIONS OK")
		quit(0)
	else:
		printerr("ENERGY REGIONS FAIL:\n" + "\n".join(failures))
		quit(1)


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


## The labels that the section shows for this answer of the game.
func _texts(answer: Dictionary) -> Array:
	var fake := Fake.new()
	fake.answer = answer
	var section := Regions.new()
	section.setup(fake, null, null)
	var body := VBoxContainer.new()
	section.fill(null, body)
	var out := body.find_children("*", "Label", true, false).map(func(l): return l.text)
	body.free()
	return out
