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
		_check(found.filter(func(c): return c.has_method("label_problems") and c.has_data()).size() == 4, "tab: charts")
		_check(found.filter(func(c): return c.has_meta("firm")).size() == 3, "tab: firms")
		window.free()
	_check(economy.calls == 5, "tab: %d calls of the extension" % economy.calls)
	economy.free()
