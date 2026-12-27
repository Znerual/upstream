extends SceneTree
## Check of the sound (audio.gd, music.gd, scripts/fetch_audio.py, scripts/make_sounds.py): the mixing rules, the stored settings, that
## the sound files are present and well formed (peak, clipping, DC offset and the loop seam, measured
## on the samples the engine loaded), that the hooks do nothing without an instance, that a headless run
## makes no sound, the playlist (files, credits, licences, order without early repeats), and a live run on the dummy audio driver (the buses exist, every layer plays, the
## mix on the master bus stays below full scale). Prints AUDIO OK. Run:
##   godot --headless --path frontend -s res://scripts/audio_checks.gd

const Audio := preload("res://scripts/audio.gd")
const Music := preload("res://scripts/music.gd")
## Licences a recording may have (no share-alike, non-commercial or no-derivatives terms).
const LICENCES := ["CC0 1.0", "Public domain", "CC BY 3.0", "CC BY 4.0"]
## The piece that the levels are compared with, of middle loudness. The first seconds of the quietest pieces (dvorak-romanza,
## grieg-morning: peaks of -18 to -23 dB) are no louder than the interlude "the river" (-19 to -22 dB) and quieter than the
## height of "wind in the trees" (-16 dB), so no interlude is quieter than every passage of the music.
const FIRST_PIECE := "bach-prelude-c"

var _failed := 0


func _fail(message: String) -> void:
	printerr("AUDIO FAIL: ", message)
	_failed += 1


func _expect(ok: bool, message: String) -> void:
	if not ok:
		_fail(message)


func _initialize() -> void:
	await process_frame
	await _run()
	print("AUDIO OK" if _failed == 0 else "AUDIO: %d failed" % _failed)
	quit(1 if _failed > 0 else 0)


func _run() -> void:
	_rules()
	_settings()
	_files()
	_playlist()
	_order()
	_programme()
	_rests()
	_no_instance()
	await _live()
	await _live_music()


func _rules() -> void:
	_expect(not Audio.available(), "a headless run must make no sound")
	var dry := Audio.mix({"season": "summer", "rain": 0.0, "wind": 0.3, "flow": 1.0})
	var wet := Audio.mix({"season": "summer", "rain": 0.5, "wind": 0.3, "flow": 1.0})
	var storm := Audio.mix({"season": "summer", "rain": 1.0, "wind": 0.3, "flow": 1.0})
	_expect(dry["rain_light"] <= Audio.SILENT_DB + 1.0 and dry["rain_heavy"] <= Audio.SILENT_DB + 1.0, "no rain sound on a dry day")
	_expect(wet["rain_light"] > dry["rain_light"] + 20.0, "rain is louder than none")
	_expect(storm["rain_heavy"] > wet["rain_heavy"] and storm["rain_heavy"] > -10.0, "the downpour fades in with the intensity")
	var windy := Audio.mix({"season": "summer", "wind": 1.0})
	var calm := Audio.mix({"season": "summer", "wind": 0.0})
	_expect(windy["wind"] > calm["wind"] + 15.0, "wind follows the wind")
	_expect(calm["wind"] <= Audio.SILENT_DB, "no wind sound without wind")
	var low := Audio.mix({"season": "summer", "flow": 0.5})
	var high := Audio.mix({"season": "summer", "flow": 3.0})
	_expect(high["river"] > low["river"] + 8.0, "the river follows the flow")
	var winter := Audio.mix({"season": "Winter", "wind": 0.4, "flow": 1.0})
	var autumn := Audio.mix({"season": "Autumn", "wind": 0.4, "flow": 1.0})
	_expect(winter["wind"] < autumn["wind"] - 3.0 and winter["river"] < autumn["river"] - 3.0, "winter is quieter")
	_expect(winter["cutoff"] < 5000.0 and autumn["cutoff"] >= Audio.OPEN_CUTOFF, "winter rolls off the treble")
	var snow := Audio.mix({"season": "winter", "rain": 0.8, "snow": true})
	_expect(snow["rain_light"] <= Audio.SILENT_DB + 1.0 and snow["rain_heavy"] <= Audio.SILENT_DB + 1.0, "snowfall makes no rain sound")
	for state in [{"rain": 1.0, "wind": 1.0, "flow": 4.0}, {"rain": 0.0, "wind": 0.0, "flow": 0.01}, {}]:
		for layer in Audio.mix(state).values():
			_expect(is_finite(layer), "a layer gain is not finite")
	_expect(Audio.volume_db(0.0) <= -80.0 and absf(Audio.volume_db(1.0)) < 0.001, "volume to dB")
	var data := {"rain": [0.0, 15.0, 4.0], "snow": [0.0, 0.0, 6.0], "max": [0.0, 70.0, 12.0], "wind": [1.0, 9.0, 4.0]}
	_expect(Audio.day_state(data, 1, "summer", 1.0)["rain"] > 0.8, "a storm day is intense")
	_expect(Audio.day_state(data, 2, "winter", 1.0)["snow"] and Audio.day_state(data, 2, "winter", 1.0)["rain"] == 0.0, "a snow day is snow")
	_expect(Audio.day_state(data, 0, "summer", 1.0)["rain"] == 0.0, "a dry day has no rain")


