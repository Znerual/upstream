extends Node
## The background music (docs/modules/audio.md): a programme composed from recorded pieces. Slow, flowing and lively
## pieces and piano, guitar and strings take turns; two or three pieces make a set, and after a set the music rests
## while the water and the weather come forward (audio.gd plays them on `rest_started`). Every round has another order,
## and the programme goes on where the last game left it. The pieces are listed in `assets/music/playlist.cfg`; leaving
## one out or adding one needs no change here.
##
## audio.gd builds this node with its buses (none in a silent run) and shows `programme_into` in the About window.

const Style := preload("res://scripts/style.gd")

const DIR := "res://assets/music/"
const PLAYLIST := DIR + "playlist.cfg"
## Pause between two pieces of a set, seconds (a random length in this range).
const GAP := [8.0, 18.0]
## Rest after a set, in which only the water and the weather are heard, seconds.
const REST := [70.0, 120.0]
## A set ends after this many pieces, or with the piece that brings its music to this many seconds.
const SET_PIECES := 3
const SET_SECONDS := 8.0 * 60.0
## Silence before the first piece after the start of a game, seconds.
const FIRST_PAUSE := [3.0, 8.0]
## The pieces have their own fades at both ends; these are for a start and for a skipped piece, seconds.
const FADE_IN := 2.0
const FADE_OUT := 3.0
## Silence after a skipped piece, seconds.
const SKIP_PAUSE := 1.0
const QUIET_DB := -60.0
## Share of a round that keeps the pieces of the end of the round before away from its start.
const APART := 0.4
## Tries of the composer to better the order of a round by swapping two pieces.
const SWAPS := 1600
const SETTINGS := "user://settings.cfg"
const SECTION := "audio"
## Address of a licence that asks for attribution ("CC BY 3.0").
const LICENCE_ADDRESS := "https://creativecommons.org/licenses/by/%s/"

## The piece in play changed ("" in the silence between two).
signal piece_changed(id: String)
## A rest of `seconds` after a set begins. Comes before `piece_changed`, so that the listener can name it (`rest_title`).
signal rest_started(seconds: float)

var pieces := {}  # id -> its section of the playlist
var playing := ""  # id of the piece in play, "" in a silence
var _player: AudioStreamPlayer
var _queue: Array = []  # ids still to come in this round
var rest_title := ""  # what is heard in the rest, for the About window; "" in a short pause
var _heard: Array = []  # the ids played last, oldest first, at most one round
var _set_count := 0  # pieces and seconds of music in the set in play
var _set_seconds := 0.0
var _store := ""  # settings file that keeps the programme between two games, "" for none
var _pause := 0.0  # seconds of silence left
var _fade := 0.0  # dB per second, negative while a skipped piece fades out
var _rng := RandomNumberGenerator.new()


# ---------------------------------------------------------------------------------------------
# Rules that need no engine state (checked by audio_checks.gd)
# ---------------------------------------------------------------------------------------------

## The pieces in use whose recording is there: {id: {title, composer, performer, licence, ...}}.
static func load_playlist(path := PLAYLIST) -> Dictionary:
	var list := ConfigFile.new()
	var out := {}
	if list.load(path) != OK:
		push_warning("music: %s does not load" % path)
		return out
	for id in list.get_sections():
		if not bool(list.get_value(id, "use", false)):
			continue
		if not ResourceLoader.exists(DIR + id + ".ogg"):
			push_warning("music: %s%s.ogg is missing (scripts/fetch_audio.py)" % [DIR, id])
			continue
		var piece := {}
		for key in list.get_section_keys(id):
			piece[key] = list.get_value(id, key)
		out[id] = piece
	return out


## A new round: every piece once. The first pieces are none of the last ones `before`, so that nothing returns early;
## with the table of the `pieces` the order is then bettered by swaps until neighbours differ (`cost`).
static func new_round(ids: Array, before: Array, rng: RandomNumberGenerator, pieces := {}) -> Array:
	var order := ids.duplicate()
	for i in range(order.size() - 1, 0, -1):
		_swap(order, i, rng.randi_range(0, i))
	var apart := int(APART * order.size())
	if order.size() > 1:
		apart = maxi(apart, 1)
	var recent := before.slice(maxi(before.size() - apart, 0))
	for i in apart:
		if order[i] in recent:
			var later := range(apart, order.size()).filter(func(k): return not order[k] in recent)
			if not later.is_empty():
				_swap(order, i, later[rng.randi() % later.size()])
	if pieces.is_empty() or order.size() < 3:
		return order
	var best := cost(order, before, pieces)
	for k in SWAPS:
		if best <= 0.0:
			break
		var a := rng.randi() % order.size()
		var b := rng.randi() % order.size()
		# A piece heard lately stays out of the beginning.
		if a == b or (mini(a, b) < apart and (order[a] in recent or order[b] in recent)):
			continue
		_swap(order, a, b)
		var now := cost(order, before, pieces)
		if now <= best:
			best = now
		else:
			_swap(order, a, b)
	return order


