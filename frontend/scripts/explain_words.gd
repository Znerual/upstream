extends RefCounted
## Names of places in the texts of the explanations (docs/modules/explain.md): the simulation writes
## a unit as `<u12>`, the player reads the name of its town. `sites` is sites.gd or null.

static var _tag: RegEx


## A unit as the player knows it: its town, else "unit 12 near <town>", else "unit 12".
static func place(unit: int, sites) -> String:
	var name: String = sites.place_of(unit) if sites != null else ""
	if name == "":
		return "unit %d" % unit
	if name.begins_with("near "):
		return "unit %d %s" % [unit, name]
	return name


## `text` with the names of its places, the first letter large.
static func places(text: String, sites) -> String:
	if _tag == null:
		_tag = RegEx.create_from_string("<u(\\d+)>")
	var out := text
	var found := _tag.search_all(out)
	for k in range(found.size() - 1, -1, -1):
		var m: RegExMatch = found[k]
		out = out.substr(0, m.get_start()) + place(int(m.get_string(1)), sites) + out.substr(m.get_end())
	# A number keeps its percent sign on the line.
	out = out.replace(" %", "\u00a0%")
	return out.substr(0, 1).to_upper() + out.substr(1)