func _settings() -> void:
	var path := "user://audio_check.cfg"
	DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	var fresh := Audio.load_settings(path)
	for bus in Audio.BUSES:
		_expect(is_equal_approx(fresh[bus]["volume"], Audio.DEFAULT_VOLUME[bus]) and not fresh[bus]["mute"], "default settings of " + bus)
		_expect(Audio.DEFAULT_VOLUME[bus] <= 0.85, "moderate default volume of " + bus)
	Audio.save_setting(Audio.AMBIENCE, 0.35, true, path)
	var cfg := ConfigFile.new()
	cfg.set_value("map", "detail", "fine")
	cfg.load(path)
	cfg.set_value("map", "detail", "fine")
	cfg.save(path)
	Audio.save_setting(Audio.MASTER, 2.0, false, path)
	var back := Audio.load_settings(path)
	_expect(absf(back[Audio.AMBIENCE]["volume"] - 0.35) < 0.001 and back[Audio.AMBIENCE]["mute"], "stored volume and mute are read back")
	_expect(back[Audio.MASTER]["volume"] <= 1.0, "a stored volume above 1 is clamped")
	var kept := ConfigFile.new()
	kept.load(path)
	_expect(kept.get_value("map", "detail", "") == "fine", "saving a sound setting keeps the other settings")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(path))


func _files() -> void:
	for name in Audio.LOOPS + Audio.THUNDER + Audio.SHOTS:
		_ogg(name)
	for name in Audio.UI:
		var stream = load(Audio.path_of(name))
		if not (stream is AudioStreamWAV):
			_fail("%s does not load as a WAV stream" % Audio.path_of(name))
			continue
		var wav: AudioStreamWAV = stream
		_expect(wav.format == AudioStreamWAV.FORMAT_16_BITS and not wav.stereo, name + " is mono 16 bit")
		var bytes: PackedByteArray = wav.data
		var n := bytes.size() / 2
		var peak := 0
		var sum := 0
		for i in n:
			var v := bytes.decode_s16(i * 2)
			peak = maxi(peak, absi(v))
			sum += v
		_expect(peak < 32767 * 0.89, "%s peaks at %.1f dBFS (limit -1)" % [name, _db(peak / 32768.0)])
		_expect(absf(float(sum) / n) / 32768.0 < 0.002, name + " has a DC offset")
		_expect(wav.loop_mode == AudioStreamWAV.LOOP_DISABLED, name + ": no loop")
		_expect(absi(bytes.decode_s16(0)) < 0.004 * 32768 and absi(bytes.decode_s16((n - 1) * 2)) < 0.004 * 32768, name + " starts or ends with a click")


