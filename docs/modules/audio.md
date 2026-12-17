# Sound and music

Code: `frontend/scripts/audio.gd` (ambience, interface sounds, buses, settings), `frontend/scripts/music.gd` (the music),
`frontend/scripts/audio_checks.gd` (the check), `scripts/fetch_audio.py` (fetches and prepares the recordings),
`scripts/make_sounds.py` (generates the stamp and the warning). Files: `frontend/assets/music/` and `frontend/assets/audio/`, committed.
Design direction: `docs/ui-design.md` (ink on paper, calm by default). Nothing here changes the simulation.

The music leads and the water stays in the background, until the music rests and the water comes forward. Pieces and recordings were
chosen by documented performer, instrument and character and by measurement; the owner listened to them on 2026-12-17 and kept
all. The levels and the timing of the rests are measured, not yet heard.

## Music

Recordings of acoustic instruments (piano, guitar, string quartet, orchestra), listed in
`frontend/assets/music/playlist.cfg`, one section per piece; the recording is `<section>.ogg` in the same folder. The game reads the
table and shows title, composer, performer and licence from it.

- **Rounds.** Every piece plays once in a round of about 75 minutes (59 of them music), and no round has the order of another. None of
  the last two fifths of a round is among the first two fifths of the next one (`Music.new_round`).
- **Taking turns.** Each piece has a `pace` (1 slow, 2 flowing, 3 lively; from the tempo marking and the measured number of notes a
  second, 1.2 in the Sarabande to 7.7 in the Romance) and a `group` (piano, guitar, strings). The composer swaps pieces until
  neighbours differ in both, no composer or player comes twice in a row, a lively piece comes at least every fourth time and no two pieces follow
  each other that did so in the round before (`Music.cost`). Over 60 rounds 4 % of the neighbours are still alike in one of the two.
- **Sets and rests.** Two or three pieces, or eight minutes of music, make a set, with 8 to 18 s between the pieces. After a set the music
  rests for 70 to 120 s and only the water and the weather are heard (next section). 3 to 8 s before the first piece of a game.
- **Memory.** The rest of the round and the pieces heard last are kept in `user://settings.cfg` (`programme_queue`, `programme_heard`): the
  next game goes on in the programme instead of starting with the same pieces again.
- Fades: each file has its own at both ends; a piece starts over 2 s and a skipped piece fades out over 3 s.
- "Next piece" in the About window skips; in a pause or a rest it starts the next piece at once.

**Changing the list** needs no change of code:

1. Set `use=false` to leave a piece out, `use=true` to take a spare in, or add a section with the source address, its SHA-256
   and the part to use (`start`, `end`, in seconds).
2. Run `scripts/fetch_audio.py`. It fetches what is missing, prepares the files, removes the unused ones and checks the result.
3. Run `frontend/check.sh` (imports the new file) and commit the `.ogg` with its `.ogg.import`.
4. New titles and performers need a German entry (`frontend/tools/language.py update`), and `CREDITS.md` a row.

Licences: CC0, public domain or CC BY only, for the composition and for the recording, read on the page of the recording. The check refuses
anything else.

## Ambience, following the simulated season

Four loops play on the Ambience bus, each with a gain that follows the state of the game (`Audio.mix`, a pure function that
`audio_checks.gd` tests):

