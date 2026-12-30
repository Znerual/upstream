## Food window and season briefs (docs/modules/food-trade.md): the harvests of the simulated
## fields, the food trade and the water in it (virtual water), the dependence on water abroad and
## the food prices, from UpstreamActions.food_status() (sim/upstream-godot/src/food_api.rs).
## The charts use chart.gd; the texts follow the ink design (docs/ui-design.md).
extends RefCounted

const Style := preload("res://scripts/style.gd")
const Chart := preload("res://scripts/chart.gd")
const ClassMark := preload("res://scripts/class_mark.gd")
const TEXT := Style.INK
const DIM_TEXT := Style.INK_2

var api  # UpstreamActions or null


func _init(p_api) -> void:
	api = p_api


func _label(parent: Control, text: String, font_size := 13, color := TEXT) -> Label:
	return Style.label_sized(parent, text, font_size, color, true)


func _row(parent: Control) -> HBoxContainer:
	var r := HBoxContainer.new()
	r.add_theme_constant_override("separation", 8)
	parent.add_child(r)
	return r


func _cell(row: Control, text: String, width: float, color := TEXT, right := false) -> Label:
	var l := Style.label_sized(row, text, 12, color, false)
	l.custom_minimum_size = Vector2(width, 0)
	if right:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return l


## Briefs of the season report: a harvest year with a domestic harvest clearly below or above its
## trend (nothing otherwise): [kicker, headline, deck, worse].
static func briefs(f: Dictionary) -> Array:
	var out := []
	if not f.get("available", false) or not f.has("last"):
		return out
	var y: Dictionary = f["last"]
	var h: Dictionary = f["history"]
	# Only in the season the harvest year was added.
	if h["year"].is_empty() or int(h["year"][h["year"].size() - 1]) != int(y["year"]):
		return out
	# A price spike is a message of the turn (upstream_game::turn::Event::FoodPriceSpike).
	var low := []
	var high := []
	for g in f.get("groups", []):
		if not g["water"] or g["trend"] <= 0.05:
			continue
		var a: float = g["production"] / g["trend"]
		if a < 0.9:
			low.append("%s %.0f %%" % [g["name"].to_lower(), 100.0 * (a - 1.0)])
		elif a > 1.1:
			high.append("%s +%.0f %%" % [g["name"].to_lower(), 100.0 * (a - 1.0)])
	if not low.is_empty():
		out.append(["FOOD", "Poor harvest %d" % y["year"], "Dry fields: " + ", ".join(low) + " against the trend. Imports fill the gap and bring their water from abroad.", true])
	elif not high.is_empty():
		out.append(["FOOD", "Good harvest %d" % y["year"], ", ".join(high) + " against the trend.", false])
	return out


## What the prices line says about a spike: after the record it is a draw (docs/design/food-price-spikes.md).
static func _spike_note(y: Dictionary) -> String:
	if not y["spike"]:
		return ""
	return " (a spike: scenario event, untested range)" if y["drawn"] else " (a spike)"


## The scenario card of the price spikes after the record: range, cases, and what the measure misses.
static func spike_card(c: Dictionary) -> String:
	var cases := PackedStringArray()
	for e in c["cases"]:
		cases.append("%s +%.1f %%" % ["-".join(Array(e["years"]).map(func(v): return str(v))), 100.0 * e["size"]])
	var text := "After %d the game draws price spikes of imported food as scenario events, not caused by anything in the game. The chance of a year lies between %.1f and %.1f %%, the size between %.0f and %.0f %%, from %d recorded episodes in %d years: %s." % [
		c["last_year"], 100.0 * c["chance_low"], 100.0 * c["chance_high"], 100.0 * c["size_low"], 100.0 * c["size_high"], c["cases"].size(), c["years"], ", ".join(cases)]
	if not c["not_seen"].is_empty():
		text += " The measure compares a year with the years around it and misses the world crises of %s." % ", ".join(Array(c["not_seen"]).map(func(v): return str(v)))
	return text


## A tonnage of the food table: "-" where the group has none.
static func _mt(v: float) -> String:
	return "%.2f Mt" % v if v >= 0.005 else "-"


