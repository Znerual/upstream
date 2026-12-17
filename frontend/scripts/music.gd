extends Node
## The background music (docs/modules/audio.md): recorded pieces in shuffled order with a long silence after
## each, so that the music comes and goes instead of running on. The pieces are listed in
## `assets/music/playlist.cfg`; leaving one out or adding one needs no change here.
##
## audio.gd builds this node with its buses (none in a silent run) and shows `programme_into` in the About window.

const Style := preload("res://scripts/style.gd")

const DIR := "res://assets/music/"
const PLAYLIST := DIR + "playlist.cfg"
## Silence between two pieces, seconds (a random length in this range).
const PAUSE := [20.0, 60.0]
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
## Address of a licence that asks for attribution ("CC BY 3.0").
const LICENCE_ADDRESS := "https://creativecommons.org/licenses/by/%s/"

## The piece in play changed ("" in the silence between two).
signal piece_changed(id: String)

var pieces := {}  # id -> its section of the playlist
var playing := ""  # id of the piece in play, "" in a silence
var _player: AudioStreamPlayer
var _queue: Array = []  # ids still to come in this round
var _round: Array = []  # the round in play, whole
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


## A new round: every piece once in random order. The first pieces are none of the last ones of the round
## `before`, so that nothing returns early.
static func new_round(ids: Array, before: Array, rng: RandomNumberGenerator) -> Array:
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
	return order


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
		_round = new_round(pieces.keys(), _round, _rng)
		_queue = _round.duplicate()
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
	piece_changed.emit(id)


func _on_finished() -> void:
	if playing != "":
		_rest(_rng.randf_range(PAUSE[0], PAUSE[1]))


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
		title.text = piece.get("title", "Silence between two pieces")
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