## An Ogg sound of the ambience as the engine decodes it: the peak, and for a loop what happens where it
## starts again (decoded past its end).
func _ogg(name: String) -> void:
	var stream = load(Audio.path_of(name))
	if not (stream is AudioStreamOggVorbis):
		_fail("%s does not load as an Ogg stream" % Audio.path_of(name))
		return
	var loops: bool = name in Audio.LOOPS
	_expect(stream.loop == loops and stream.loop_offset == 0.0, name + ": loop mode of the import")
	var seconds: float = stream.get_length()
	var rate := AudioServer.get_mix_rate()
	var x := _decode(stream, seconds + (1.0 if loops else 0.0))
	var peak := 0.0
	for v in x:
		peak = maxf(peak, maxf(absf(v.x), absf(v.y)))
	_expect(peak > 0.05 and peak < 0.89, "%s peaks at %.1f dBFS" % [name, _db(peak)])
	if not loops:
		_expect(x[0].length() < 0.01, name + " starts with a click")
		return
	var seam := int(seconds * rate)
	# The largest step within 5 ms of the loop point against the largest one in the body of the loop.
	var near := int(0.005 * rate)
	var jump := 0.0
	var body := 0.0
	for i in range(1, x.size()):
		var step := (x[i] - x[i - 1]).length()
		if absi(i - seam) <= near:
			jump = maxf(jump, step)
		else:
			body = maxf(body, step)
	var level := _db(_rms(x, seam, seam + int(0.5 * rate))) - _db(_rms(x, seam - int(0.5 * rate), seam))
	print("  %s: %.2f s, peak %.1f dBFS, step at the loop point %.2f of the largest one, level %+.1f dB" % [name, seconds, _db(peak), jump / body, level])
	_expect(jump < body, name + ": a click at the loop point")
	_expect(absf(level) < 3.0, "%s: the level changes by %.1f dB at the loop point" % [name, level])


func _decode(stream: AudioStream, seconds: float) -> PackedVector2Array:
	var playback := stream.instantiate_playback()
	playback.start(0.0)
	return playback.mix_audio(1.0, int(seconds * AudioServer.get_mix_rate()))


func _rms(x: PackedVector2Array, from: int, to: int) -> float:
	var sum := 0.0
	for i in range(from, mini(to, x.size())):
		sum += x[i].length_squared() / 2.0
	return sqrt(sum / (to - from))


func _db(value: float) -> float:
	return 20.0 * log(maxf(value, 1e-9)) / log(10.0)


## Every piece in use has its file, its credits and a licence that a release may ship; no file is left over.
func _playlist() -> void:
	var list := ConfigFile.new()
	_expect(list.load(Music.PLAYLIST) == OK, "the playlist loads")
	var pieces := Music.load_playlist()
	var total := 0.0
	for id in list.get_sections():
		for key in ["title", "composer", "performer", "licence", "page", "url", "sha256", "retrieved"]:
			_expect(str(list.get_value(id, key, "")) != "", "%s: no %s in the playlist" % [id, key])
		_expect(list.get_value(id, "licence", "") in LICENCES, "%s: licence %s" % [id, list.get_value(id, "licence", "")])
		if not bool(list.get_value(id, "use", false)):
			continue
		_expect(pieces.has(id), "%s is in use but its recording is missing" % id)
		if not pieces.has(id):
			continue
		var stream = load(Music.DIR + id + ".ogg")
		_expect(stream is AudioStreamOggVorbis and not stream.loop, id + " is an Ogg stream that plays once")
		var start := _decode(stream, 8.0)
		_expect(_rms(start, 0, start.size()) > 0.003, id + " is silent in its first seconds")
		total += stream.get_length()
	for file in ResourceLoader.list_directory(Music.DIR):
		if file.ends_with(".ogg"):
			_expect(pieces.has(file.get_basename()), file + " is not in use in the playlist")
	print("  music: %d pieces, %.1f minutes" % [pieces.size(), total / 60.0])
	_expect(pieces.size() >= 8 and total > 30 * 60.0, "enough music")