## Fills the Food window. `panels` is action_panels.gd.
func fill(_panels, body: VBoxContainer) -> void:
	if api == null:
		_label(body, "Food needs the player actions of the package.", 12, DIM_TEXT)
		return
	var f: Dictionary = api.food_status()
	if not f.get("available", false):
		_label(body, "This region has no food record.", 12, DIM_TEXT)
		return
	_label(body, "The fields of the map grow every day with the simulated weather and water; their harvest moves the country's production against its trend (FAOSTAT). Trade closes the gap to the consumption. Every tonne carries the water it took to grow: from the fields of the country (green rain water, blue irrigation water, grey water to dilute the fertiliser), or from abroad in the imports (virtual water, global averages of Mekonnen and Hoekstra 2011). Meat, milk and eggs count in tonnes only.", 12, DIM_TEXT)
	if not f.has("last"):
		_label(body, "The food balance is computed after the first autumn, when the year's fields are harvested.", 12, DIM_TEXT)
		return
	var y: Dictionary = f["last"]
	_label(body, "Harvest year %d" % y["year"], 15)
	var head := _row(body)
	for c in [["Group", 230], ["Harvest", 90], ["Trend", 80], ["Imports", 80], ["Exports", 80], ["Water per t", 110]]:
		_cell(head, c[0], c[1], DIM_TEXT, c[0] != "Group")
	for g in f.get("groups", []):
		var row := _row(body)
		_cell(row, g["name"], 230)
		_cell(row, _mt(g["production"]), 90, TEXT, true)
		_cell(row, _mt(g["trend"]), 80, DIM_TEXT, true)
		_cell(row, _mt(g["imports"]), 80, TEXT, true)
		_cell(row, _mt(g["exports"]), 80, TEXT, true)
		_cell(row, ("%.0f m3" % g["footprint"]) if g["water"] and g["footprint"] > 0.5 else "-", 110, DIM_TEXT, true)
	var irrigation := ""
	if y["irrigated_ha"] >= 1.0:
		irrigation = " (%.2f km3 of it irrigation: %.0f million m3 on %.0f ha with equipment)" % [y["wf_production_blue"], y["irrigation_mm3"], y["irrigated_ha"]]
	_label(body, "The country's fields used %.1f km3 of water%s; the imports carried %.1f km3 from abroad, the exports %.1f km3 out. %.0f %% of the water in the country's food lies abroad; the temperate crops cover %.0f %% of their consumption." % [
		y["wf_production"], irrigation, y["vw_import"], y["vw_export"], 100.0 * y["dependence"], 100.0 * y["self_sufficiency"]], 12, TEXT)
	var prices := "World food prices stood at %.0f %% of their trend%s; food prices for the households at %.0f %%, farm income at %.0f %% of the trend." % [
		100.0 * y["price_index"], _spike_note(y), 100.0 * y["consumer_index"], 100.0 * y["farm_income"]]
	if y["programme_meur_year"] >= 0.05:
		prices += " The food laws cost %.1f million EUR a year." % y["programme_meur_year"]
	_label(body, prices, 12, DIM_TEXT)
	if f.has("spikes"):
		ClassMark.add(body, "food_spikes")
		_label(body, spike_card(f["spikes"]), 12, DIM_TEXT)
	var h: Dictionary = f["history"]
	if h["year"].size() >= 2:
		var w := Chart.new("Year", "Water in the food", "km3 per year", 150.0)
		w.add_line(h["year"], h["wf_production"], Style.SERIES_MODEL, "Fields of the country", 2.0)
		w.add_line(h["year"], h["vw_import"], Style.SERIES_WARM, "Imports (from abroad)", 2.0)
		w.add_line(h["year"], h["vw_export"], Style.SERIES_EXTRA, "Exports", 1.5)
		w.add_line(h["year"], h["record_vw_import"], Style.SERIES_RECORD, "Imports, FAOSTAT trade", 1.0)
		w.end_labels = true
		w.whole_years = true
		body.add_child(w)
		var p := Chart.new("Year", "Food production and trade", "Mt per year", 140.0)
		p.add_line(h["year"], h["production"], Style.SERIES_MODEL, "Production (simulated harvests)", 2.0)
		p.add_line(h["year"], h["record_production"], Style.SERIES_RECORD, "Production, FAOSTAT", 1.0)
		p.add_line(h["year"], h["imports"], Style.SERIES_WARM, "Imports", 1.5)
		p.add_line(h["year"], h["exports"], Style.SERIES_EXTRA, "Exports", 1.5)
		p.end_labels = true
		p.whole_years = true
		body.add_child(p)
		var d := Chart.new("Year", "Dependence on water abroad", "share of the water in the food", 110.0)
		d.add_line(h["year"], h["dependence"], Style.SERIES_PLAYER, "Water from abroad", 2.0)
		d.add_line(h["year"], h["price_index"], Style.SERIES_COMPARE, "World food price index", 1.0)
		d.end_labels = true
		d.whole_years = true
		body.add_child(d)
	_label(body, "Levers: the food laws in the Law window (section Food and trade): protein crops instead of maize, an irrigation programme, domestic sourcing, a food reserve. Irrigation takes its water from the rivers and the groundwater of the map.", 11, DIM_TEXT)
