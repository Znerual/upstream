extends VBoxContainer
## New game: the mode of the run (docs/modules/modes.md), a part of the start screen
## (start_screen.gd). Three pages: a campaign of a chosen
## length, a scenario of the region with its briefing and sources, or the sandbox with its levers.
## The offers come from the rule tables through `UpstreamActions.modes_info`; this script holds no
## rules. It emits `chosen` with the dictionary of `UpstreamActions.configure_run`.
##
## Environment variables:
##   UPSTREAM_MODE=campaign:YEAR | scenario:ID | sandbox[:key=value,...]  start without asking; the
##       keys of the sandbox are those of configure_run (warming_k, demand_factor, emissions_path,
##       free_money, free_capital, all_knowledge)
##   UPSTREAM_ECONOMY=off  a new run without the economic model (read by the extension, `Campaign::load_run`)
##   UPSTREAM_MODE=ask[:campaign|scenario|sandbox]  open the start screen at New game, also in automated
##       runs; with UPSTREAM_SCREENSHOT the screen is saved and the game quits

const Style := preload("res://scripts/style.gd")
const PartyChoice := preload("res://scripts/party_choice.gd")
const Native := preload("res://scripts/native.gd")
const Actions := preload("res://scripts/actions.gd")
const ENV_VAR := "UPSTREAM_MODE"
const PAGES := [["campaign", "Campaign"], ["scenario", "Scenarios"], ["sandbox", "Sandbox"]]
const PAGE_SIZE := Vector2(980, 440)
const SIMPLE_TEXT := "Simple elections"
const SIMPLE_NOTE := "no political camps, government programmes and coalitions: an election is won or lost"
const ECONOMY_TEXT := "Economic model"
const ECONOMY_NOTE := "industries, firms and prices that react to floods and shortages; without it the economy grows on a fixed path"
const WARMING_STEP := 0.1
const DEMAND_STEP := 0.25

signal chosen(setup: Dictionary)

var _info := {}
var _buttons := {}
var _page: VBoxContainer
var _scenario := ""
var _levers := {}
var _simple := false  # simple elections, for campaigns and scenarios
var _economy := true  # the economic model, for every mode
var _party := {}  # the player's party (party_choice.gd)
var _party_row: PartyChoice


## The choice of the environment: {} for none or for `ask`.
static func from_env() -> Dictionary:
	var parts := OS.get_environment(ENV_VAR).split(":", true, 1)
	var value := parts[1] if parts.size() > 1 else ""
	match parts[0]:
		"campaign":
			var run := {"mode": "campaign", "end_year": int(value)}
			run.merge(PartyChoice.from_env())
			return run
		"scenario":
			return {"mode": "scenario", "scenario": value}
		"sandbox":
			var out := {"mode": "sandbox"}
			for entry in value.split(",", false):
				var kv := entry.split("=")
				if kv.size() == 2:
					out[kv[0]] = kv[1] == "1" if kv[0] in ["free_money", "free_capital", "all_knowledge", "amoc"] else (kv[1] if kv[0] == "emissions_path" else float(kv[1]))
			return out
	return {}


static func asked() -> bool:
	return OS.get_environment(ENV_VAR).begins_with("ask")


func setup(info: Dictionary) -> void:
	_info = info
	add_theme_constant_override("separation", Style.SPACE_2)
	var tabs := HBoxContainer.new()
	tabs.add_theme_constant_override("separation", Style.SPACE_2)
	add_child(tabs)
	for p in PAGES:
		var b := Button.new()
		b.text = p[1]
		b.toggle_mode = true
		b.custom_minimum_size = Vector2(130, 34)
		b.pressed.connect(show_page.bind(p[0]))
		tabs.add_child(b)
		_buttons[p[0]] = b
	Style.gap(self, Style.SPACE_1)
	_page = VBoxContainer.new()
	_page.custom_minimum_size = PAGE_SIZE
	_page.add_theme_constant_override("separation", Style.SPACE_3)
	add_child(_page)
	var first := OS.get_environment(ENV_VAR).get_slice(":", 1) if asked() and ":" in OS.get_environment(ENV_VAR) else "campaign"
	show_page(first if _buttons.has(first) else "campaign")


