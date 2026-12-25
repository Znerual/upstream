extends RefCounted
## Tab "Trade" of the Economy window (docs/modules/economy.md, "Window"): the deliveries between the states and with other countries
## as a map and a table, who lost output this season and through which cause, the suppliers and buyers of an industry, and the links
## of single firms when failures pass through them. It reads `UpstreamActions.economy_trade`, `economy_links`,
## `economy_chain_losses` and `economy_firm_links` (sim/upstream-godot/src/economy2_trade_api.rs) through the cache of economy.gd and
## changes nothing: there is no lever on this tab.

const Style := preload("res://scripts/style.gd")
const Language := preload("res://scripts/language.gd")
const TradeMap := preload("res://scripts/trade_map.gd")
const TradeTransport := preload("res://scripts/trade_transport.gd")

## Names of the groups of partners of the package.
const GROUPS := {
	"euro_area": "Euro area",
	"europe": "Other Europe",
	"north_america": "North America",
	"east_asia": "East Asia",
	"others": "Rest of the world",
}
## The two published estimates of the trade between the states, percent that a state buys from itself (docs/validation, 2026-12-25-02).
const ESTIMATES := [80, 63]
const NOTE := "The deliveries are those of the year 2022, in every year of the game. The losses are those of this season. What households, investors and the public sector buy abroad is not in these tables."
const FIRM_NOTE := "The links between firms are invented: no open source names the suppliers of Austrian firms. The names of large firms may be real, their links and their fate are not."
## Places of the causes in the order of the model that come over the supply chain: missing deliveries, orders and imports.
const PASSED := [4, 5, 6]
const FINAL := "Households and public sector"
const LOSS_ROWS := 10
const FIRM_ROWS := 8
const CLOSED_ROWS := 3
const MAP_HEIGHT := 370.0

var economy  # economy.gd
var _product := -1  # index of the industry, -1: the one that lost most, or the largest
var _firm := ""  # name of the firm whose links are shown
var _group := 0  # flows shown: 0 all products, else the section + 1


## Million EUR of the season that the supply chains passed on.
static func passed(causes: PackedFloat64Array) -> float:
	var sum := 0.0
	for k in PASSED:
		sum += causes[k]
	return sum


static func headline(s: Dictionary, least: float) -> String:
	if s["loss"] < least:
		return "The supply chains ran without a loss this season"
	var on := passed(s["causes"])
	if on < least:
		return "%s million EUR of output lost this season, nothing of it passed on by the supply chains" % _meur(s["loss"])
	return "%s million EUR of output lost this season, %s of it passed on by the supply chains" % [_meur(s["loss"]), _meur(on)]


static func _meur(v: float) -> String:
	return "%.1f" % v if v < 10.0 else Style.grouped(v)


## Totals of the flows, million EUR in 2022: `own` (bought in the own state), `between`, `imports`, `exports`.
static func totals(flows: Dictionary, count: int) -> Dictionary:
	var out := {"own": 0.0, "between": 0.0, "imports": 0.0, "exports": 0.0}
	for r in count:
		for s in count:
			out["own" if r == s else "between"] += flows["states"][r * count + s]
	for key in ["imports", "exports"]:
		for x in flows[key]:
			out[key] += x
	return out


func fill(p_economy, body: VBoxContainer) -> void:
	economy = p_economy
	var trade: Dictionary = economy._read("trade")
	var places: Dictionary = economy._read("places")
	var losses: Dictionary = economy._read("chain_losses")
	var season: Dictionary = economy._read("season")
	var states: Array = places["states"].map(func(s): return s["name"])
	Style.text(body, headline(season, economy.LEAST_LOSS), "headline", true)
	var all := totals(trade["flows"][0], states.size())
	var home: float = all["own"] + all["between"]
	Style.text(body, "How much the states sell to each other is an estimate, nobody measures it. Two published estimates disagree: in one a state buys %d %% of its Austrian goods and services from itself, in the other about %d %%. Here it is %.0f %%." % [ESTIMATES[0], ESTIMATES[1], 100.0 * all["own"] / maxf(home, 1e-9)], "small", true)
	var figures: Control = economy._line(body, Style.SPACE_5)
	economy._figure(figures, "Between the states", _billion(all["between"]), "billion EUR in 2022", "What the firms, households and public offices of a state buy from firms of the other states.")
	economy._figure(figures, "Within a state", _billion(all["own"]), "billion EUR in 2022", "What they buy from firms of their own state.")
	if not trade["groups"].is_empty():
		economy._figure(figures, "Imports", _billion(all["imports"]), "billion EUR in 2022", "What the industries buy in other countries.")
		economy._figure(figures, "Exports", _billion(all["exports"]), "billion EUR in 2022", "What the industries sell to other countries.")
	economy._figure(figures, "Lost output", economy._lost(season["loss"]), "million EUR this season", "Output lost in the whole country through all causes. The red figures on the map are its parts by state.")
	economy._figure(figures, "Passed on", economy._lost(passed(season["causes"])), "million EUR of it", "The part lost to missing deliveries, orders and imports, far from the flood, the shortage or the power cut that began it.")
	_flows(body, trade, places)
	_losses(body, losses, places)
	TradeTransport.fill(economy, body)
	_industry(body, places, losses)
	if trade["linked"]:
		_firms(body, losses, places)