## Rounds: every piece once, and at least two fifths of a round between two plays of the same one.
func _order() -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 7
	for count in [1, 2, 3, 11, 14]:
		var ids := range(count)
		var before: Array = []
		var played: Array = []
		for i in 200:
			before = Music.new_round(ids, before, rng)
			var sorted := before.duplicate()
			sorted.sort()
			_expect(sorted == ids, "a round plays every piece once")
			played.append_array(before)
		var nearest := played.size()
		var last := {}
		for i in played.size():
			if last.has(played[i]):
				nearest = mini(nearest, i - last[played[i]])
			last[played[i]] = i
		_expect(nearest > int(Music.APART * count) or count == 1, "%d pieces: one returns after %d" % [count, nearest])


## The programme of the real pieces: slow and lively, piano, guitar and strings take turns, no round repeats another, sets
## and rests have their length, and the programme survives the end of the game.
func _programme() -> void:
	var pieces := Music.load_playlist()
	for id in pieces:
		_expect(int(pieces[id].get("pace", 0)) in [1, 2, 3] and pieces[id].get("group", "") in ["piano", "guitar", "strings"], "%s has a pace and a group" % id)
	var rng := RandomNumberGenerator.new()
	rng.seed = 11
	var before: Array = []
	var alike := 0  # neighbours of the same pace or instrument
	var again := 0  # pairs that return in the next round
	var orders := {}
	var slowest := 0.0
	var rounds := 60
	for i in rounds:
		var started := Time.get_ticks_usec()
		var order := Music.new_round(pieces.keys(), before, rng, pieces)
		slowest = maxf(slowest, (Time.get_ticks_usec() - started) / 1000.0)
		orders[",".join(order)] = true
		var old := ",".join(before)
		for k in range(1, order.size()):
			var a: Dictionary = pieces[order[k - 1]]
			var b: Dictionary = pieces[order[k]]
			alike += int(a["pace"] == b["pace"] or a["group"] == b["group"])
			again += int(("%s,%s" % [order[k - 1], order[k]]) in old)
		before = order
	var pairs := float(rounds * (pieces.size() - 1))
	print("  programme: %.1f %% of neighbours alike, %.1f %% of pairs return in the next round, composed in at most %.0f ms" % [100.0 * alike / pairs, 100.0 * again / pairs, slowest])
	print("  a round: " + ", ".join(before.map(func(id): return "%s (%d)" % [id, pieces[id]["pace"]])))
	_expect(orders.size() == rounds, "no round is like another")
	_expect(alike / pairs < 0.05, "neighbours differ in pace and instrument")
	_expect(again / pairs < 0.03, "pairs do not return in the next round")
	_expect(not Music.ends_set(1, 200.0, 0.0), "one short piece is no set")
	_expect(Music.ends_set(3, 300.0, 0.9) and Music.ends_set(2, 300.0, 0.1) and not Music.ends_set(2, 300.0, 0.9), "two or three pieces make a set")
	_expect(Music.REST[0] > 3.0 * Music.GAP[1], "a rest is much longer than the pause inside a set")
	var path := "user://audio_check_programme.cfg"
	Audio.save_setting(Audio.MUSIC, 0.35, false, path)
	Music.save_programme(path, before.slice(3), before.slice(0, 3) + ["gone"])
	var kept := Music.load_programme(path, pieces)
	_expect(kept["queue"] == before.slice(3) and kept["heard"] == before.slice(0, 3), "the programme goes on after a restart")
	_expect(absf(Audio.load_settings(path)[Audio.MUSIC]["volume"] - 0.35) < 0.001, "the programme leaves the volumes alone")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(path))