func show_page(id: String) -> void:
	for k in _buttons:
		_buttons[k].set_pressed_no_signal(k == id)
	for c in _page.get_children():
		_page.remove_child(c)
		c.queue_free()
	match id:
		"campaign":
			_campaign()
		"scenario":
			_scenarios()
		"sandbox":
			_sandbox()


func _choose(setup_dict: Dictionary) -> void:
	if setup_dict.is_empty():
		return
	setup_dict["economy"] = _economy
	chosen.emit(setup_dict)


func _play_button(parent: Control, text: String, setup_dict: Callable, primary := true) -> Button:
	var b := Button.new()
	b.text = text
	if primary:
		b.theme_type_variation = "PrimaryButton"
	b.custom_minimum_size = Vector2(130, 34)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.pressed.connect(func(): _choose(setup_dict.call()))
	parent.add_child(b)
	return b


# ---------------------------------------------------------------------------------------------
# Campaign
# ---------------------------------------------------------------------------------------------

func _campaign() -> void:
	Style.text(_page, "Run the water administration from %d on. At the end you get a score for safe drinking water, living rivers, sound finances and standing abroad, and a debrief of what happened and why. You can lose office on the way; after a completed campaign you may play on without a score." % _info["first_year"], "body", true)
	var rows: Array = _info["campaigns"].duplicate()
	rows.sort_custom(func(a, b): return a["end_year"] > b["end_year"])
	for i in rows.size():
		var c: Dictionary = rows[i]
		var card := PanelContainer.new()
		card.add_theme_stylebox_override("panel", Style.ink_box(Style.PAPER_PANEL, Style.INK_3, 1.2, 0, Style.SPACE_3))
		_page.add_child(card)
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", Style.SPACE_4)
		card.add_child(row)
		var text := VBoxContainer.new()
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(text)
		Style.text(text, "%d to %d" % [_info["first_year"], c["end_year"]], "title")
		Style.text(text, "%d seasons. %s" % [(c["end_year"] - _info["first_year"] + 1) * 4 - 1, c["note"]], "small", true)
		var year: int = c["end_year"]
		_play_button(row, "Play", func(): return _with_party({"mode": "campaign", "end_year": year, "simple_elections": _simple}), i == 0)
	_party_choice(_page)
	_simple_switch(_page)
	_economy_switch(_page)


## The player's party, where the elections have real ones.
func _party_choice(parent: Control) -> void:
	_party_row = null
	if _info.get("parties", {}).get("parties", []).is_empty():
		return
	_party_row = PartyChoice.new()
	_party_row.setup(_info["parties"], _party)
	_party_row.visible = not _simple
	parent.add_child(_party_row)


## The run with the chosen party; {} when the party cannot stand.
func _with_party(run: Dictionary) -> Dictionary:
	if _party_row == null or _simple:
		return run
	var choice := _party_row.choice()
	if not _party_row.accept(Native.make("UpstreamActions").party_refused(Actions.regions_dir(), Actions.region(), choice["party"], choice["party_name"])):
		return {}
	run.merge(choice)
	return run


## The switch for simple elections, off by default.
func _simple_switch(parent: Control) -> void:
	_switch(parent, "SimpleElections", SIMPLE_TEXT, SIMPLE_NOTE, _simple, func(on):
		_simple = on
		if is_instance_valid(_party_row):
			_party_row.visible = not on)


## The switch for the economic model, on by default. Without the tables of the map it is off and says why; a region
## that does not have the model shows none.
func _economy_switch(parent: Control) -> void:
	var offer: Dictionary = _info["economy"]
	if not offer["offered"]:
		return
	var missing: String = offer["missing"]
	var check := _switch(parent, "EconomicModel", ECONOMY_TEXT, ECONOMY_NOTE if missing == "" else missing, _economy and missing == "", func(on): _economy = on)
	check.disabled = missing != ""


func _switch(parent: Control, id: String, words: String, explained: String, pressed: bool, changed: Callable) -> CheckBox:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_3)
	parent.add_child(row)
	var check := CheckBox.new()
	check.name = id
	check.text = words
	check.button_pressed = pressed
	check.toggled.connect(changed)
	row.add_child(check)
	var note := Style.text(row, explained, "small", true)
	note.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	note.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return check


