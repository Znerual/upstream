# Weather on the map (front end)

Code: `sim/upstream-godot/src/weather_map.rs` (record and display fields, tests), `weather_api.rs` (GDScript
interface), `frontend/scripts/weather.gd` (playback, panel, event marks), `frontend/shaders/weather.gdshaderinc`
(drawing, included by `terrain_view.gdshader`). Display rules: `regions/common/weather_map.toml`. Display only:
nothing here changes the simulation.

## What the player sees

After Next season the days of the season just simulated play on the map, about 0.1 s a day (some 9 s a season),
before the season summary appears. The weather is drawn in ink over whatever view is selected, below the national
borders and under the rivers, towns and labels:

- **Rain**: dashed pen hatching in the blue-black river ink, sliding along its strokes as falling rain, over a faint
  wash; the share of dashes and the darkness grow with the intensity (logarithmic: 1 mm a day faint, 10 mm half,
  60 mm full); heavy rain is cross-hatched.
- **Snowfall**: small ink asterisks (the map symbol of snow) in the second ink over a paper-white wash, drifting
  slowly downwind. Rain and snow are told apart by the shape of the mark and by the wash (dark for rain, light for snow).
- **Cloud**: a pale watercolour wash of the third ink with a darker rim where the pigment pools; its edge wanders
  with the paper noise and drifts with the wind.
- **Wind**: short tapered pen strokes in gentle arcs, drifting along the wind, only where the 2 m wind of the day
  exceeds about 2.6 m/s (full at 6.5 m/s), so calm days show none.
- **Storms**: up to three days a season play hour by hour (3.2 s each): days with a flash flood (largest specific
  peak first), then with a debris flow, then the wettest day when a unit got at least 40 mm. On these days the rain
  follows the hourly rain of the model.
- **Flash floods and hazards** (debris flows, avalanches, ice jams) of the player's units are marked where and when
  they happen: a hand-drawn ring in the alert red with a label ("FLASH FLOOD · UNIT 19 NEAR GÖSTLING AN DER YBBS"),
  fading after about 2.6 s; at most eight a season, the largest. The same events stand as red dots on the progress
  line of the panel; the storm days as ticks.

The panel at the top of the map names the season, the weather of the day in words (Showers, Rain across the land,
Snowfall, Overcast, Fair weather, Dry and windy, Flash flood, ...) and the date (with the hour on storm days), and has
the key of the marks. With a rain station in the network it also offers the chart "Rain and snow of the season"
(x: date, y: precipitation, mean of the land, mm per day; enlarges on click and zooms like every chart), folded by
default; without one the weather is only seen, not measured, as in the season report. "Skip to the season report"
ends the playback; Next season during a playback ends it as well.

**Switching it off.** The view list has a section "Over the map" with the check box "Weather of the season" (on by
default) and "Replay" (plays the last season again, without the summary). Off: Next season goes straight to the
summary. Automated runs (`UPSTREAM_SEASONS`, screenshots) play nothing; `UPSTREAM_WEATHER=0` switches it off,
`UPSTREAM_WEATHER_DAY=F` shows the last season frozen at day F for a screenshot, `UPSTREAM_WEATHER_BENCH=S` prints the
mean frame time with and without the layer.

## Data sources

| Element | Source | Derived or interpolated |
|---|---|---|
| Rain, snowfall | Package weather of every unit and day (`forcing.f32`, mm a day) | Split with the unit's own linear rain/snow partition between `t_snow` and `t_rain` on the day's mean temperature, snowfall with the model's undercatch correction `snow_correction`: rain and snow add up to the precipitation the land model takes in (test `season_weather_of_the_map_conserves_the_precipitation`) |
| Hours of rain (storm days) | The random cascade of the hourly step (`subdaily.rs`, `rain_cascade.rs`) of every unit that runs it (all units since 2026-11-25) | Other units: the day's rain spread evenly. Since 2026-12-18 the draws of the units come from a moving storm field (`storm_field.rs`, `docs/modules/subdaily.md`, section 1): neighbouring units have their bursts in the same hours, with a correlation that falls with distance as at the rain stations; the pattern moves east between the boxes of the cascade, but a storm does not reach the eastern units later within the day |
| Cloud cover | Solar radiation of the day | Angstrom formula, FAO-56 eq. 35 (Allen et al. 1998), a_s = 0.25, b_s = 0.50: cloud = 1 - (Rs/Ra - a_s)/b_s, at least 0.8 on a day with 1 mm of precipitation |
| Wind speed | Daily wind at 2 m of the package weather (m/s) | Interpolated between days |
| Wind direction | **Not in the package weather** (the pipeline keeps only the speed of ERA5-Land u10, v10) | A display field, the same over the map on a day: prevailing direction (270 degrees, the westerlies), veered by up to 45 degrees towards the north-west when the basin-mean temperature falls from the day before (3 K for the full veer, behind a cold front) and towards the south-west when it rises, plus a slow wobble of 20 degrees (correlation 3 days). It is not measured and says so in the tooltip of the toggle |
| Motion of the fields | | A day's fields are shown fully over the middle half of the day and blended into the next while both are displaced along the day's wind by up to 120 km a day (at most a quarter of the map), so rain areas move on with the wind |

Spatial fields: the unit values are averaged over blocks of display cells about half a unit across (at most 160
blocks on the longer side: 152 x 101 on the country map, 17 x 11 on Ybbs-Opponitz), blocks outside every unit take
the nearest covered block, and one 3 x 3 binomial pass smooths them (`Raster`). The shader samples them with linear
filtering from a `Texture2DArray` with one layer per day (RGBA float: rain, snow, cloud, wind), and a second one with
24 layers of hourly rain for each storm day.

The weather is what the player sees from the ground, like the snow cover (`views.md`): the marks carry no numbers.

## Performance

All drawing is in the terrain fragment shader (no nodes, no extra geometry); the data are uploaded once per season
(country map: 92 days x 152 x 101 blocks x 4 floats, 22 MB as float32). Measured under Xvfb with Mesa llvmpipe
(software rendering, no GPU; 1440 x 810, the whole country map in view, `docs/validation/2026-11-25-17-weather-on-the-map-frame-time.md`):
178 ms a frame without and 220 ms with the weather playing, +24 % of the software frame. On a graphics card the
added cost is a few texture reads and value-noise calls per pixel.

## Open points

- A wind direction from the data: add `wind_dir` (from the ERA5-Land components, `pipeline/export_era5land.py`
  already downloads u10 and v10) to the package forcing; the generated weather after the record would need a
  direction from its generator as well.
- The hourly cascade is drawn per unit, independent of its neighbours; a spatially coherent storm (a cell that
  travels) would need a correlated cascade in the model.
- The playback speed is fixed; the toggle is not saved between games.