## The rests of the music: the layers of the scene come forward, rain only where the season has it.
func _rests() -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 3
	for season in ["spring", "summer", "autumn", "winter"]:
		var last := ""
		for i in 20:
			var scene := Audio.pick_scene(season, last, rng)
			_expect(scene != last, "no scene twice in a row")
			_expect(season != "winter" or not Audio.SCENES[scene].has("rain"), "no rain in winter")
			last = scene
	var state := {"season": "summer", "rain": 0.0, "wind": 0.0, "flow": 1.0}
	var bed := Audio.mix(state)
	for id in Audio.SCENES:
		var scene: Dictionary = Audio.SCENES[id]
		var none := Audio.mix_rest(state, scene, 0.0, 0.0, false)
		var full := Audio.mix_rest(state, scene, 1.0, 1.0, false)
		var playback := Audio.mix_rest(state, scene, 1.0, 1.0, true)
		_expect(none == bed, id + ": the scene begins from the bed")
		_expect(full["river"] >= bed["river"] + 4.0, id + ": the river comes forward")
		_expect((full["rain_light"] > -20.0) == scene.has("rain"), id + ": rain")
		_expect((full["wind"] > -20.0) == scene.has("wind"), id + ": wind")
		_expect(playback["rain_light"] == bed["rain_light"] and playback["wind"] == bed["wind"], id + ": no invented weather during a playback")
		var winter := {"season": "winter", "rain": 0.0, "wind": 0.0, "flow": 0.5}
		_expect(Audio.mix_rest(winter, scene, 1.0, 1.0, false)["river"] > Audio.mix(winter)["river"] + 8.0, id + ": also low water in winter comes forward")
		for name in Audio.LOOPS:
			_expect(full[name] <= Audio.LIFT_TOP, "%s: %s within the scale" % [id, name])


## The hooks of the game do nothing without an instance.
func _no_instance() -> void:
	_expect(Audio.instance == null, "no instance in a headless run")
	Audio.cue("stamp")
	Audio.on_season({"season": "Winter", "mean_discharge": 1.0})
	Audio.on_weather_day({}, 0, false)
	Audio.on_weather_end()
	Audio.on_weather_event("flash_flood")
	Audio.settings_into(null)
	Audio.attach(root, null)
	_expect(Audio.instance == null, "attach in a headless run builds nothing")
	_expect(AudioServer.get_bus_index(Audio.AMBIENCE) < 0, "the buses are not built in a headless run")


## A live run on the dummy driver: the buses, the players and the level of the mix on the master bus.
func _live() -> void:
	OS.set_environment(Audio.ENV_VAR, "1")
	Audio.attach(root, null)
	var audio = Audio.instance
	if audio == null:
		_fail("the instance was not built with UPSTREAM_AUDIO=1")
		return
	audio._rng.seed = 1  # the same places in the recordings in every run
	audio._music._pause = 1000.0  # the ambience alone; the music follows in _live_music
	for bus in Audio.BUSES:
		_expect(AudioServer.get_bus_index(bus) >= 0, "bus " + bus)
	_expect(AudioServer.get_bus_send(AudioServer.get_bus_index(Audio.AMBIENCE)) == &"Master", "the ambience bus sends to the master bus")
	# A heavy summer storm day: rain, wind and river play, thunder follows.
	var data := {"rain": [14.0], "snow": [0.0], "max": [70.0], "wind": [6.0]}
	audio.season_played({"season": "Summer", "mean_discharge": 3.0})
	audio.weather_day(data, 0, true)
	var storm := await _measure(2.5)
	print("  storm day: level %.1f dB, peak %.1f dB, players: %s" % [storm["level"], storm["peak"], _playing(audio)])
	_expect(storm["level"] > -60.0, "the storm day is audible on the master bus (%.1f dB)" % storm["level"])
	_expect(storm["peak"] < -0.5, "the storm day stays below full scale on the master bus (%.1f dB)" % storm["peak"])
	_expect(audio._players["rain_heavy"].playing and audio._players["wind"].playing and audio._players["river"].playing, "rain, wind and river play in a storm")
	audio.weather_end()
	audio.season_played({"season": "Winter", "mean_discharge": 1.0})
	_expect(audio._thunder_at.is_empty(), "no thunder is left for the next season")
	# The recorded rolls take up to 17 s to die away; the winter is measured after them.
	var waited := 0.0
	while audio._one_shot.any(func(p): return p.playing) and waited < 20.0:
		await _measure(0.25)  # of the sound: the rolls end with it, not with the clock
		waited += 0.25
	print("  thunder died away after %.1f s" % waited)
	_expect(waited < 20.0, "the thunder ends")
	await create_timer(3.0).timeout
	var winter := await _measure(2.0)
	print("  quiet winter: level %.1f dB, peak %.1f dB, players: %s" % [winter["level"], winter["peak"], _playing(audio)])
	_expect(winter["level"] < storm["level"] - 3.0, "winter is quieter than a storm (%.1f against %.1f dB)" % [winter["level"], storm["level"]])
	_expect(not audio._players["rain_heavy"].playing and not audio._players["rain_light"].playing, "no rain players in winter")
	# Mute and volume reach the buses.
	audio.apply_settings({"Master": {"volume": 0.8, "mute": true}, "Music": {"volume": 0.8, "mute": true}, "Ambience": {"volume": 0.6, "mute": false}, "Interface": {"volume": 0.7, "mute": false}})
	_expect(AudioServer.is_bus_mute(AudioServer.get_bus_index("Master")), "mute reaches the master bus")
	_expect(AudioServer.is_bus_mute(AudioServer.get_bus_index("Music")), "mute reaches the music bus")
	audio.apply_settings(Audio.load_settings("user://does_not_exist.cfg"))
	_expect(not AudioServer.is_bus_mute(AudioServer.get_bus_index("Master")), "unmute")
	audio.play_cue("stamp")
	audio.play_cue("page")
	audio.play_cue("warn")
	audio._on_button()
	await create_timer(0.3).timeout
	OS.set_environment(Audio.ENV_VAR, "")
	audio.get_parent().remove_child(audio)
	audio.free()
	# The mixer lets go of the playbacks of the stopped players on its next round.
	await create_timer(0.5).timeout
	_expect(Audio.instance == null and AudioServer.get_bus_index(Audio.AMBIENCE) < 0, "the buses are removed with the node")