# ---------------------------------------------------------------------------------------------
# Scenarios
# ---------------------------------------------------------------------------------------------

func _scenarios() -> void:
	var list: Array = _info["scenarios"]
	if list.is_empty():
		Style.text(_page, "This region has no scenarios.", "body", true)
		return
	if _scenario == "":
		_scenario = list[0]["id"]
		for s in list:
			if s["blocked"] == "":
				_scenario = s["id"]
				break
	var row := HBoxContainer.new()
	row.size_flags_vertical = Control.SIZE_EXPAND_FILL
	row.add_theme_constant_override("separation", Style.SPACE_4)
	_page.add_child(row)
	var left := VBoxContainer.new()
	left.custom_minimum_size = Vector2(290, 0)
	left.add_theme_constant_override("separation", Style.SPACE_1)
	row.add_child(left)
	var shown := {}
	for s in list:
		var b := Button.new()
		b.toggle_mode = true
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.text = "%s\n%d to %d%s" % [s["title"], s["start_year"], s["end_year"], "" if s["blocked"] == "" else " · other map needed"]
		b.set_pressed_no_signal(s["id"] == _scenario)
		var id: String = s["id"]
		b.pressed.connect(func():
			_scenario = id
			show_page("scenario"))
		left.add_child(b)
		if id == _scenario:
			shown = s
	Style.vrule(row, Style.RULE)
	var side := VBoxContainer.new()
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.add_theme_constant_override("separation", Style.SPACE_2)
	row.add_child(side)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	side.add_child(scroll)
	var text := VBoxContainer.new()
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text.add_theme_constant_override("separation", Style.SPACE_2)
	scroll.add_child(text)
	Style.text(text, "Spring %d to autumn %d" % [shown["start_year"], shown["end_year"]], "kicker")
	Style.text(text, shown["title"], "headline", true)
	Style.text(text, shown["briefing"], "story", true)
	Style.gap(text, Style.SPACE_1)
	Style.text(text, "Your task", "title")
	Style.text(text, shown["task"], "body", true)
	for o in shown["objectives"]:
		Style.text(text, "– " + o, "body", true)
	Style.text(text, "Sources: " + "; ".join(shown["sources"].map(func(s): return s["text"])) + ".", "caption", true)
	_simple_switch(side)
	_economy_switch(side)
	var foot := HBoxContainer.new()
	foot.add_theme_constant_override("separation", Style.SPACE_3)
	side.add_child(foot)
	var why := Style.text(foot, shown["blocked"], "small", true, Style.CAUTION)
	why.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var id: String = shown["id"]
	var play := _play_button(foot, "Play", func(): return {"mode": "scenario", "scenario": id, "simple_elections": _simple})
	play.disabled = shown["blocked"] != ""


# ---------------------------------------------------------------------------------------------
# Sandbox
# ---------------------------------------------------------------------------------------------

