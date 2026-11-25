# 2026-11-25: Weather on the map: frame time


What: the cost of the weather layer of the season playback (`docs/modules/weather-map.md`) on the country map.

Setup: `data/export/austria-main` (1,216 units, display grid 608 x 403 at 1 km), one season played (spring 1950),
Terrain view, the whole country in view, 1440 x 810 under Xvfb with the OpenGL 3 renderer on Mesa llvmpipe (software
rendering; the machine's GPU is not reachable from Xvfb), uncapped frame rate, vsync off. Command:

    UPSTREAM_DATA=$PWD/data/export/austria-main UPSTREAM_SEASONS=1 UPSTREAM_WEATHER_BENCH=8 \
      UPSTREAM_WEATHER_DAY=40.5 UPSTREAM_SCREENSHOT=out.png xvfb-run ... --rendering-driver opengl3

| | Mean frame time over 8 s |
|---|---|
| Weather playing | 219.8 ms |
| Without the weather | 177.8 ms |

The layer adds 24 % to the software-rendered frame (all of it fragment work: a few texture reads and value-noise calls
per pixel, no nodes). The data of the season (92 layers of 152 x 101 blocks, RGBA float) are built and uploaded once
per season. The absolute numbers are those of a CPU rasteriser and say nothing about a graphics card, where the whole
frame is a small fraction of these times.

Also checked: the precipitation drawn equals the model's (Rust test `season_weather_of_the_map_conserves_the_precipitation`,
area-weighted rain plus snow of the units against the season report, within 0.1 %).
