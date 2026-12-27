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


## A unit as the newspaper writes it: its town, else "the area of <town>" with its own or the closest one.
static func paper_place(unit: int, sites) -> String:
	var name: String = sites.place_of(unit) if sites != null else ""
	if name == "" and sites != null:
		name = sites.nearest_place(unit)
		name = "near " + name if name != "" else ""
	if name == "":
		return place(unit, sites)
	return "the area of %s" % name.trim_prefix("near ") if name.begins_with("near ") else name


## `text` with the names of its places (`paper`: as the newspaper writes them), the first letter large.
static func places(text: String, sites, paper := false) -> String:
	if _tag == null:
		_tag = RegEx.create_from_string("<u(\\d+)>")
	var out := text
	var found := _tag.search_all(out)
	for k in range(found.size() - 1, -1, -1):
		var m: RegExMatch = found[k]
		out = out.substr(0, m.get_start()) + (paper_place(int(m.get_string(1)), sites) if paper else place(int(m.get_string(1)), sites)) + out.substr(m.get_end())
	# A number keeps its percent sign on the line.
	out = out.replace(" %", "\u00a0%")
	return out.substr(0, 1).to_upper() + out.substr(1)