func _sandbox() -> void:
	var b: Dictionary = _info["sandbox"]
	if _levers.is_empty():
		_levers = {"mode": "sandbox", "warming_k": 0.0, "demand_factor": 1.0, "emissions_path": "", "free_money": true, "free_capital": true, "all_knowledge": false}
	Style.text(_page, "Nothing ends the game before %d and nothing is scored. Set the world, then watch how the water responds. Warming, demand, money and political capital can be changed later in the Run window, a collapse of the Atlantic circulation until it begins; the emissions path and the knowledge are fixed at the start." % b["last_year"], "body", true)
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", Style.SPACE_4)
	grid.add_theme_constant_override("v_separation", Style.SPACE_3)
	_page.add_child(grid)
	lever_slider(grid, "Extra warming", b["warming_min_k"], b["warming_max_k"], WARMING_STEP, _levers["warming_k"],
		func(v): return "%+.1f °C on every day of the weather" % v, func(v): _levers["warming_k"] = v)
	lever_slider(grid, "Water demand", b["demand_min"], b["demand_max"], DEMAND_STEP, _levers["demand_factor"],
		func(v): return "%.2f times the demand of the record" % v, func(v): _levers["demand_factor"] = v)
	if not b["paths"].is_empty():
		Style.text(grid, "World emissions", "label")
		var options := OptionButton.new()
		options.custom_minimum_size = Vector2(360, 0)
		options.add_item("As the world acts (energy model)")
		for p in b["paths"]:
			options.add_item(p["name"])
			if p["id"] == _levers["emissions_path"]:
				options.select(options.item_count - 1)
		options.item_selected.connect(func(i): _levers["emissions_path"] = "" if i == 0 else b["paths"][i - 1]["id"])
		grid.add_child(options)
		Style.text(grid, "a fixed path of the climate projections", "small")
	for c in [["free_money", "Free money", "building and laws cost nothing"], ["free_capital", "Free political capital", "any law can be passed at once"], ["all_knowledge", "All knowledge", "every technology and view from the start"]]:
		Style.text(grid, c[1], "label")
		var check := CheckBox.new()
		check.text = "on"
		check.button_pressed = _levers[c[0]]
		var key: String = c[0]
		check.toggled.connect(func(on): _levers[key] = on)
		grid.add_child(check)
		Style.text(grid, c[2], "small")
	if not b["amoc"].is_empty():
		amoc_lever(_page, grid, b["amoc"], _levers, int(_info["first_year"]), false, func(): pass)
	_economy_switch(_page)
	Style.text(_page, b["note"], "caption", true)
	var foot := HBoxContainer.new()
	foot.alignment = BoxContainer.ALIGNMENT_END
	_page.add_child(foot)
	_play_button(foot, "Play", func(): return _levers.duplicate())


## The collapse of the Atlantic circulation: a switch, the year its decline begins and the share lost in the
## end, with what is known about its chance below the grid. `levers` is changed in place, `changed` called after it.
static func amoc_lever(page: Control, grid: GridContainer, range_of: Dictionary, levers: Dictionary, first_year: int, fixed: bool, changed: Callable) -> void:
	for x in [["amoc", false], ["amoc_year", maxi(range_of["year_default"], first_year)], ["amoc_strength", range_of["strength_default"]]]:
		if not levers.has(x[0]):
			levers[x[0]] = x[1]
	Style.text(grid, "Atlantic collapse", "label")
	var check := CheckBox.new()
	check.text = "on"
	check.button_pressed = levers["amoc"]
	check.disabled = fixed
	grid.add_child(check)
	Style.text(grid, "has begun and goes on" if fixed else "the circulation that warms Europe breaks down", "small")
	var row := grid.get_child_count()
	lever_slider(grid, "Decline begins", first_year, range_of["year_last"], 1.0, levers["amoc_year"],
		func(v): return "in %d, over %d years" % [v, range_of["decline_years"]], func(v):
			levers["amoc_year"] = int(v)
			changed.call())
	lever_slider(grid, "Strength lost", range_of["strength_min"], range_of["strength_max"], 0.05, levers["amoc_strength"],
		func(v): return "%.0f %% of the circulation in the end" % (100.0 * v), func(v):
			levers["amoc_strength"] = v
			changed.call())
	var sliders: Array[Node] = [grid.get_child(row + 1), grid.get_child(row + 4)]
	var enable := func(on: bool):
		for s in sliders:
			s.editable = on and not fixed
	enable.call(levers["amoc"])
	check.toggled.connect(func(on):
		levers["amoc"] = on
		enable.call(on)
		changed.call())
	Style.text(page, range_of["probability"], "small", true)


## A lever of the sandbox in a grid of three columns: name, slider, value in words (also used by the
## Run window, debrief.gd).
static func lever_slider(grid: GridContainer, name: String, low: float, high: float, step: float, value: float, words: Callable, changed: Callable) -> void:
	Style.text(grid, name, "label")
	var s := HSlider.new()
	s.min_value = low
	s.max_value = high
	s.step = step
	s.value = value
	s.custom_minimum_size = Vector2(360, 24)
	s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	grid.add_child(s)
	var t := Style.text(grid, words.call(value), "small")
	s.value_changed.connect(func(v):
		t.text = words.call(v)
		changed.call(v))
