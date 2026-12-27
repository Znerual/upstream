extends SceneTree
## Check of the accessors of the share market and of the simulated news (docs/modules/market.md, docs/modules/news.md) on the
## invented game of economy_fixture.py and market_fixture.py. Prints MARKET OK or MARKET FAIL.
##   godot --headless --path frontend -s res://scripts/market_checks.gd

const DataPaths := preload("res://scripts/data_paths.gd")
const Native := preload("res://scripts/native.gd")
const Economy := preload("res://scripts/economy.gd")
## From 1950 into the first simulated years.
const SEASONS := 325

var failures := 0


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("MARKET FAIL " + what)
		failures += 1


func _init() -> void:
	OS.set_environment("UPSTREAM_DEV_KEEP_OFFICE", "1")
	var sim = Native.make("UpstreamSim")
	var actions = Native.make("UpstreamActions")
	var regions := OS.get_environment("UPSTREAM_REGIONS")
	var err: String = actions.load(sim, DataPaths.package_dir(), regions, "austria", 1, 3.0)
	_check(err == "", err)
	if err == "":
		_run(actions)
	if failures == 0:
		print("MARKET OK")
	quit(0 if failures == 0 else 1)


func _run(actions) -> void:
	_check(actions.market_on(), "the market is off")
	_check(actions.market_season().is_empty(), "a market before the record")
	_check(actions.market_news(0).is_empty(), "news of a market before the record")
	for i in SEASONS:
		if not actions.advance_season():
			_check(false, "season %d: %s" % [i, actions.last_error()])
			return
	var now: Dictionary = actions.market_season()
	var past: Dictionary = actions.market_history()
	_check(now["simulated"] and now["index"] > 0.0 and now["dividend_yield"] > 0.0, "season: " + str(now))
	var n: int = past["index"].size()
	for key in ["time", "quarter", "financials", "others", "valuation", "dividend_yield"]:
		_check(past[key].size() == n, "history: length of " + key)
	_check(is_equal_approx(past["index"][n - 1], now["index"]) and is_equal_approx(past["time"][n - 1], now["time"]), "history does not end now")
	_check(past["simulated_from"] > 90 and past["simulated_from"] < n, "simulated from %s of %d" % [past["simulated_from"], n])
	_check(past["weeks"].size() == 13 and is_equal_approx(past["weeks"][12], now["index"]), "weekly points")
	var firms: Array = actions.market_firms()
	_check(firms.size() == 3, "listed firms: %d" % firms.size())
	for f in firms:
		_check(f["name"] != "" and f["industry"] != "" and f["label"] == "(simulated)" and f["history"].size() > 1, "firm: " + str(f))
	var fan: Dictionary = actions.market_fan(20)
	_check(fan["year"].size() == 20 and fan["p05"][19] < fan["p95"][19], "fan")
	_tab(actions, now)
	var news: Dictionary = actions.news_items()
	_check(news.has("index") and not news["items"].is_empty(), "no news")
	for x in news["items"]:
		_check(x["attention"].size() == 13 and x["headline"] != "" and not str(x).contains("{size}"), "item: " + str(x))
	var printed := 0
	for i in actions.news_count():
		for s in actions.news_page(i)["stories"]:
			var item: bool = str(s["id"]).begins_with("item:")
			printed += int(item)
			_check(s["link"] == "" or (item and i == actions.news_count() - 1), "a link of an old page: " + str(s))
			_check(not "{" in s["headline"] + s["deck"] + s["story"], "a gap in a text: " + str(s))
	_check(printed > 0, "no simulated item in the newspaper")
	_check(actions.news_archive().size() == actions.news_count(), "archive")
	print("market: %d quarters, index %.0f, %d items, %d printed" % [n, now["index"], news["items"].size(), printed])


## The tab "Market" of the Economy window from the figures of the extension; economy_window_checks.gd looks at its design.
func _tab(actions, now: Dictionary) -> void:
	var economy := Economy.new()
	economy.api = actions
	economy.tab = "market"
	_check("market" in economy.tabs(), "no tab")
	var parts: PackedFloat64Array = Economy.Market.parts(now)
	var sum := 0.0
	for p in parts:
		sum += p
	_check(absf(sum - now["change"]) < 1e-6, "the parts add up to %f of %f" % [sum, now["change"]])
	for turn in 2:
		var window := VBoxContainer.new()
		economy.fill(null, window)
		var found := window.find_children("*", "Control", true, false)
		_charts(found, 4)
		_check(found.filter(func(c): return c.has_meta("firm")).size() == 3, "tab: firms")
		window.free()
	_check(economy.calls == 6, "tab: %d calls of the extension" % economy.calls)
	for f in economy._read("market_firms")["firms"]:
		if f["failed"] or f["moves"].is_empty():
			continue
		var change: float = 100.0 * (f["history"][-1] / f["history"][-2] - 1.0)
		var points := 0.0
		for key in f["moves"]:
			points += f["moves"][key]
		_check(absf(100.0 * (exp(points / 100.0) - 1.0) - change) < 0.01, "the parts of %s give %f of %f" % [f["name"], points, change])
	_news(economy)
	economy.free()


## Every chart of the tab has data and names its axes and units.
func _charts(found: Array, count: int) -> void:
	var charts := found.filter(func(c): return c.has_method("label_problems"))
	_check(charts.size() == count, "tab: %d of %d charts" % [charts.size(), count])
	for c in charts:
		_check(c.has_data() and c.enlargeable, "tab: the chart %s is empty" % c.title)
		_check(c.label_problems().is_empty(), "tab: the chart %s: %s" % [c.title, c.label_problems()])


## The news beside the market: the seasons with stories, the stories in the list, and their attention as the model gives it.
func _news(economy) -> void:
	var now: Dictionary = economy._read("market_news:0")
	var past: Dictionary = economy._read("market_past")
	_check(now["earliest"] == past["time"].size() - past["simulated_from"] - 1, "market news: they begin %d seasons ago" % now["earliest"])
	_check(not now["seasons"].is_empty(), "market news: no season with any")
	var stories := 0
	for ago in now["seasons"]:
		var d: Dictionary = economy._read("market_news:%d" % ago)
		_check(not d["items"].is_empty() and d["season"] != "" and d["year"] == int(past["time"][-1 - ago] + (0.25 if d["season"] == "Winter" else 0.0)), "market news, %d seasons ago: %s" % [ago, d])
		for item in d["items"]:
			stories += 1
			var w: PackedFloat64Array = item["attention"]
			_check(item["headline"] != "" and item["label"] != "" and w.size() == (13 if ago == 0 else 26), "market news: " + str(item))
			var most := Array(w).max() as float
			_check(most > 0.0 and most <= 1.0 and (ago == 0 or w[-1] < 0.1 * most), "market news: the attention does not fall: " + str(w))
		economy._open["market_news"] = [economy._read("market")["time"], ago]
		var window := VBoxContainer.new()
		economy.fill(null, window)
		var found := window.find_children("*", "Control", true, false)
		_charts(found, 5)
		_check(found.filter(func(c): return c.has_meta("news")).size() == d["items"].size(), "tab: stories")
		for item in d["items"]:
			_check(found.any(func(c): return c.has_method("label_problems") and c.series.any(func(s): return s["name"] == item["label"])), "tab: no line for " + item["label"])
		window.free()
	print("market news: %d stories in %d seasons" % [stories, now["seasons"].size()])