static func _billion(meur: float) -> String:
	var v := meur / 1000.0
	return "%.0f" % v if v >= 100.0 else ("%.1f" % v if v >= 1.0 or v == 0.0 else "%.2f" % v)


static func group_name(key: String) -> String:
	return GROUPS.get(key, key.replace("_", " ").capitalize())


func _choice(row: Control, name: String, items: Array, at: int, chosen: Callable) -> OptionButton:
	var choice := OptionButton.new()
	choice.name = name
	choice.focus_mode = Control.FOCUS_NONE
	choice.add_theme_font_size_override("font_size", 13)
	for i in items:
		choice.add_item(i)
	choice.select(at)
	choice.item_selected.connect(chosen)
	row.add_child(choice)
	return choice


# ---------------------------------------------------------------------------------------------
# The flows between the states and abroad
# ---------------------------------------------------------------------------------------------

func _flows(body: Control, trade: Dictionary, places: Dictionary) -> void:
	var states: Array = places["states"].map(func(s): return s["name"])
	# The key of the map goes to a line of its own where the words are long.
	var row := HFlowContainer.new()
	row.add_theme_constant_override("h_separation", Style.SPACE_2)
	body.add_child(row)
	Style.text(row, "Deliveries of", "label").size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var names := ["All products"]
	for id in trade["sections"]:
		names.append(economy.SECTION_NAMES[id])
	_group = clampi(_group, 0, names.size() - 1)
	_choice(row, "Products", names, _group, func(i: int):
		_group = i
		economy._again())
	economy._state_choice(row)
	var key: Control = economy._line(row, Style.SPACE_3)
	for kind in (TradeMap.KINDS.size() if not trade["groups"].is_empty() else 1):
		_key(key, TradeMap.tone(kind), TradeMap.KINDS[kind])
	var lost: Array = places["states"].map(func(s): return s["loss"])
	if lost.max() >= economy.LEAST_LOSS:
		_key(key, Style.ALERT, "Lost output of the state this season, all causes, million EUR")
	var flows: Dictionary = trade["flows"][_group]
	var chart := TradeMap.new()
	chart.name = "Flows"
	chart.custom_minimum_size = Vector2(0, MAP_HEIGHT)
	chart.states = states
	chart.groups = Array(trade["groups"]).map(func(g): return [g, group_name(g)])
	chart.flows = flows
	chart.losses = PackedFloat64Array(lost)
	chart.selected = economy._state
	chart.centres = trade["centres"]
	chart.borders = _borders()
	chart.picked.connect(func(state: int):
		economy._state = state
		economy._again())
	body.add_child(chart)
	var drawn := {TradeMap.HOME: 0.0, TradeMap.INTO: 0.0, TradeMap.OUT: 0.0}
	for f in TradeMap.chosen(flows, states.size(), trade["groups"].size(), economy._state):
		drawn[f["kind"]] += f["meur"]
	var t := totals(flows, states.size())
	if economy._state < 0 and t["between"] > 0.0:
		Style.text(body, "The map draws the largest flows only: %.0f %% of the deliveries between the states. Click a state to see all of its own." % (100.0 * drawn[TradeMap.HOME] / t["between"]), "small", true)
	if economy._state < 0:
		_state_table(body, flows, trade, states, lost)
	else:
		_partner_table(body, flows, trade, states)
	Style.text(body, NOTE, "small", true)