## How much an order repeats itself, 0 for not at all: neighbours of the same pace, of the same instrument, by the same
## player or composer; four pieces without a lively one; two pieces that followed each other in the round `before` too.
static func cost(order: Array, before: Array, pieces: Dictionary) -> float:
	var out := 0.0
	var known := before.filter(func(id): return pieces.has(id))
	var line: Array = ([known[-1]] if not known.is_empty() else []) + order
	var pairs := {}
	for i in range(1, known.size()):
		pairs[known[i - 1]] = known[i]
	var calm := 0  # pieces since the last lively one
	for i in line.size():
		var piece: Dictionary = pieces[line[i]]
		calm = 0 if int(piece.get("pace", 2)) == 3 else calm + 1
		if calm > 3:
			out += 2.0
		if i == 0:
			continue
		var last: Dictionary = pieces[line[i - 1]]
		if piece.get("pace", 2) == last.get("pace", 2):
			out += 3.0
		if piece.get("group", "") == last.get("group", ""):
			out += 3.0
		if piece.get("performer", "") == last.get("performer", "") or piece.get("composer", "") == last.get("composer", ""):
			out += 2.0
		if pairs.get(line[i - 1], "") == line[i]:
			out += 2.0
	return out


## Whether a rest follows: `count` pieces and `seconds` of music in the set so far, `chance` 0 to 1. A single piece makes
## no set unless it is long, and two pieces are enough every other time.
static func ends_set(count: int, seconds: float, chance: float) -> bool:
	return count >= SET_PIECES or seconds >= SET_SECONDS or (count == SET_PIECES - 1 and chance < 0.5)


## The programme kept in the settings: {queue, heard}, only ids that are still in use.
static func load_programme(path: String, pieces: Dictionary) -> Dictionary:
	var cfg := ConfigFile.new()
	var out := {"queue": [], "heard": []}
	if path == "" or cfg.load(path) != OK:
		return out
	for key in out:
		var ids = cfg.get_value(SECTION, "programme_" + key, [])
		if ids is Array:
			for id in ids:
				if pieces.has(id) and not id in out[key]:
					out[key].append(id)
	return out


static func save_programme(path: String, queue: Array, heard: Array) -> void:
	if path == "":
		return
	var cfg := ConfigFile.new()
	cfg.load(path)
	cfg.set_value(SECTION, "programme_queue", queue)
	cfg.set_value(SECTION, "programme_heard", heard)
	cfg.save(path)


static func _swap(list: Array, a: int, b: int) -> void:
	var kept = list[a]
	list[a] = list[b]
	list[b] = kept


# ---------------------------------------------------------------------------------------------
# Playing
# ---------------------------------------------------------------------------------------------

func setup(bus: String) -> void:
	_rng.randomize()
	pieces = load_playlist()
	# A check without a screen leaves the programme of the player alone.
	_store = "" if DisplayServer.get_name() == "headless" else SETTINGS
	var kept := load_programme(_store, pieces)
	_queue = kept["queue"]
	_heard = kept["heard"]
	_player = AudioStreamPlayer.new()
	_player.bus = bus
	_player.finished.connect(_on_finished)
	add_child(_player)
	_pause = _rng.randf_range(FIRST_PAUSE[0], FIRST_PAUSE[1])


func _exit_tree() -> void:
	_player.stop()
	_player.stream = null


func _process(delta: float) -> void:
	if playing == "":
		_pause -= delta
		if _pause <= 0.0 and not pieces.is_empty():
			_start_next()
		return
	if _fade != 0.0:
		_player.volume_db = clampf(_player.volume_db + _fade * delta, QUIET_DB, 0.0)
		if _fade > 0.0 and _player.volume_db >= 0.0:
			_fade = 0.0
		elif _fade < 0.0 and _player.volume_db <= QUIET_DB:
			_player.stop()
			_rest(SKIP_PAUSE)