| Layer | File | Follows |
|---|---|---|
| River | `river.ogg` | the mean discharge of the last season against the mean of the seasons played so far (5 dB per doubling of the flow; a normal flow at -14 dB) |
| Wind | `wind.ogg` | the strength of the day in the weather playback (the day's mean wind, 8 m/s is full, at -14 dB); silent without a playback, because steady wind noise tires the ear most |
| Rain | `rain_light.ogg`, `rain_heavy.ogg` | the intensity of the day in the weather playback (the larger of the mean rain over 12 mm and the wettest unit over 80 mm); the fine patter fades in first, the downpour from about a third of the scale |
| Winter | (a filter) | a quiet winter: wind 6 dB lower, river 8 dB lower, the treble rolled off above 3.2 kHz; snowfall makes no rain sound and rolls off to 2.6 kHz |

Thunder (`thunder_1` to `thunder_3`, random pitch 0.9 to 1.1) follows storm days of the playback (the days shown hour by hour, or
a unit with 60 mm or more) once or twice at random moments. Where a flash flood is marked on the map a low surge of water
(`flood.ogg`) plays together with a thunder roll; a debris flow or an avalanche plays the surge softer and lower; an ice jam
gives the soft warning. Layers fade at 24 dB per second and stop their player when silent; each loop starts at a random point.

**While the music rests** the layers come forward within 9 s and go back under the next piece within 14 s; a small weather arrives and
leaves in between (`Audio.SCENES`, `Audio.mix_rest`). The scene belongs to the season and is never the last one again:

| Scene | Heard | Seasons |
|---|---|---|
| The river | the river alone, close | all |
| A passing shower | rain comes over the river, stays for half of the rest and moves on | spring, summer, autumn |
| Rain and distant thunder | the same, denser, with two far rolls | summer |
| Wind in the trees | a gust of wind that dies down | spring, autumn, winter |

The river keeps 40 % of its difference to a normal flow, so low water and winter are still audible. While the weather of a season plays on the
map, that weather is heard and the scene adds none. The About window names the scene where it names the piece otherwise. These small
weathers are sound only and say nothing about the simulated season. Rendered through the engine, the rests lie about 8 dB below the
music (winter 12 dB), the bed under the music about 20 dB. River and rain play in two voices at different speed, because a loop of 36 s
would be noticed when it is alone.

**Interface sounds** on the Interface bus: a pen stroke (two recordings, random pitch) for every button, at most one per 70 ms; a
page turn when the newspaper opens or turns a page and when the season summary appears; a stamp when a law is enacted
("Enact at end of turn" accepted); a soft warning (two felt tones, a falling minor third) when that order is refused and for a
critical lead story of the season. No sound repeats faster than a hand would.

## Buses and settings

`Master`, `Music`, `Ambience` and `Interface` (the last three are created at start and send to `Master`). The About window has a
Sound section with a volume slider and a mute box per bus, the piece in play with "Next piece", and the credits of all pieces. The
settings are kept in `user://settings.cfg`, section `audio`, keys `master_volume`, `master_mute`, `music_volume`, and so on
(`map_detail.gd` keeps its choice in the same file; saving one setting keeps the others). Default volumes: master 0.8, music 0.8,
ambience 0.5, interface 0.6 (linear).

## When there is no sound

No node, no bus and no player exist in a headless run, in an automated run (`UPSTREAM_SEASONS`, `UPSTREAM_SCREENSHOT`,
`UPSTREAM_THEME_CHECK`) and with `UPSTREAM_AUDIO=0`; `UPSTREAM_AUDIO=1` forces the sound on (the check uses it). The hooks in
`main.gd`, `hud.gd`, `weather.gd`, `news.gd` and `action_panels.gd` are single calls of static functions (`Audio.cue`,
`Audio.on_season`, `Audio.on_weather_day`, `Audio.on_weather_end`, `Audio.on_weather_event`) that do nothing without an
instance. Without an audio device Godot logs "All audio drivers failed, falling back to the dummy driver" (and an ALSA
error) while the engine starts, before any game code runs, and carries on; the game plays silently.

## Preparing the files

`scripts/fetch_audio.py` reads `playlist.cfg` and `scripts/ambience_sources.cfg`, downloads each source once into
`data/logs/music-src/` (not in git), refuses a file whose SHA-256 differs from the table, and writes:

- music: cut, faded, -20 LUFS integrated, true peak limited, Ogg Vorbis 44.1 kHz stereo at about 100 kbit/s. `level=true` first narrows
  the loudness range of a piece with very soft passages (compressor, ratio 1.8, slow times);
- loops: -26 LUFS, Ogg Vorbis 32 kHz; the end of the part is crossfaded into its start with equal power. The Godot import
  (`*.ogg.import`) has `loop=true` for these four and `loop=false` for everything else;
- thunder and surge: mono Ogg with fades; pen and page: mono 22.05 kHz 16-bit WAV (uncompressed import).

`scripts/make_sounds.py` writes the stamp and the warning from noise and sine waves with fixed seeds (bit-identical on a rerun).

## Checks

`scripts/make_sounds.py --check` checks the WAV files (peak, clipping, DC offset, clicks at the ends) and then runs
`scripts/fetch_audio.py --check`: loudness within 1 LU of the target, true peak at most -2 dBTP, at most 3 s of silence at an end,
at least 95 kbit/s, loop seams (step at most 5 times the typical one, level within 3 dB), licences, complete tables, no
unused file, at most 50 MB in all.

`audio_checks.gd` decodes the files in the engine and repeats the seam and peak checks there, checks the playlist (files, credits,
licences), the order of the rounds, the programme (taking turns, sets, memory), the scenes of the rests, the mixing rules and the settings, and runs sound and music on Godot's dummy driver: a piece starts, leads
over the river, is named in the About window and can be skipped.

Measured on 2026-12-17: 15 pieces, 59.0 minutes, -19.9 to -20.1 LUFS, true peak -2.4 dBTP or lower, noise floor in the quiet
moments -63 dB (Sarabande) to -92 dB; loops at -26.0 LUFS with a step at the seam of 0.48 to 0.80 times the typical one and a level
difference of at most 1.1 dB; 46.4 MB in all.