func _key(row: Control, color: Color, word: String) -> void:
	var box: Control = economy._line(row, Style.SPACE_1)
	var swatch := ColorRect.new()
	swatch.color = color
	swatch.custom_minimum_size = Vector2(14, 8)
	swatch.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	box.add_child(swatch)
	Style.text(box, word, "small").size_flags_vertical = Control.SIZE_SHRINK_CENTER


## Lines of the border of the country, km, only when the states lie on the map.
func _borders() -> Array:
	var out := []
	var terrain = economy.views.terrain if economy.views != null else null
	if terrain == null:
		return out
	var km: float = terrain.cell_m() / 1000.0
	for line in terrain.border_lines():
		if line["kind"] == "national":
			var points := PackedVector2Array()
			for p in line["points"]:
				points.append(p * km)
			if points.size() > 1:
				out.append(points)
	return out


## Every state: where it buys and where it sells.
func _state_table(body: Control, flows: Dictionary, trade: Dictionary, states: Array, lost: Array) -> void:
	var n := states.size()
	var k: int = trade["groups"].size()
	var columns := [["From itself", 84.0, "%", "Share of its purchases in Austria that a state makes from its own firms."],
		["From others", 90.0, "billion EUR in 2022", "Bought from firms of the other states."],
		["To others", 90.0, "billion EUR in 2022", "Sold to the other states."]]
	if k > 0:
		columns.append(["Imports", 90.0, "billion EUR in 2022", "Bought abroad by the industries of the state."])
		columns.append(["Exports", 90.0, "billion EUR in 2022", "Sold abroad."])
	columns.append(["Lost", 90.0, "million EUR this season", "Output lost this season, by every cause."])
	_table_head(body, "State", columns)
	for s in n:
		var from := 0.0
		var to := 0.0
		for r in n:
			from += flows["states"][r * n + s]
			to += flows["states"][s * n + r]
		var own: float = flows["states"][s * n + s]
		var values := ["%.0f" % (100.0 * own / from) if from > 0.0 else "-", _billion(from - own), _billion(to - own)]
		if k > 0:
			var into := 0.0
			var out := 0.0
			for g in k:
				into += flows["imports"][g * n + s]
				out += flows["exports"][s * k + g]
			values.append_array([_billion(into), _billion(out)])
		values.append(economy._lost(lost[s]))
		var row: Control = economy._line(body)
		row.set_meta("state", s)
		var b: Button = economy._button(row, states[s], func():
			economy._state = s
			economy._again(), "LinkLikeButton")
		b.tooltip_text = "Click: only the deliveries of this state"
		_spacer(row)
		for i in columns.size():
			economy._cell(row, values[i], columns[i][1])
		Style.rule(body, Style.HAIRLINE, Style.RULE)


## The partners of the chosen state.
func _partner_table(body: Control, flows: Dictionary, trade: Dictionary, states: Array) -> void:
	var n := states.size()
	var k: int = trade["groups"].size()
	var s: int = economy._state
	var rows := []
	for r in n:
		rows.append([states[r] if r != s else "The state itself", flows["states"][r * n + s], flows["states"][s * n + r]])
	for g in k:
		rows.append([group_name(trade["groups"][g]), flows["imports"][g * n + s], flows["exports"][s * k + g]])
	var bought: float = rows.reduce(func(a, x): return a + x[1], 0.0)
	var sold: float = rows.reduce(func(a, x): return a + x[2], 0.0)
	rows.sort_custom(func(a, b): return a[1] + a[2] > b[1] + b[2])
	var columns := [["Bought from", 100.0, "billion EUR in 2022", "What the state buys there."], ["Share", 64.0, "% of the purchases", ""],
		["Sold to", 100.0, "billion EUR in 2022", "What the state sells there."], ["Share", 64.0, "% of the sales", ""]]
	_table_head(body, "Partner", columns)
	for x in rows:
		var row: Control = economy._line(body)
		row.set_meta("partner", x[0])
		economy._cell(row, x[0], 0)
		var values := [_billion(x[1]), _share(x[1], bought), _billion(x[2]), _share(x[2], sold)]
		for i in columns.size():
			economy._cell(row, values[i], columns[i][1])
		Style.rule(body, Style.HAIRLINE, Style.RULE)


## Percent without the sign: the unit stands under the head of the column.
static func _share(part: float, all: float) -> String:
	var v := 100.0 * part / all if all > 0.0 else 0.0
	return "%.0f" % v if v >= 10.0 else "%.1f" % v


func _spacer(row: Control) -> void:
	var rest := Control.new()
	rest.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rest.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(rest)


