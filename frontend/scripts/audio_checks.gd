extends SceneTree
## Check of the sound (audio.gd, scripts/make_sounds.py): the mixing rules, the stored settings, that
## the sound files are present and well formed (peak, clipping, DC offset and the loop seam, measured
## on the samples the engine loaded), that the hooks do nothing without an instance, that a headless run
## makes no sound, and a live run on the dummy audio driver (the buses exist, every layer plays, the
## mix on the master bus stays below full scale). Prints AUDIO OK. Run:
##   godot --headless --path frontend -s res://scripts/audio_checks.gd

const Audio := preload("res://scripts/audio.gd")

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
	_no_instance()
	await _live()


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
	for name in Audio.LOOPS + Audio.THUNDER + Audio.PEN + ["flood", "page", "stamp", "warn"]:
		var stream = load(Audio.DIR + name + ".wav")
		if not (stream is AudioStreamWAV):
			_fail("%s.wav does not load as a WAV stream" % name)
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
		_expect(peak < 32767 * 0.89, "%s peaks at %.1f dBFS (limit -1)" % [name, 20.0 * log(peak / 32768.0) / log(10.0)])
		_expect(absf(float(sum) / n) / 32768.0 < 0.002, name + " has a DC offset")
		_expect((wav.loop_mode == AudioStreamWAV.LOOP_FORWARD) == (name in Audio.LOOPS), name + ": loop mode of the import")
		if name in Audio.LOOPS:
			_expect(wav.loop_begin == 0 and wav.loop_end in [0, -1, n, n - 1], "%s: the loop runs over the whole file (%d to %d of %d)" % [name, wav.loop_begin, wav.loop_end, n])
			# The loop point: the step from the last to the first sample against the typical step.
			var jump := absf(float(bytes.decode_s16(0) - bytes.decode_s16((n - 1) * 2)))
			var steps := 0.0
			for i in range(1, n):
				var d := float(bytes.decode_s16(i * 2) - bytes.decode_s16((i - 1) * 2))
				steps += d * d
			var typical := sqrt(steps / (n - 1))
			_expect(jump <= 5.0 * typical, "%s: loop seam %.0f against a typical step of %.0f" % [name, jump, typical])
			print("  %s: %.2f s, peak %.1f dBFS, seam %.2f x the typical step" % [name, n / float(wav.mix_rate), 20.0 * log(peak / 32768.0) / log(10.0), jump / typical])
		else:
			_expect(absi(bytes.decode_s16(0)) < 0.004 * 32768 and absi(bytes.decode_s16((n - 1) * 2)) < 0.004 * 32768, name + " starts or ends with a click")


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
	for bus in Audio.BUSES:
		_expect(AudioServer.get_bus_index(bus) >= 0, "bus " + bus)
	_expect(AudioServer.get_bus_send(AudioServer.get_bus_index(Audio.AMBIENCE)) == &"Master", "the ambience bus sends to the master bus")
	# A heavy summer storm day: rain, wind and river play, thunder follows.
	var data := {"rain": [14.0], "snow": [0.0], "max": [70.0], "wind": [6.0]}
	audio.season_played({"season": "Summer", "mean_discharge": 3.0})
	audio.weather_day(data, 0, true)
	var peak_storm := await _measure(2.5)
	print("  storm day: master peak %.1f dB (left), players: %s" % [peak_storm, _playing(audio)])
	_expect(peak_storm > -60.0, "the storm day is audible on the master bus (%.1f dB)" % peak_storm)
	_expect(peak_storm < -0.5, "the storm day stays below full scale on the master bus (%.1f dB)" % peak_storm)
	_expect(audio._players["rain_heavy"].playing and audio._players["wind"].playing and audio._players["river"].playing, "rain, wind and river play in a storm")
	audio.weather_end()
	audio.season_played({"season": "Winter", "mean_discharge": 1.0})
	await create_timer(3.0).timeout
	var peak_winter := await _measure(2.0)
	print("  quiet winter: master peak %.1f dB (left), players: %s" % [peak_winter, _playing(audio)])
	_expect(peak_winter < peak_storm - 3.0, "winter is quieter than a storm (%.1f against %.1f dB)" % [peak_winter, peak_storm])
	_expect(not audio._players["rain_heavy"].playing and not audio._players["rain_light"].playing, "no rain players in winter")
	# Mute and volume reach the buses.
	audio.apply_settings({"Master": {"volume": 0.8, "mute": true}, "Ambience": {"volume": 0.6, "mute": false}, "Interface": {"volume": 0.7, "mute": false}})
	_expect(AudioServer.is_bus_mute(AudioServer.get_bus_index("Master")), "mute reaches the master bus")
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


func _playing(audio) -> String:
	var names := []
	for name in Audio.LOOPS:
		if audio._players[name].playing:
			names.append("%s %.0f dB" % [name, audio._gain[name]])
	return ", ".join(names)


## Highest peak of the master bus (left channel) over `seconds`.
func _measure(seconds: float) -> float:
	var best := -200.0
	var elapsed := 0.0
	while elapsed < seconds:
		await create_timer(0.1).timeout
		elapsed += 0.1
		best = maxf(best, AudioServer.get_bus_peak_volume_left_db(AudioServer.get_bus_index("Master"), 0))
	return best
