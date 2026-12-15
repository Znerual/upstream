# Sound

Code: `frontend/scripts/audio.gd` (logic, buses, settings), `frontend/scripts/audio_checks.gd` (the check),
`scripts/make_sounds.py` (the generator), `frontend/assets/audio/*.wav` (its output, committed). Design direction:
`docs/ui-design.md` (ink on paper, calm by default). Nothing here changes the simulation.

The sounds were designed and measured, not listened to: the author of this page had no audio output. A listening test
by the owner is open (`docs/design.md` section 10).

## What the player hears

**Ambience, following the simulated season.** Four loops play on the Ambience bus, each with a gain that follows the
state of the game (`Audio.mix`, a pure function that `audio_checks.gd` tests):

| Layer | File | Follows |
|---|---|---|
| River | `river.wav` | the mean discharge of the last season against the mean of the seasons played so far (5 dB per doubling of the flow; a normal flow at -14 dB) |
| Wind | `wind.wav` | the strength of the day in the weather playback (the day's mean wind, 8 m/s is full); without a playback a mild wind per season |
| Rain | `rain_light.wav`, `rain_heavy.wav` | the intensity of the day in the weather playback (the larger of the mean rain over 12 mm and the wettest unit over 80 mm); the fine patter fades in first, the downpour from about a third of the scale |
| Winter | (a filter) | a quiet winter: wind 6 dB lower, river 8 dB lower, the treble rolled off above 3.2 kHz; snowfall makes no rain sound and rolls off to 2.6 kHz |

Thunder (`thunder_1` to `thunder_3`, random pitch 0.9 to 1.1) follows storm days of the playback (the days shown hour by hour, or
a unit with 60 mm or more) once or twice at random moments. Where a flash flood is marked on the map a low surge of water
(`flood.wav`) plays together with a thunder roll; a debris flow or an avalanche plays the surge softer and lower; an ice jam
gives the soft warning. Layers fade at 24 dB per second and stop their player when silent; each loop starts at a random point.

**Interface sounds** on the Interface bus: a pen stroke (two variants, random pitch) for every button, at most one per 70 ms; a
page turn when the newspaper opens or turns a page and when the season summary appears; a stamp when a law is enacted
("Enact at end of turn" accepted); a soft warning (two felt tones, a falling minor third) when that order is refused and for a
critical lead story of the season. The sound of the game is calm: no sound repeats faster than a hand would.

## Buses and settings

`Master`, `Ambience` and `Interface` (the last two are created at start and send to `Master`). The About window has a
Sound section with a volume slider and a mute box per bus. They are kept in `user://settings.cfg`, section `audio`, keys
`master_volume`, `master_mute`, `ambience_volume`, and so on (`map_detail.gd` keeps its choice in the same file; saving one
setting keeps the others). Default volumes are moderate: master 0.8, ambience 0.6, interface 0.7 (linear).

## When there is no sound

No node, no bus and no player exist in a headless run, in an automated run (`UPSTREAM_SEASONS`, `UPSTREAM_SCREENSHOT`,
`UPSTREAM_THEME_CHECK`) and with `UPSTREAM_AUDIO=0`; `UPSTREAM_AUDIO=1` forces the sound on (the check uses it). The hooks in
`main.gd`, `hud.gd`, `weather.gd`, `news.gd` and `action_panels.gd` are single calls of static functions (`Audio.cue`,
`Audio.on_season`, `Audio.on_weather_day`, `Audio.on_weather_end`, `Audio.on_weather_event`) that do nothing without an
instance. Without an audio device Godot logs "All audio drivers failed, falling back to the dummy driver" (and an ALSA
error) while the engine starts, before any game code runs, and carries on; the game plays silently.

## The generator

`scripts/make_sounds.py` (`uv run scripts/make_sounds.py`, numpy only) synthesises 13 mono 22.05 kHz 16-bit WAV files, 3.4 MB
in all, from shaped noise and sine waves with fixed seeds: nothing is sampled or downloaded, so the sounds carry no licence of
their own and the same script gives the same files (bit-identical on a rerun). Loops are periodic by construction: the noise
is shaped in the frequency domain on the circular buffer of the loop, droplets and bubbles are added with wrap-around, and
the loop is rotated so that the seam lies where the signal is calmest. One-shots start and end at zero (raised-cosine fades)
and have their DC offset removed. The Godot imports (`*.wav.import`) are set to uncompressed PCM (the default, QOA, is lossy)
and the loops to forward loops over the whole file; the script patches them.

Checks (`scripts/make_sounds.py` on every run, `--check` alone), on the stored 16-bit samples: peak below -1 dBFS (the files
peak at -3 to -9 dBFS), no clipped sample, DC offset below 0.2 % of full scale (it is below 0.0001 %), one-shots start and end
below 0.4 %, and for loops the step across the seam against the typical sample-to-sample step (limit 5; measured 0.00 to
0.15) and the level of the last against the first 500 ms (limit 3 dB; measured 0.14 to 1.3 dB). `audio_checks.gd` repeats the peak,
DC and seam measurements on the samples the engine loaded, tests the mixing rules and the settings, and runs the audio on
Godot's dummy driver: the peak of the master bus (left channel) was -11 to -14 dB on a heavy summer storm day and -31 to -37 dB in a
quiet winter, below full scale at the default volumes.

Spectral shares (energy below 200 Hz / 200 Hz to 1 kHz / 1 to 4 kHz / above 4 kHz): river 7 / 48 / 44 / 1 %, wind 31 / 65 / 4 / 0 %,
rain_light 0 / 7 / 59 / 34 %, rain_heavy 2 / 22 / 52 / 25 %, thunder 74-76 / 23-25 / 1 / 0 %, pen 0 / 0 / 36-74 / 26-64 %, stamp 89 / 7 / 3 / 0 %.