func _start_next() -> void:
	if _queue.is_empty():
		_queue = new_round(pieces.keys(), _heard, _rng, pieces)
	var id: String = _queue.pop_front()
	var stream := load(DIR + id + ".ogg") as AudioStream
	if stream == null:
		pieces.erase(id)
		return
	_player.stream = stream
	_player.volume_db = QUIET_DB
	_fade = -QUIET_DB / FADE_IN
	_player.play()
	playing = id
	rest_title = ""
	_set_count += 1
	_set_seconds += stream.get_length()
	_heard.erase(id)
	_heard.append(id)
	_heard = _heard.slice(maxi(_heard.size() - pieces.size(), 0))
	save_programme(_store, _queue, _heard)
	piece_changed.emit(id)


func _on_finished() -> void:
	if playing == "":
		return
	if not ends_set(_set_count, _set_seconds, _rng.randf()):
		_rest(_rng.randf_range(GAP[0], GAP[1]))
		return
	_set_count = 0
	_set_seconds = 0.0
	var seconds := _rng.randf_range(REST[0], REST[1])
	rest_started.emit(seconds)
	_rest(seconds)


func _rest(seconds: float) -> void:
	_fade = 0.0
	_pause = seconds
	_player.stream = null
	playing = ""
	piece_changed.emit("")


## The player asks for another piece: the one in play fades out; in a silence the next one starts at once.
func skip() -> void:
	if playing == "":
		_pause = 0.0
	else:
		_fade = QUIET_DB / FADE_OUT


# ---------------------------------------------------------------------------------------------
# In the About window
# ---------------------------------------------------------------------------------------------

## The piece in play with "Next piece".
func playing_into(parent: Control) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", Style.SPACE_2)
	parent.add_child(row)
	var lines := VBoxContainer.new()
	lines.add_theme_constant_override("separation", 0)
	lines.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(lines)
	var title := Style.text(lines, "", "small", true)
	var credit := HFlowContainer.new()
	credit.add_theme_constant_override("h_separation", Style.SPACE_2)
	lines.add_child(credit)
	var parts := [Style.text(credit, "", "caption"), Style.text(credit, "", "caption"), Style.text(credit, "", "caption")]
	var button := Button.new()
	button.text = "Next piece"
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	button.disabled = pieces.is_empty()
	button.pressed.connect(skip)
	row.add_child(button)
	var show := func(id: String):
		var piece: Dictionary = pieces.get(id, {})
		title.text = piece.get("title", rest_title if rest_title != "" else "Short pause")
		var texts := [piece.get("composer", ""), piece.get("performer", ""), piece.get("licence", "")]
		if piece.get("performer", "").begins_with(texts[0]):
			texts[0] = ""  # plays an own piece: the name once
		for i in 3:
			parts[i].text = texts[i]
			parts[i].visible = texts[i] != ""
	show.call(playing)
	piece_changed.connect(show)
	row.tree_exiting.connect(func():
		if piece_changed.is_connected(show):
			piece_changed.disconnect(show))


## The credits of all pieces, folded: what plays, who plays it, under which licence.
func credits_into(outer: Control) -> void:
	var head := Button.new()
	head.text = "All pieces and their credits"
	head.toggle_mode = true
	head.theme_type_variation = "QuietButton"
	head.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	outer.add_child(head)
	var parent := VBoxContainer.new()
	parent.visible = false
	outer.add_child(parent)
	head.toggled.connect(func(open: bool): parent.visible = open)
	var grid := GridContainer.new()
	grid.columns = 4
	grid.add_theme_constant_override("h_separation", Style.SPACE_3)
	grid.add_theme_constant_override("v_separation", 0)
	parent.add_child(grid)
	var addresses := []
	for id in pieces:
		var piece: Dictionary = pieces[id]
		Style.text(grid, piece["title"], "caption", true).tooltip_text = piece["page"]
		for key in ["composer", "performer", "licence"]:
			Style.text(grid, piece[key], "caption")
		var licence: String = piece["licence"]
		if licence.begins_with("CC BY "):
			var address := LICENCE_ADDRESS % licence.get_slice(" ", 2)
			if not address in addresses:
				addresses.append(address)
	for address in addresses:
		Style.text(parent, address, "caption")
	Style.text(parent, "The recordings were cut, faded at the ends and brought to one loudness for the game. Their sources are in CREDITS.md.", "caption", true)