func _table_head(body: Control, first: String, columns: Array) -> void:
	var head: Control = economy._line(body)
	economy._cell(head, first, 0, "small")
	var units := [["", 0.0]]
	for c in columns:
		economy._cell(head, c[0], c[1], "small", c[3])
		units.append([c[2], c[1]])
	economy._units(body, units)
	Style.rule(body, Style.HAIRLINE, Style.INK)


# ---------------------------------------------------------------------------------------------
# Who lost output
# ---------------------------------------------------------------------------------------------

func _cell_name(places: Dictionary, cell: int) -> String:
	var n: int = places["industries"].size()
	return "%s, %s" % [places["industries"][cell % n]["name"], places["states"][cell / n]["name"]]


func _select(cell: int, n: int) -> void:
	economy._state = cell / n
	_product = cell % n
	economy._again()


func _losses(body: Control, losses: Dictionary, places: Dictionary) -> void:
	Style.gap(body, Style.SPACE_1)
	Style.text(body, "Who lost output this season", "title")
	var n: int = places["industries"].size()
	var list: Array = losses["cells"].filter(func(c): return c["loss"] >= economy.LEAST_LOSS and (economy._state < 0 or c["cell"] / n == economy._state))
	if list.is_empty():
		Style.text(body, "No industry lost output this season." if economy._state < 0 else "No industry of this state lost output this season.", "body", true)
		return
	var head: Control = economy._line(body)
	economy._cell(head, "Industry", 0, "small")
	economy._cell(head, "Lost", 90, "small", "Output lost this season.")
	economy._cell(head, "Main cause", 0, "small")
	economy._why(head, "")
	economy._why(economy._units(body, [["", 0.0], ["million EUR", 90.0], ["", 0.0]]), "")
	Style.rule(body, Style.HAIRLINE, Style.INK)
	for c in list.slice(0, LOSS_ROWS):
		var row: Control = economy._line(body)
		row.set_meta("loser", c["cell"])
		var b: Button = economy._button(row, _cell_name(places, c["cell"]), _select.bind(c["cell"], n), "LinkLikeButton")
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		b.custom_minimum_size = Vector2(80, 0)
		b.tooltip_text = "Click: its suppliers and buyers"
		economy._cell(row, economy.meur(c["loss"]), 90)
		if main_cause(c["causes"]) == TradeTransport.CAUSE:
			TradeTransport.cause_cell(economy, row)
		else:
			economy._cell(row, cause(c, losses, places), 0, "small")
		economy._why(row, economy._page(c["cell"]))
		Style.rule(body, Style.HAIRLINE, Style.RULE)
	if list.size() > LOSS_ROWS:
		var rest := 0.0
		for c in list.slice(LOSS_ROWS):
			rest += c["loss"]
		Style.text(body, "%d more industries lost %s million EUR in all." % [list.size() - LOSS_ROWS, economy.meur(rest)], "small", true)
	if economy._state < 0:
		economy._unnamed(body, losses["cells"])


static func main_cause(parts: PackedFloat64Array) -> int:
	var most := 0
	for k in parts.size():
		if parts[k] > parts[most]:
			most = k
	return most


## The largest cause of the loss of an industry; for missing deliveries the supplier that failed them, a single firm where one did.
func cause(c: Dictionary, losses: Dictionary, places: Dictionary) -> String:
	var most := main_cause(c["causes"])
	var word: String = economy.CAUSE_NAMES[most]
	if most == 6:
		var missing := {}
		for i in losses.get("imports", []):
			if i["cell"] == c["cell"] and (missing.is_empty() or i["meur"] > missing["meur"]):
				missing = i
		return word if missing.is_empty() else "No imports of: %s" % places["industries"][missing["product"]]["name"]
	if most != 4:
		return word
	var firm := {}
	for f in losses["firms"]:
		if f["cell"] == c["cell"] and (firm.is_empty() or f["meur"] > firm["meur"]):
			firm = f
	var supplier := {}
	for l in losses["links"]:
		if l["cell"] == c["cell"] and (supplier.is_empty() or l["meur"] > supplier["meur"]):
			supplier = l
	# The part of the firm is a part of what its industry failed to deliver.
	if not firm.is_empty() and firm["meur"] >= 0.5 * supplier.get("meur", 0.0):
		return "Supplier %s failed" % economy.firm_name(firm["name"], firm["fictional"])
	if not supplier.is_empty():
		return "Missing deliveries from %s" % _cell_name(places, supplier["supplier"])
	return word


