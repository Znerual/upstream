extends RefCounted
## The news beside the share market in the tab "Market" (market.gd; docs/modules/market.md, section 5): for a chosen season the
## stories of the newspaper that belong to the moves of the index, and the attention to them week by week. It reads
## `UpstreamActions.market_news` (sim/upstream-godot/src/market_news_api.rs) through the cache of economy.gd; nothing shows in a
## game without the simulated news.

const Style := preload("res://scripts/style.gd")
const Chart := preload("res://scripts/chart.gd")
const Layout := preload("res://scripts/layout.gd")
const Words := preload("res://scripts/explain_words.gd")

const NOTE := "Stories of the newspaper on the market, and on events that reach it through the output of the economy. The stories themselves move nothing."
## Weeks after the largest attention that the text compares with it.
const LATER := 4
const COLORS := [Style.SERIES_PLAYER, Style.SERIES_WARM, Style.SERIES_MODEL, Style.SERIES_EXTRA]


## How many seasons before the last one the chosen season lies; the last one after every turn.
static func chosen(economy) -> int:
	var choice: Array = economy._open.get("market_news", [])
	return choice[1] if not choice.is_empty() and choice[0] == economy._read("market")["time"] else 0


static func _choose(economy, ago: int) -> void:
	economy._open["market_news"] = [economy._read("market")["time"], ago]
	economy._again()


static func fill(economy, body: Control, past: Dictionary) -> void:
	var ago := chosen(economy)
	var d: Dictionary = economy._read("market_news:%d" % ago)
	if d.is_empty():
		return
	Style.gap(body, Style.SPACE_1)
	Style.text(body, "News of the season", "title")
	Style.text(body, NOTE, "small", true)
	_choice(economy, body, d, past, ago)
	if d["items"].is_empty():
		Style.text(body, "The newspaper printed no such story in this season.", "body", true)
		return
	var pair: Control = economy._pair(body)
	var list := VBoxContainer.new()
	list.add_theme_constant_override("separation", Style.SPACE_1)
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pair.add_child(list)
	var chart := Chart.new("Week from the start of the season", "Attention", "% of all attention", 190.0)
	chart.title = "How long it stayed in the news"
	chart.whole_years = true
	chart.max_y_ticks = 4
	chart.y_include = PackedFloat64Array([0.0])
	for i in d["items"].size():
		var item: Dictionary = d["items"][i]
		_story(economy, list, item)
		var y := PackedFloat64Array()
		var w: PackedFloat64Array = item["attention"]
		for k in w.size():
			# The line begins at zero in the week before the story.
			y.append(100.0 * w[k] if w[k] > 0.0 or (k + 1 < w.size() and w[k + 1] > 0.0) else NAN)
		chart.add_line(range(1, y.size() + 1), y, COLORS[i % COLORS.size()], item["label"])
	pair.add_child(chart)
	Style.text(body, "Attention falls within days, and a small rest stays for weeks. The rate was measured on 17 real events; the day of a story is drawn by chance.", "small", true)


## The chosen season with the change of the index in it, and the ways to another one.
static func _choice(economy, body: Control, d: Dictionary, past: Dictionary, ago: int) -> void:
	var row: Control = economy._line(body)
	var before: Button = economy._button(row, "◂ Season before", _choose.bind(economy, ago + 1))
	before.name = "NewsBefore"
	before.disabled = ago >= d["earliest"]
	var after: Button = economy._button(row, "Season after ▸", _choose.bind(economy, ago - 1))
	after.name = "NewsAfter"
	after.disabled = ago <= 0
	var index: PackedFloat64Array = past["index"]
	var at := index.size() - 1 - ago
	var l := Style.text(row, Layout.season_name(d["season"], d["year"], d["start"]), "data")
	l.name = "NewsSeason"
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	if at > 0:
		var change := Style.text(row, "Index %s" % economy.percent(100.0 * (index[at] / index[at - 1] - 1.0)), "label")
		change.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		change.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for older in d["seasons"]:
		if older > ago:
			var link: Button = economy._button(row, "Earlier news", _choose.bind(economy, older), "LinkLikeButton")
			link.name = "NewsEarlier"
			link.tooltip_text = "The next season back with such a story"
			break


static func _story(economy, list: Control, item: Dictionary) -> void:
	var sites = economy.explain.sites if economy.explain != null else null
	var row: Control = economy._line(list)
	row.set_meta("news", item["kind"])
	var words := VBoxContainer.new()
	words.add_theme_constant_override("separation", 0)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(words)
	Style.text(words, item["label"], "kicker")
	Style.text(words, Words.places(item["headline"], sites, true), "data", true)
	Style.text(words, Words.places(item["deck"], sites, true), "label", true)
	var weeks: PackedFloat64Array = item["attention"]
	var most := 0
	for i in weeks.size():
		if weeks[i] > weeks[most]:
			most = i
	var most_text := "Peak in week %d: %.0f %%." % [most + 1, 100.0 * weeks[most]]
	if most + LATER < weeks.size():
		most_text += " " + "Four weeks later: %.1f %%." % (100.0 * weeks[most + LATER])
	Style.text(words, most_text, "small", true)
	economy._why(row, item["link"])
	row.get_child(-1).size_flags_vertical = Control.SIZE_SHRINK_BEGIN