## The music on the dummy driver: a piece starts by itself, leads over the river, can be skipped, and the
## About window names it; without instance no bus remains.
func _live_music() -> void:
	OS.set_environment(Audio.ENV_VAR, "1")
	Audio.attach(root, null)
	var audio = Audio.instance
	var music = audio._music
	audio.apply_settings(Audio.load_settings("user://does_not_exist.cfg"))
	_expect(music.playing == "" and music._pause > 0.0, "the game starts with a silence")
	# The same piece and the same places in the recordings in every run: the levels below must not depend on chance.
	music._rng.seed = 1
	audio._rng.seed = 1
	music._queue = [FIRST_PIECE] + music.pieces.keys().filter(func(id): return id != FIRST_PIECE)
	var river: float = (await _measure(1.5))["level"]
	var box := VBoxContainer.new()
	root.add_child(box)
	Audio.settings_into(box)
	var button: Button = null
	for b in box.find_children("*", "Button", true, false):
		if b.text == "Next piece":
			button = b
	_expect(button != null and audio._rows.has(Audio.MUSIC), "the Sound section has the music volume and the skip button")
	var before := Time.get_ticks_usec()
	button.pressed.emit()
	await process_frame
	await process_frame
	var first: String = music.playing
	_expect(first == FIRST_PIECE, "skip in a silence starts the next piece")
	print("  start of %s: %.0f ms" % [first, (Time.get_ticks_usec() - before) / 1000.0])
	_expect(_shows(box, music.pieces[first]["title"]), "the piece in play is named")
	for piece in music.pieces.values():
		_expect(_shows(box, piece["title"]) and _shows(box, piece["performer"]) and _shows(box, piece["licence"]), "credit of %s" % piece["title"])
	var music_on := await _measure(6.0)
	var loud: float = music_on["level"]
	print("  river alone %.1f dB, with the music %.1f dB, peak %.1f dB" % [river, loud, music_on["peak"]])
	_expect(loud > river + 6.0, "the music leads over the river (%.1f against %.1f dB)" % [loud, river])
	_expect(music_on["peak"] < -1.0, "the music stays below full scale")
	button.pressed.emit()
	await create_timer(Music.FADE_OUT + 0.5).timeout
	_expect(music.playing == "" or music.playing != first, "a skipped piece ends")
	await create_timer(Music.SKIP_PAUSE + 0.5).timeout
	_expect(music.playing != "" and music.playing != first, "another piece follows a skipped one")
	music._player.finished.emit()
	_expect(music.playing == "" and music._pause >= Music.GAP[0] and music._pause <= Music.REST[1], "a pause follows a piece")
	# The last piece of a set: the river comes forward, and the next piece sends it back.
	music._set_count = Music.SET_PIECES
	music.playing = first
	music._player.finished.emit()
	_expect(music._pause >= Music.REST[0] and audio._resting, "a rest follows a set")
	_expect(_shows(box, music.rest_title), "the rest is named")
	await create_timer(Audio.LIFT_IN + 1.0).timeout
	_expect(audio._lift == 1.0, "the layers of the rest have come forward")
	# Every interlude, not only the one that was drawn, each with its full weather and without the single rolls of thunder.
	audio._far_thunder.clear()
	for id in Audio.SCENES:
		audio._scene = id
		audio._rest_time = 0.5 * audio._rest_length
		audio._scene_weather = 1.0
		audio._retarget()
		audio._gain.merge(audio._target, true)
		await create_timer(0.5).timeout
		var forward: float = (await _measure(2.0))["level"]
		print("  %s: %.1f dB, river under the music %.1f dB" % [Audio.SCENES[id]["title"], forward, river])
		_expect(forward > river + 3.0 and forward < loud, "%s: louder than the bed and quieter than the music (%.1f dB)" % [id, forward])
	music.skip()
	await create_timer(Audio.LIFT_OUT + 1.0).timeout
	_expect(audio._scene == "" and audio._target["river"] < -9.0, "the river goes back under the next piece")
	box.free()
	OS.set_environment(Audio.ENV_VAR, "")
	audio.get_parent().remove_child(audio)
	audio.free()
	await create_timer(0.5).timeout
	_expect(AudioServer.get_bus_index(Audio.MUSIC) < 0, "the music bus is removed with the node")