# ---------------------------------------------------------------------------------------------
# Suppliers and buyers of an industry
# ---------------------------------------------------------------------------------------------

## The industry of the lists: the chosen one, else the one that lost most, else the largest (of the chosen state).
func product(places: Dictionary) -> int:
	if _product >= 0:
		return _product
	var list: Array = economy._industries()
	var best := 0
	for key in ["loss", "value_added"]:
		for i in list.size():
			if list[i][key] > list[best][key]:
				best = i
		if list[best][key] >= economy.LEAST_LOSS:
			return best
	return best


func _industry(body: Control, places: Dictionary, losses: Dictionary) -> void:
	Style.gap(body, Style.SPACE_1)
	Style.text(body, "Suppliers and buyers of an industry", "title")
	var at := product(places)
	var row: Control = economy._line(body)
	var names: Array = places["industries"].map(func(i): return i["name"])
	_choice(row, "Industry", names, at, func(i: int):
		_product = i
		economy._again())
	economy._state_choice(row)
	var links: Dictionary = economy._read("links:%d:%d" % [economy._state, at])
	var industries: Array = places["industries"]
	var n: int = industries.size()
	var by_cell := {}
	for c in losses["cells"]:
		by_cell[c["cell"]] = c
	if economy._state >= 0 and by_cell.has(economy._state * n + at):
		var c: Dictionary = by_cell[economy._state * n + at]
		if c["loss"] >= economy.LEAST_LOSS:
			var line: Control = economy._line(body)
			Style.text(line, "It lost %s million EUR this season." % economy.meur(c["loss"]), "body").size_flags_vertical = Control.SIZE_SHRINK_CENTER
			economy._causes(line, c["causes"])
			economy._why(line, economy._page(c["cell"]))
	if links["suppliers"]["total"] <= 0.0 and links["buyers"]["total"] <= 0.0:
		Style.text(body, "This state has no such industry.", "body", true)
		return
	var pair: Control = economy._pair(body)
	for side in ["suppliers", "buyers"]:
		var box := VBoxContainer.new()
		box.name = side.capitalize()
		box.add_theme_constant_override("separation", Style.SPACE_1)
		box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		box.size_flags_stretch_ratio = 1.0
		pair.add_child(box)
		_side(box, side, links[side], places, by_cell, at)


func _side(box: Control, side: String, list: Dictionary, places: Dictionary, by_cell: Dictionary, at: int) -> void:
	var buys := side == "suppliers"
	var n: int = places["industries"].size()
	Style.text(box, "Buys from" if buys else "Sells to", "body")
	var head: Control = economy._line(box)
	economy._cell(head, "Supplier" if buys else "Buyer", 0, "small")
	economy._cell(head, "Share", 112, "small", "Part of all purchases of the industry, wages and taxes not counted." if buys else "Part of all sales of the industry.")
	economy._units(box, [["", 0.0], ["% of the purchases" if buys else "% of the sales", 112.0]])
	Style.rule(box, Style.HAIRLINE, Style.INK)
	for x in list["rows"]:
		var row: Control = economy._line(box)
		row.set_meta("side", side)
		var tip := "%s million EUR in 2022" % economy.meur(x["meur"])
		if x["critical"]:
			tip += "\nThe industry stops without it."
		economy._cell(row, partner(x, places, not buys), 0, "label", tip)
		economy._cell(row, _share(x["meur"], list["total"]), 112, "data", tip)
		if x["kind"] == "cell" and by_cell.has(x["place"] * n + x["product"]):
			_overlay(box, by_cell[x["place"] * n + x["product"]], economy._state * n + at if economy._state >= 0 and buys else -1)
		Style.rule(box, Style.HAIRLINE, Style.RULE)
	if list["more"] > 0:
		var row: Control = economy._line(box)
		economy._cell(row, "%d more, each smaller" % list["more"], 0, "small")
		economy._cell(row, _share(list["rest"], list["total"]), 112, "data")