func _shows(box: Node, text: String) -> bool:
	return box.find_children("*", "Label", true, false).any(func(l): return l.text == text)


func _playing(audio) -> String:
	var names := []
	for name in Audio.LOOPS:
		if audio._players[name].playing:
			names.append("%s %.0f dB" % [name, audio._gain[name]])
	return ", ".join(names)


## The next `seconds` of sound on the master bus: {"level": mean level (RMS), "peak": highest sample}, dB, after the volume of
## the bus. Every sample counts and the length is that of the sound, not of the clock: beside other programs the mixer falls
## behind, and the meter of the bus shows only its last 12 ms, so readings of it depend on the moment.
func _measure(seconds: float) -> Dictionary:
	var wanted := int(seconds * AudioServer.get_mix_rate())
	var taken := 0
	var sum := 0.0
	var peak := 0.0
	var capture := AudioEffectCapture.new()
	capture.buffer_length = seconds + 5.0
	var master := AudioServer.get_bus_index("Master")
	AudioServer.add_bus_effect(master, capture)
	var started := Time.get_ticks_msec()
	while taken < wanted:
		await process_frame
		var part := capture.get_buffer(mini(capture.get_frames_available(), wanted - taken))
		taken += part.size()
		for v in part:
			sum += v.length_squared() / 2.0
			peak = maxf(peak, maxf(absf(v.x), absf(v.y)))
		if Time.get_ticks_msec() - started > 120000:
			_fail("the mixer stands still: %d of %d samples" % [taken, wanted])
			break
	_expect(capture.get_discarded_frames() == 0, "no sample is lost in the measurement")
	AudioServer.remove_bus_effect(master, AudioServer.get_bus_effect_count(master) - 1)
	var volume := AudioServer.get_bus_volume_db(master)
	return {"level": _db(sqrt(sum / maxi(taken, 1))) + volume, "peak": _db(peak) + volume}