## Under a supplier or buyer that lost output: how much, why, and what its missing deliveries cost the industry `buyer`.
func _overlay(box: Control, c: Dictionary, buyer: int) -> void:
	if c["loss"] < economy.LEAST_LOSS:
		return
	var row: Control = economy._line(box)
	row.set_meta("overlay", c["cell"])
	var losses: Dictionary = economy._read("chain_losses")
	var words := "Lost %s million EUR this season: %s" % [economy.meur(c["loss"]), cause(c, losses, economy._read("places"))]
	var l: Label = economy._cell(row, words, 0, "small")
	l.add_theme_color_override("font_color", Style.ALERT)
	for x in losses["links"]:
		if x["cell"] == buyer and x["supplier"] == c["cell"] and x["meur"] >= economy.LEAST_LOSS:
			economy._tip(l, "Its missing deliveries cost this industry %s million EUR." % economy.meur(x["meur"]))
	economy._why(row, economy._page(c["cell"]))


## Name of a supplier, or of a `buyer`: which industry buys abroad is in no table.
func partner(x: Dictionary, places: Dictionary, buyer: bool) -> String:
	var state: String = places["states"][x["place"]]["name"] if x["kind"] != "abroad" else ""
	match x["kind"]:
		"cell":
			return "%s, %s" % [places["industries"][x["product"]]["name"], state]
		"final":
			return "%s, %s" % [FINAL, state]
	var groups: PackedStringArray = economy._read("trade")["groups"]
	var place := group_name(groups[x["place"]]) if x["place"] >= 0 else "Other countries"
	return place if buyer else "%s, %s" % [places["industries"][x["product"]]["name"], place]


# ---------------------------------------------------------------------------------------------
# Links of single firms
# ---------------------------------------------------------------------------------------------

func _firms(body: Control, losses: Dictionary, places: Dictionary) -> void:
	Style.gap(body, Style.SPACE_1)
	Style.text(body, "Links between firms (simulated)", "title")
	Style.text(body, FIRM_NOTE, "small", true)
	var closed: Array = losses["closed"].duplicate()
	closed.sort_custom(func(a, b): return a["share"] > b["share"])
	for f in closed.slice(0, CLOSED_ROWS):
		Style.text(body, "%s failed. %.0f %% of its output is still missing." % [economy.firm_name(f["name"], f["fictional"]), 100.0 * f["share"]], "body", true).set_meta("closed", f["name"])
	if closed.size() > CLOSED_ROWS:
		Style.text(body, "%d more firms are recovering from a failure." % (closed.size() - CLOSED_ROWS), "small", true)
	var all: Array = economy._read("firms")["firms"]
	var at := product(places)
	var wanted: String = places["industries"][at]["product"]
	var state: String = places["states"][economy._state]["name"] if economy._state >= 0 else ""
	var ids := range(all.size()).filter(func(i): return all[i]["product"] == wanted and (state == "" or all[i]["state"] == state))
	if ids.is_empty():
		Style.text(body, "No large firm of this industry is named here. Choose another industry above.", "body", true)
		return
	var names: Array = ids.map(func(i): return economy.firm_name(all[i]["name"], all[i]["fictional"]))
	var chosen := maxi(ids.map(func(i): return all[i]["name"]).find(_firm), 0)
	var row: Control = economy._line(body)
	Style.text(row, "Links of", "label").size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_choice(row, "Firm", names, chosen, func(i: int):
		_firm = all[ids[i]]["name"]
		economy._again())
	var links: Dictionary = economy._read("firm_links:%d" % ids[chosen])
	var pair: Control = economy._pair(body)
	for side in ["suppliers", "customers"]:
		var box := VBoxContainer.new()
		box.name = "Firm" + side.capitalize()
		box.add_theme_constant_override("separation", Style.SPACE_1)
		box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		box.size_flags_stretch_ratio = 1.0
		pair.add_child(box)
		var list: Array = links[side]
		Style.text(box, "Main suppliers" if side == "suppliers" else "Customers", "body")
		if list.is_empty():
			Style.text(box, "None among the large firms.", "small", true)
			continue
		economy._units(box, [["", 0.0], ["million EUR a year", 84.0]])
		Style.rule(box, Style.HAIRLINE, Style.INK)
		for f in list.slice(0, FIRM_ROWS):
			var line: Control = economy._line(box)
			line.set_meta("firm", f["name"])
			economy._cell(line, economy.firm_name(f["name"], f["fictional"]), 0, "label", "%s, %s" % [places["industries"][f["product"]]["name"], places["states"][f["state"]]["name"]])
			economy._cell(line, economy.meur(f["meur"]) if f["meur"] >= 0.05 else "<0.1", 84)
			Style.rule(box, Style.HAIRLINE, Style.RULE)
		if list.size() > FIRM_ROWS:
			Style.text(box, "%d more, each smaller" % (list.size() - FIRM_ROWS), "small")
