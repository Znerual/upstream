# Upstream front end (Godot 4)

Vertical slice: the upper Ybbs above the gauge Opponitz as a low-poly map with a season
loop. The simulation is the distributed basin model of `sim/upstream-sim` (one land column per
unit catchment, river routing, aquifer, karst springs, Penman-Monteith PET per unit);
`sim/upstream-godot` adapts it. The GDScript here is UI glue.

Versions used: Godot 4.7.2 stable (Linux x86_64 editor binary), godot-rust (gdext) 0.5.6
(bindings API 4.6, runs on 4.7.2), renderer GL Compatibility.

## Toolchain

1. Rust (stable, edition 2024) and `cargo`.
2. A Godot 4 editor binary. Either install it, or unpack the Linux x86_64 build of
   <https://github.com/godotengine/godot/releases> into `.tools/godot-<version>/` at the
   repository root (git-ignored); this checkout uses
   `.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64`. Below, `godot` stands for it.
   gdext 0.5 loads in Godot 4.2 and newer.

## Data

The game reads a package directory (default `data/export/ybbs-opponitz/` at the repository
root, override with the environment variable `UPSTREAM_DATA`).

**Map detail.** A map may come in more than one unit size: the country at 10 km units
(`data/export/austria`, 1,216 units) and at 5 km units (`data/export/austria-5km`, 4,776 units;
`docs/modules/country.md`, "Unit size"). Packages next to each other whose display terrain covers the
same map (`terrain.json`: projection, origin, size and cell) are variants of one map
(`scripts/map_detail.gd`). When the package the game starts with has variants, it plays

1. the one named by `UPSTREAM_MAP_DETAIL=coarse` (fewest units) or `fine` (most units); `ask` shows the
   choice;
2. else the remembered choice (`user://settings.cfg`, section `map`, key `detail`);
3. else the package the game was started with (`data/export/austria`, the 10 km map, stays the default).
   `UPSTREAM_MAP_DETAIL=ask` opens a start screen in the ink design (one card per variant with its units,
   unit size and the weather data it holds in memory; "Remember my choice").

The About window ("About this map", status line) lists the variants under "Map detail" with a button
that remembers another one and restarts the game. The adapter detection of the GPU core can later set the
default of step 3 by hardware. Example: `UPSTREAM_DATA=data/export/austria UPSTREAM_MAP_DETAIL=fine`
starts the 5 km map.

The package has two parts. `C` is a
catchment directory written by `pipeline/build_region.py` (for example
`data/processed/ybbs-opponitz`); the region's lithology-to-karst table is
`regions/austria/lithology_karst.csv`.

1. The display terrain (`terrain.json`, `elevation.f32`, `mask.u8`, `band.u8`; 250 m grid
   with margin and the river polylines):

   ```sh
   uv run --project pipeline python -I pipeline/terrain_export.py \
     $P/data/processed/ybbs/dem25.tif $P/data/processed/ybbs/catchment data/export/ybbs-opponitz
   ```

   (`P` is a checkout holding `data/processed/`.) `build_region.py` does not write the
   catchment mask and bands this script needs; the existing `ybbs` ones have the same 25 m
   grid and outlet as `ybbs-opponitz`, so they serve its display. The script also copies the
   old band and parameter files into the output; they are not read and can be deleted.

   The national borders of the map (`borders.json`, `docs/modules/views.md`, "National borders") follow the
   display grid of `terrain.json`; the display step writes them after the terrain:

   ```sh
   uv run --project pipeline python -I pipeline/border_lines.py data/export/ybbs-opponitz \
     --natural-earth data/raw/naturalearth --iso3 AUT \
     --territory data/raw/population/statistik-austria/gemeinden-20260101/STATISTIK_AUSTRIA_GEM_20260101.shp
   ```

   (`[border]` of `regions/<region>/region.toml` names the country and the territory layer.) A catchment map
   holds only the part of a border inside its extent; the Ybbs maps lie inside Austria and have none.

2. The basin package for the distributed model, written by a Rust binary:

   ```sh
   cargo run --release -p upstream-godot --bin export_package -- \
     --catchment $C --karst-table regions/austria/lithology_karst.csv \
     --aquifer-table regions/austria/lithology_aquifer.csv \
     --out data/export/ybbs-opponitz [--units 200|40]
   ```

   `--catchment` and `--out` are required (no region is built into the code), the karst
   table is optional (without it all karst shares are 0); the aquifer table is optional too (the
   geology files then carry no aquifer properties). `--units 200` (default) uses the
   5 km unit catchments (23 units, 15 MB package), `--units 40` the 1 km units. It reads
   `$C/units-<n>/` (units, links, labels, `forcing/` package, parameters), `$C/grid/`
   (`dem.bin`, `dem_lat.bin`, `lithology.bin` and `.json`) and `$C/discharge.csv`, and writes
   next to the terrain files:

   | File | Content |
   |---|---|
   | `basin.json` | manifest: units, outlet unit, days, first and last date, source |
   | `units.csv`, `links.csv` | unit table (area, reach length, mean and outlet elevation, downstream) and aquifer links |
   | `params.txt` | `params-basin-karst-glacier.txt` (a glacier calibration, with the glacier parameters and the structure flags `glacier_firn`, `glacier_radiation`), else `params-basin-karst.txt`, else `params-basin-gw.txt`, else `params-basin.txt`: land, velocity, aquifer and karst parameters; a missing `rain_correction` is 1.0, no aquifer keys means the conceptual lower zone, no karst keys means no karst |
   | `dates.txt` | forcing dates, consecutive days |
   | `forcing.f32` | float32, days x units x 6 variables (precipitation mm, t_min, t_max degrees C, vapour pressure kPa, solar radiation MJ m-2, wind at 2 m m/s), a copy of the forcing package `forcing.bin` |
   | `unit_attributes.csv` | per unit `elevation_m` and `latitude_deg` (`forcing::unit_mean` of the terrain and latitude rasters), `karst_share` (`forcing::unit_class_mean` of the lithology raster with the karst table) |
   | `discharge_m3s.f32` | observed outlet discharge in m3/s per day, NaN if missing (the series starts in 1951) |
   | `unit.u16` | unit index per display cell (majority of the 25 m labels), 65535 outside |
   | `lithology.u8`, `geology.json`, `unit_geology.csv` | geology of the map views: lithology class per display cell (majority of the 25 m raster, 255 none), class table (name, karst share, log10 conductivity, specific yield) and per unit the dominant class with its share and the mean aquifer values; written when `grid/lithology.bin` exists |

   Re-run it after the forcing, the unit catchments or the parameters change; the display
   terrain has to exist first because the unit raster follows its grid. Note that the
   current 1:500,000 geology maps this catchment as carbonate rock almost everywhere, so
   the karst share is 1 for nearly every unit.

3. The landscape and supply inputs (land cover, water bodies, glaciers, boundary inflows, quality
   loads, irrigation fields), added to the package by `export_landscape` (the `display` step of
   `build_region.py` calls it; see `docs/modules/landscape.md`):

   ```sh
   cargo run --release -p upstream-godot --bin export_landscape -- --catchment $C \
     --landcover-table regions/common/landcover.toml --co2 regions/common/co2_observed.csv \
     --quality-common regions/common/quality.toml --quality-region regions/austria/quality.toml \
     --irrigation-crops regions/common/crops.toml --irrigation-region regions/austria/irrigation.toml \
     --out data/export/ybbs-opponitz
   ```

   It writes `landscape/` (a component the catchment lacks is skipped). Without that folder the game
   runs as before. The `display` step adds `--wetlands $C/wetlands/units-200/present.csv --wetland-params
   regions/common/wetlands.toml --wetland-potential $C/wetlands/units-200/potential.csv` (tables of the
   `wetlands` step, `docs/modules/wetlands.md`).

   The settlements and industrial sites of the map (`landscape/settlements.csv`, `industry.csv`;
   `docs/modules/sites.md`) are added by `export_sites` after `export_demand` (the `display` step calls it):

   ```sh
   cargo run --release -p upstream-godot --bin export_sites -- --catchment $C \
     --params regions/common/sites.toml --industry $C/sites/industry-candidates.csv --out data/export/ybbs-opponitz
   ```

   (`$C/sites/industry-candidates.csv` is written by `pipeline/industry_download.py`.) Without the
   tables the map has no towns or factories. The `display` step adds the history inputs
   (`docs/modules/sites.md`, History): `--history regions/austria/industry_history.csv --plant-dates
   regions/austria/wastewater_plant_history.csv` for `industry_download.py`, and `--built
   $C/landcover/landcover.json` (or `$C/sites/built/landcover.json`, HILDA+ on the population grid)
   `--site-history regions/austria/site_history.toml` for `export_sites`.

4. The climate of the game (campaign after the record, climate engine; `docs/modules/climate-game.md`), written into
   the same package directory after `export_package`:

   ```sh
   cargo run --release -p upstream-godot --bin export_climate -- \
     --catchment $C --regions regions --region austria --emissions data/processed/emissions \
     --out data/export/ybbs-opponitz
   ```

   It copies the configuration, the world emissions baselines (`world_<scenario>.csv` of the pipeline step `emissions`), the observed global temperature
   and CO2, `$C/climate/patterns.csv`, the country's emissions history (`country_<ISO3>.csv`) and `$C/weather/params.txt` into `climate/`. The
   pipeline steps `climate_patterns` and `weather` of `build_region.py` produce its inputs and `display` runs the export.
   A package without `climate/` ends with the forcing (2023), as before.

5. The manifest (`manifest.json`, `sim/upstream-godot/src/package_manifest.rs`): every exporter records the
   SHA-256 of the files it read (region tables, `regions/common` tables, processed inputs; an optional file that
   was absent is recorded as `null`), of the files it wrote into the package and of its own source files (list in
   `sim/upstream-godot/build.rs`); the `display` step adds the section `display` (the Python display terrain) and
   `catchment_toml`. At start-up the game compares the manifest with the checkout (`scripts/native.gd`,
   `package_problem`), like the library fingerprint. When a table, input, exporter or package file differs, or the
   package has no manifest, it shows "The game data is older than the region tables" with what changed and offers
   to re-export: `uv run --project pipeline python -I pipeline/build_region.py <catchment toml> --steps display
   --out <package>` (about 10 s with built exporters), then it restarts once. A country package is re-exported
   with `pipeline/build_country.py regions/<region>/country.toml --steps display --out <package>` (about 20 s;
   the game's offer still names `build_region.py`). A package whose section `display` lacks a file the current
   exporters always write (`EXPECTED_OUTPUTS` of `package_manifest.rs`: `borders.json`) is stale too. `UPSTREAM_REEXPORT=1` re-exports
   without asking; screenshot runs only print the warning. An exported game without `regions/` and `pipeline/`
   next to the project skips the check. `frontend/check.sh` fails on a stale or incomplete default package
   (`scripts/check_package.gd`). Not covered: library functions of `upstream-sim` that the exporters call, and
   `build_region.py` itself (which tables it passes); after such a change re-export by hand.

PET is the FAO-56 Penman-Monteith equation per unit from the six forcing variables, the
unit mean elevation and the unit mean latitude (from the latitude raster); there is no
catchment-wide latitude constant.

## Build and run

```sh
frontend/build.sh            # cargo build --release, copies the library to frontend/bin/
godot --path frontend        # run the game (add --rendering-driver opengl3 under a virtual display)
scripts/play.sh [package]    # the same; draws on the NVIDIA GPU of hybrid laptops (PRIME render offload)
godot --path frontend --editor
```

`frontend/build.sh --debug` builds an unoptimised library instead.

The library in `frontend/bin/` must match the Rust sources. `sim/upstream-godot/build.rs` embeds
a fingerprint of the sources (`UpstreamSim.source_fingerprint()`), and the game computes the
same fingerprint from the checkout at start-up (`scripts/native.gd`). When the library is
missing, lacks a class or was built from other sources (for example after a merge without
`build.sh`), the game shows "Updating the game library", runs `build.sh` and starts again once.
If the build fails, it shows the build output instead of a script error. Scripts create the
extension classes through `Native.make("UpstreamSim")` and never name them directly, so an
outdated library cannot cause a parse error. An exported game without `sim/` skips the check. `scripts/release.sh` makes such a game (Linux x86_64 export preset in `export_presets.cfg`, the library, `regions/`, the game packages, `CREDITS.md`; `data_paths.gd` finds `regions/` and `data/export/` next to the executable) and archives it into `build/`; the script documents the export templates and the Windows next step.

`frontend/check.sh` builds the library, imports the project, parse-checks every script, checks the saved theme
against the design tokens (`make_theme.gd -- --check`), checks the charts (`chart_checks.gd`: every `Chart.new`
passes axis labels and unit, the game's charts and their scales, enlarge and zoom), checks that the whole interface
uses the design (`theme_checks.gd`: no colour literal, flat box or fallback font in an interface script, and in the
running game every window, tool, the newspaper, About, the introduction and an enlarged chart use only the tokens,
fonts and ink boxes of `style.gd`; `docs/ui-design.md` section 7), checks that every text has a German entry and
that nothing stays English or is cut off in German (`tools/language.py check`, `language_checks.gd`;
`docs/modules/language.md`), checks the
package (`check_package.gd`: manifest current, every exporter of the display step recorded, the borders, climate,
landscape and site tables present), runs the smoke tests, the border check (`border_checks.gd`: `borders.json` of
every exported package loads and the terrain shader's distance field is zero on every border line) and the loading
check (`load_timing.gd`) and starts the game under xvfb; it fails on any script error, on "CHART FAIL" (a chart
shown without axis labels) and on a run that does not exit cleanly (leaked objects or resources at exit). Run it
after every merge or change that touches `sim/` or `frontend/`.

Controls: "Next season" advances one meteorological season (DJF, MAM, JJA, SON; the game
starts in spring of the first forcing year, 1950, from a spun-up state, see below). The map does
not show the true model state: the **map view** selector (left dock, collapsible, locked views folded) lists the views, greyed with the
requirement for locked ones ("needs: ...") and with a detail-level indicator; what a view shows
depends on the owned knowledge nodes and the stations of the monitoring network (see
`docs/modules/views.md`). Measured values are solid, estimates are desaturated and hatched in
proportion to their uncertainty, unknown places are grey and hatched; the legend says which is
which. A click on a unit opens the inspector (value, uncertainty, source). Drag with any mouse
button or use the arrow keys to pan; the wheel zooms towards the pointer, out to the whole of Europe.

Spin-up: the first forcing year (1950-01-02 to 1950-12-31) is run repeatedly as one cycle
with `Basin::spin_up` until the active storage (all water stores minus the water below the
aquifer drain level, which is constant) changes by less than 1 % between two cycles (at most
40 cycles); then the first forcing days up to 1 March 1950 are run once more and the
calendar stands at that date. The state is that of a typical year, not the actual 1950
antecedent conditions; on the 5 km package it converges after 6 cycles and leaves about
330 mm of snow on 1 March. The method is described in the module documentation of
`sim/upstream-godot/src/game.rs`. The observed discharge starts in 1951, so the first
three seasons have no observation.

Loading screen: the game loads the package on a worker thread (`UpstreamActions.start_load`, or
`UpstreamSim.start_load` for a package without player actions; `sim/upstream-godot/src/load_thread.rs`) and
`scripts/loading.gd` shows the catchment title, the number of units and the weather years, a bar and the stages
with the seconds of the finished ones: reading the tables, building the basin, spin-up cycles (cycle number and
storage change against the 1 % tolerance), landscape layers (quality chain and the days to the campaign start),
flood record (the hydrology alone over the record for the flood statistics of the player actions, year by year),
climate and map views, and drawing the map (main thread). The Rust side reports through a shared
`load_progress::Progress` (stage, detail, fraction never falling; the stages are weighted by their share of the
country load); the screen polls it once a frame at 20 frames per second. Load times of the 909-unit country package
(`data/export/austria`, 16-core machine shared with other jobs; `scripts/load_timing.gd`, median of three):

| | Blocking load (before) | Threaded load with the loading screen |
|---|---|---|
| Package load (Rust, `load_timing.gd`, alternating, median of 3) | 15.5 s | 13.8 s (same work; runs spread by about 2 s) |
| Stages of the threaded load | | reading 0.5 s, basin 0.05 s, spin-up 0.25 s, landscape 0.15 s, flood record 12.2 to 14.9 s, views 0.01 s |
| Start to the first game screenshot (xvfb, game before and after this change alternating, median of 3) | 14.9 s | 14.2 s (package 10.6 s, map 1.1 s) |

The loading screen does not make the start slower; the differences are within the spread of the shared machine.

The flood record is about 90 % of a first load: `Game::simulated_annual_maxima` runs the basin over the whole record
(`[flood] record_years` = 80 of `regions/common/actions.toml`). Its result is cached in the package
(`cache/flood_record.bin`, `sim/upstream-godot/src/flood_cache.rs`) under a key of the library sources, the record
years and the path, size and modification time of every package file; a re-export, an edited package file or a new
library simulates it again. With the cache the country package loads in 0.85 s (`load_timing.gd`: 9.8 s without it
in the same run, same game) and the game shows its first screenshot after 4.5 s (median of three).

First seasons after the model update (simulated against observed outlet runoff as depth
over the basin, 5 km package): spring 1950 398 mm (no observation), spring 1963 502 mm
against 373 mm observed; spring 1951 337 against 360 mm.

## Checks

`scripts/gate.sh fast` and `scripts/gate.sh merge` run the checks of a change (`docs/testing.md`). By hand:

```sh
cargo test && cargo clippy --all-targets && cargo fmt --check

# Also compare the exported package with the command line computation and print the
# first seasons (needs the package, the catchment directory and the karst table):
UPSTREAM_CATCHMENT=$C UPSTREAM_KARST_TABLE=regions/austria/lithology_karst.csv \
  UPSTREAM_DATA=data/export/ybbs-opponitz cargo test --release -p upstream-godot -- --include-ignored --nocapture

# First run in a fresh checkout: import the project once so Godot registers the
# extension classes (the import may abort on exit; the cache is written anyway).
godot --headless --path frontend --import
# Headless smoke test: loads the extension and the package, advances 8 seasons, checks the
# spin-up, the river state before the first season, the per-unit arrays, rain, snowfall,
# melt and recharge, and the water balance, prints values and SMOKE OK.
godot --headless --path frontend -s res://scripts/smoke.gd

# Time and climate: plays 1950 to 2028 (UPSTREAM_SMOKE_UNTIL=2100: the whole campaign), checks the
# continuation with simulated weather after 2023, the climate engine and the knowledge gates, prints
# SMOKE CLIMATE OK.
godot --headless --path frontend -s res://scripts/smoke_climate.gd

# Screenshot under a virtual display (N seasons are advanced first). UPSTREAM_VIEW is one of
# terrain, rivers, snow, soil, geology, groundwater, lakes, springs, quality, nitrate, bacteria,
# watertemp, landcover, water_use, glaciers, wetlands, floodplains, health; knowledge nodes and
# stations come from the development presets of regions/common/views.toml (UPSTREAM_DEV_PRESET =
# none, gauges, wells, survey, groundwater_model, groundwater_full, geology_survey, weather,
# satellites, wetlands, springs, quality, health, all; also UPSTREAM_DEV_NODES, UPSTREAM_DEV_STATIONS, UPSTREAM_SEED);
# UPSTREAM_INSPECT=N opens the inspector on unit N, UPSTREAM_INSPECT_SITE=town:N or works:N on a
# settlement or industrial site, UPSTREAM_HOVER_SITE=town:N or works:N shows the hover label of a site;
# UPSTREAM_ZOOM=F (below 1 zooms in) and UPSTREAM_FOCUS=x,z give close-ups; UPSTREAM_NAV_BENCH=1 prints the time of a
# frame while the map moves (needs a graphics card); UPSTREAM_SITES_YEAR=Y
# shows the settlements and industry of year Y (the history control of the water use view);
# UPSTREAM_SUMMARY=1 shows the end-of-season summary (automated runs hide it; UPSTREAM_HIDE_MESSAGES=1
# hides it even then); UPSTREAM_INTRO=1 shows the introduction (interactive games only otherwise,
# UPSTREAM_INTRO=0 skips it there); UPSTREAM_ABOUT=1 opens the About window; UPSTREAM_HOVER_UNIT=N
# shows unit N as hovered in the status line; UPSTREAM_NEWS=paper|1|archive shows the folded newspaper,
# the latest front page or the archive of world news, UPSTREAM_NEWS_PAGE=N front page N (0 oldest, -1
# latest; automated runs hide the paper otherwise); UPSTREAM_CHART_HOVER=F shows the hover box of every chart at
# the fraction F of its width; UPSTREAM_CHART_ENLARGE=TEXT enlarges the first visible chart whose title contains TEXT
# (UPSTREAM_CHART_ZOOM=F zooms it to the last share F of its time axis); UPSTREAM_FIGURE=delivered|safe|money|approval
# opens the history chart of a key figure of the season report; UPSTREAM_FOCUS_UNITS=a,b puts units in focus.
# frontend/tools/design_shots.sh OUT_DIR [NAME ...] takes the screenshots of every screen of docs/ui-design.md. Add --resolution 1280x720 (or 1920x1080) to the Godot arguments for other window
# sizes (a taller window, for example 1440x1400 with a matching xvfb screen, shows the whole Season tab).
# Saved campaigns: UPSTREAM_LOAD=PATH|latest goes on with a save, UPSTREAM_SAVES=DIR keeps the saves in another folder,
# UPSTREAM_START=1 shows the start screen and UPSTREAM_PANEL=save|load the window in a screenshot run.
# Loading: the blocking and the threaded load of the package give the same game, the threaded one
# reports every stage in order with a fraction that never falls, and a last load from the flood-record
# cache gives the same game too; prints the times and LOADING OK
# (UPSTREAM_LOAD_REPEAT=N alternates N loads of each for timing a large package).
godot --headless --path frontend -s res://scripts/load_timing.gd
# Screenshots of the loading screen: UPSTREAM_LOADING_SHOTS=DIR saves DIR/loading-<n>-<stage>.png at the
# start of every stage and in the middle of the flood record, during a normal (screenshot) run.

UPSTREAM_SEASONS=4 UPSTREAM_VIEW=groundwater UPSTREAM_DEV_PRESET=wells UPSTREAM_INSPECT=3 \
  UPSTREAM_SCREENSHOT=$PWD/screenshots/map.png \
  xvfb-run -a -s "-screen 0 1440x810x24" godot --path frontend --rendering-driver opengl3
```

## Layout

| Path | Content |
|---|---|
| `project.godot`, `upstream.gdextension` | Project settings; extension manifest pointing at `bin/libupstream_godot.so` |
| `scenes/main.tscn` | Root node; `scripts/main.gd` builds the rest in code |
| `scripts/main.gd` | Map, camera (zoomed and centred to the area between the docks), season loop; starts the threaded load behind the loading screen |
| `scripts/loading.gd` | Loading screen: package name, units and weather years, progress bar, the stages with their seconds, the detail of the running stage (polls `load_progress()` every frame, frame rate capped at 20 while it shows) |
| `scripts/start_screen.gd` | Start screen of an interactive game: continue the newest save, new game (with the mode, `mode_screen.gd`), load a save (`UPSTREAM_START=1|0`) |
| `scripts/language.gd`, `lang/` | The language of the interface (`docs/modules/language.md`): English in the sources, German in `lang/de/*.po`; `UPSTREAM_LANG=de` for an automated run. `language_checks.gd` is the check, `tools/language.py` compares the sources with the catalogues |
| `scripts/saves.gd`, `scripts/save_list.gd`, `scripts/save_store.gd` | Saved campaigns (`docs/modules/save.md`): the Saves window of the top bar with quick save (F5), quick load (F9) and the yearly automatic save; the list with its load, overwrite and delete questions, shared with the start screen; the files in `user://saves`. `save_checks.gd` is the check (two processes) |
| `scripts/load_timing.gd` | Loading check and timing (blocking against threaded load, stage order, fraction, same game) |
| `scripts/layout.gd` | Screen regions made of containers: top bar (season, resources, the build tools folded behind Build, windows, era badge), left dock (map views), right dock (tabs Season, Projects, Inspector), free map area with the legend or build panel at its bottom, status line, window overlay; the other scripts fill them |
| `scripts/views.gd` | Map views: selector, legend with uncertainty key, inspector (place, the view value as a figure with its source, a ruled table, the population chart of a town), station markers, lake surfaces, the focus of the map (`set_focus`: dimming outside, ink outline, callout) |
| `scripts/chart.gd` | The shared chart of every graph (season report, inspector, climate window, previews): time axis in years, months or categories with its title, y-axis with quantity and unit and round ticks, y range from the data with the zero rule and a break mark, hover box, markers, end labels, legend; `chart_checks.gd` is its check (every `Chart.new` with labels, the scales, the game's charts) |
| `scripts/border_checks.gd` | Check of the national borders: `borders.json` of each package, the lines the extension loads, the distance field drawn by the terrain shader |
| `scripts/continent.gd`, `shaders/continent_*.gdshader` | The rough ink map of Europe around the basin (`docs/modules/views.md`, "The land around the map"); `continent_checks.gd` is its check |
| `scripts/navigation_checks.gd` | Check of moving the map with input events: wheel, drag over panels, glide, edge of the continent |
| `scripts/hud.gd` | Season header and Next season button; Season tab with the season report as a front page (the season's stories ranked by alert level, the lead with its place on the map, four key figures that open their history, briefs, the accounts and measurements folded, the measured discharge chart; the simulated season for a landscape-only package); the end-of-season summary with the lead story at the top of the map (dismissible, never blocking), which puts the lead's place in focus (views.gd `set_focus`); the status line (catchment name from `regions/<region>/catchment_titles.toml`, area, hovered unit); the About window with the technical details of the map and model; the top-bar note of a landscape-only package |
| `scripts/news.gd`, `shaders/newsprint.gdshader` | Newspaper of historic world events (`docs/modules/events.md`) and of the simulated news with links to their causes (`docs/modules/news.md`): folded paper on the map after a season with news, front page (fictional masthead, lead story with picture, caption and credit, effects in the game, side stories or earlier front pages), Older, Newer and archive, Newspaper button in the top bar; pictures printed as halftone by the shader; `news_checks.gd` is its smoke test (pages, picture credits and licences, fonts) |
| `assets/news/`, `assets/fonts/` | Pictures of the front pages (`<event id>.jpg`, at most 640 x 480 px) with `credits.cfg` (title, author, licence, source, attribution, caption) and `CREDITS.md`; fonts Kalam (headings, map lettering), Source Sans 3 (numbers and text), Old Standard TT and UnifrakturMaguntia (the newspaper), all SIL OFL 1.1 with the licence texts beside them |
| `scripts/style.gd`, `scripts/ink_box.gd`, `assets/theme/upstream.tres` | The design system (`docs/ui-design.md`): tokens (colours, alert levels, type scale, spacing, chart and map tokens, ramps, z-order), helpers (`text`, `rule`, `ink_box`, `label_sized`), the hand-drawn box, and the theme the project loads (`gui/theme/custom`), generated by `scripts/make_theme.gd` |
| `scripts/theme_checks.gd` | Check that the interface uses only the design (scripts without colour literals, every control of every screen with token colours, design fonts and ink boxes) |
| `scripts/economy.gd`, `scripts/economy_checks.gd`, `scripts/economy_language_checks.gd` | Economy window (only with the economic model on) and its checks in English and German; the cases are in `economy_window_checks.gd`, the invented tables come from `tools/economy_fixture.py` |
| `scripts/trade.gd`, `scripts/trade_map.gd` | Tab Trade of the Economy window and its map of the deliveries between the states and abroad |
| `scripts/market.gd` | Tab "Market" of the Economy window (`docs/modules/market.md`, section 5); only in a game with the share market |
| `scripts/market_news.gd` | The news of a chosen season in that tab, with the attention to them by week; only with the simulated news on as well |
| `scripts/market_checks.gd`, `tools/market_fixture.py` | Check of the tab, of the accessors of the share market and of the simulated news (`docs/modules/market.md`) in the same invented game |
| `scripts/tickets.gd` | The flat-rate tickets (`docs/modules/economy.md`, section 5e): a part of the tab "Travel this season", and the preview of a price in the Law window; only in a game that runs their model |
| `scripts/ticket_checks.gd`, `scripts/ticket_language_checks.gd`, `tools/ticket_fixture.py` | Check of the view of the tickets in English and German, in the invented game from 2023 on (scenario `ticket-check`), with `UPSTREAM_STATE_TICKETS=on` also with the tickets of the states; the cases are in `ticket_window_checks.gd` |
| `scripts/class_mark.gd`, `scripts/class_mark_checks.gd` | The marks "From the record", "Untested range", "Estimate, fewer than five cases" and "Failed its test" beside a figure (`docs/design/feature-classes.md`), with tooltip and note from `regions/common/feature_classes.toml`, and their check in both languages. In a view: `ClassMark.add(parent, "id")` |
| `scripts/ticket_history.gd` | "Tickets of the record": the recorded tickets as history in the tab "Travel this season", only in a game **without** the model of the tickets (the default) |
| `scripts/ticket_history_checks.gd`, `scripts/ticket_history_language_checks.gd`, `tools/ticket_fixture.py OUT history` | Check of this part in English and German, from 2021 to 2027 (scenario `ticket-history`); the cases are in `ticket_history_window_checks.gd` |
| `scripts/avalanche_checks.gd`, `tools/avalanche_fixture.py` | Check of the accessors of the simulated avalanche danger (`docs/modules/avalanche.md`) on a package without tables and with invented ones |
| `tools/design_shots.sh` | Screenshots of every screen and state under xvfb (`OUT_DIR [NAME ...]`) |
| `scripts/explain.gd`, `scripts/explain_words.gd` | Page Why of the right dock: the chain of causes (`docs/modules/explain.md`); opens the orders, windows and views that texts point to |
| `scripts/water_balance.gd`, `scripts/sankey.gd` | Window Water balance (More): flow diagram of the country, a catchment or a unit |
| `scripts/advisors.gd` | Five advisors in the season report |
| `scripts/licence.gd`, `scripts/licence_screen.gd`, `scripts/licence_checks.gd` | The licence key of a release (`docs/modules/licence.md`): where the key is stored (`user://licence.key`, `licence.key` next to the executable, `UPSTREAM_LICENCE_FILE`), the screen that asks for it before anything is loaded, and the check. A checkout needs no key |
| `scripts/tutorial.gd` | Guided tour; offered once on the start screen, later under New game and in the About window (`UPSTREAM_TUTORIAL=1` or a step id) |
| `scripts/explain_checks.gd` | Check of these four in the real game; with `UPSTREAM_DEV_PRESET` and `UPSTREAM_DEMAND_STRESS` on a country that runs dry |
| `scripts/intro.gd` | One-page, skippable introduction at the start of an interactive game (role, goal, Next season, where views, build, research and reports are); skipped in automated runs unless `UPSTREAM_INTRO=1`, reopened from the About window |
| `scripts/health.gd` | Public health: the epidemic markers of the Health view (red cross above every unit at the declaration threshold, `UpstreamSim.health_markers`) and the Health window (epidemic status under the fog, measures, health research, border health checks per neighbour; `UpstreamActions.health_status`, `plan_health_checks`) |
| `scripts/politics.gd` | The Politics window: choice of a partner after an election, seats, government, programme with chances and the means against a bill, promises, laws that fell (`UpstreamActions.politics`, `plan_politics`); the line on camps and promises in the Law window |
| `scripts/diplomacy.gd` | The Diplomacy window: neighbours, treaties in force and on offer with chance and reasons, payment, complaint, sanction, withdrawal (`UpstreamActions.diplomacy`, `plan_diplomacy`) |
| `scripts/enforcement.gd` | The enforcement line and slider under each law in force of the Law window (`quote_enforcement`, `plan_enforcement`) |
| `scripts/orders.gd` | The Projects page: works with Stop or Remove and their consequences, and the other orders of the open plan with a button that takes them back (`projects`, `quote_removal`, `other_orders`, `cancel_order`) |
| `scripts/climate_panel.gd` | Era badge (observed record or simulated weather) and the climate window: temperature, CO2, the Atlantic circulation (a sandbox with its collapse), the country's emissions and law, other countries, summits |
| `scripts/smoke.gd`, `scripts/landscape_checks.gd` | Headless smoke test (run `smoke.gd`; `landscape_checks.gd` is its part, not runnable alone); landscape layers, quality views, land-use and wastewater orders |
| `scripts/sites.gd`, `shaders/sites.gdshader` | Settlement and industry models (class `UpstreamSites`): always on the map, emphasised on a plate and coloured in the water use and quality views, picked by a click; map labels placed by priority without overlaps (main settlement of a municipality, industry clusters, the hovered site); history: towns grow in extent and houses rise out of the ground when a town grows, works open with a grow-in, stand derelict and then as brownfields after closing; the history control (year slider) in the legend of the water use view previews another year; the inspector shows opening and closing years with their source and a population chart; `sites_checks.gd` is their smoke test |
| `scripts/landuse.gd` | Controls of the land-use, wastewater and treatment-train tools |
| `scripts/wetland_tool.gd` | Controls of the wetland tool (drain or restore with a share slider; limits from `wetland_info`) |
| `scripts/flood_tool.gd` | Controls of the Floodplain (reconnection or polder, hectares), Storm water (measure, share of the sealed area) and Soil care tools; facts from `unit_info` |
| `scripts/smoke_climate.gd` | Headless smoke test of time and climate |
| `scripts/audio.gd`, `scripts/music.gd`, `scripts/audio_checks.gd`, `assets/audio/`, `assets/music/`, `../scripts/fetch_audio.py`, `../scripts/make_sounds.py` | Sound and music (`docs/modules/audio.md`): recorded pieces in shuffled order with long silences (`assets/music/playlist.cfg` is the list), ambience that follows the season (recordings of river, wind, rain, thunder, flash-flood surge, a quiet winter) and interface sounds (pen stroke, page turn, stamp, soft warning); buses Master, Music, Ambience and Interface with volume and mute, "Next piece" and the credits in the About window (`user://settings.cfg`, section `audio`); silent in headless and automated runs; `audio_checks.gd` is the check |
| `shaders/` | `terrain_view` (band colour plus the view texture: ramp or class colours, desaturation and hatching by uncertainty; the national borders from their distance field, over every view), `river` (width and colour by the flow the river view may show), `flat` (outline) |

## Extension API (classes in `sim/upstream-godot/src/lib.rs`)

- Loading on a worker thread: `UpstreamSim.start_load(dir, regions)` (`regions` gives the flood rules of the
  Floodplains view of a landscape-only package, "" none) or `UpstreamActions.start_load(sim, dir, regions, region,
  seed, stress)` start it, `load_progress()` returns `stage`, `stage_index`, `stage_count`, `label`, `labels`,
  `detail`, `fraction` (0 to 1, never falling), `elapsed_s`, `stage_seconds` (label to seconds) and `finished`,
  and `finish_load()` installs the result ("" or the error). The blocking `load` runs the same code
  (`load_thread::load`).
- Saved campaigns, on `UpstreamActions` (`save_api.rs`): `save_campaign(path, label, title, frontend, wait)` (with `wait`
  false written on another thread, `save_result()`), `save_header(path)`, `check_save(path, dir, regions)` (refusal or
  warnings), `start_load_save(sim, dir, regions, path)` (then `load_progress()` and `finish_load()` as above),
  `loaded_save()` (header and the state of the interface), `unload()`.
- `UpstreamSim`: `load(dir)` (runs the spin-up), `spinup()` (cycles, converged, storage), `advance_season()`,
  `can_advance()`, `current_date()`, `current_season()`, `current_year()`, `has_report()`,
  `last_season()` (dictionary: precipitation, rain, snowfall, melt, recharge, evapotranspiration, generated_runoff, discharge,
  observed_discharge in mm over the basin, mean_discharge and mean_observed in m3/s,
  storage_start, storage_end, balance_error), `daily_discharge()`, `daily_observed()` (m3/s at
  the outlet), per-unit arrays `unit_snow()`, `unit_soil()` (mm), `unit_head()` (m above the
  drain, empty without aquifer), `unit_outflow()` (season mean, m3/s; before the first season the outflow of the spun-up
  state), `unit_spring()` (karst spring discharge, same convention), `has_karst()`, `unit_area_km2()`,
  `unit_count()`, `outlet_unit()`, `has_groundwater()`, `catchment_snow()`, `catchment_soil()`,
  `catchment_head()`, `storage()`, `field_capacity()`, `area_km2()`, `pet_method()`.
- Views and knowledge, also on `UpstreamSim` (`sim/upstream-godot/src/views_godot.rs`): `view_ids()`,
  `view_info(id)` (level, needs, names), `view_frame(id)` (RGBA float cells of the display grid,
  palette, legend, statement, per-unit values), `view_inspect(id, unit)`, `unit_at_cell(x, z)`,
  `ground_height(x, z)`, `lake_surfaces()`, `stations()`, `owned_nodes()`, `grant_node(id)`,
  `add_station(type, unit)`, `ice_cover()` (glacier ice per display cell for the terrain shader),
  `research_info()` (per knowledge node: tier name, prerequisites, unlocked stations, view levels,
  features and preview bands; `research_info.rs`). `view_info` has `available` (false when the package
  lacks the view's layer; the selector leaves such views out).
- Levers, also on `UpstreamActions` (`levers_api.rs`): `quote_enforcement(id, level)`, `plan_enforcement`, `unplan_enforcement`,
  `quote_removal(uid)`, `plan_removal`, `unplan_removal`, `desalination_available()`, `diplomacy()`, `treaty_chance(neighbour, treaty, meur)`,
  `payment_effect(neighbour, meur)`, `plan_diplomacy(step)`, `unplan_diplomacy(step)`, `pledge_outlook(cut)`, `other_orders()`,
  `cancel_order(kind, key)`. `plan_*` returns "" or the reason an order is not possible.
- Newspaper, also on `UpstreamActions` (`news_api.rs`): `news_count()`, `news_page(index)` (season, year and the
  stories with headline, deck, story, date, weight, effect lines and source; -1 = latest), `news_archive()`.
- `UpstreamSites` (`sites_api.rs`): `load(dir)`, `settlement_count()`, `industry_count()`, `years()`, `settlement_info(i, year)` (with `extent` and `buildings` of the year), `settlement_history(i)` (population at the table years), `industry_info(i, year)` (with `state`, `size_now`, `year_from`, `year_to`, `dates`, `sector`, `sizes`, `reference`), `settlement_mesh(i, year, scale)`, `industry_mesh(i, scale)`, `industry_mesh_at(i, year, scale)` (state and size of the year).
- `UpstreamClimate` (`climate_api.rs`, bound with `bind(sim)`): `available()`, `era()`, `status()`, `history()`, `knowledge_level()`,
  `plume(multiplier)`, `summits()`, `set_pledge(cut)`, `preview_lines()`.
- Ownership (country packages with `owners.csv`): `UpstreamActions.unit_owners()` (neighbour name per unit, ""
  for the player's), `neighbour_shares()`, `unit_info(u)["foreign"]`/`["owner"]`; `UpstreamSim.unit_owner_ids()`.
  Foreign units are drawn greyed out and hatched (`foreign_units` of `terrain_view`, `views.gd set_owners`),
  their towns and works greyed with the neighbour in the label, the inspector and status line name the
  neighbour, and the build tools show the refusal from the quote. Towns abroad (GeoNames names on the GHS-POP
  clusters) show country, estimated population, modelled water use and growth in the inspector; industrial
  estates abroad (GHSL non-residential surface, source `ghsl-nres`, dates `built`) their area and GHSL epochs
  (`docs/modules/sites.md`, Sites abroad).
- `UpstreamTerrain`: `load(dir)`, `terrain_mesh()` (`UV.x` band, `UV2.x` unit), `outline_mesh(width, lift)`,
  `river_mesh(lift)` (`UV2.x` unit), `band_limits()`, `band_color(i)`, `area_km2()`, `outlet_position()`;
  national borders (`borders.rs`): `border_lines()` (kind, countries, points in display cells), `border_sources()`,
  `border_field(texels_per_cell, max_cells)` (distance field as `Image.FORMAT_RGF` bytes for the terrain shader).

## Design choices

- Camera: orthographic, tilted 52 degrees, north up. Vertical exaggeration 2.
- One world unit is one 250 m grid cell. Meshes are flat-shaded with unshared vertices.
- Per-unit values reach the shaders as a float texture with one texel per unit (row 0: the
  layer normalised to 0 to 1, row 1: snow cover `1 - exp(-SWE / 40 mm)`); the terrain mesh
  carries the unit index in `UV2.x`. River width follows `0.12 + 0.8 * (Q / 40 m3/s)^0.45`
  with Q the season mean outflow of the unit; before the first season Q is the outflow of
  the spun-up model on its last day.
- Flow layer scale: logarithmic, 0.1 to 100 m3/s; karst spring layer: logarithmic, 0.01 to 10 m3/s.
- The first turn starts after the spin-up described above, in spring of the first forcing year.

## Player actions

`scripts/actions.gd` (controller), `build_mode.gd` (unit picking, hover highlight, markers, lakes) and
`action_panels.gd` (action bar, build panel with the preview ghost: a header with Preview, Order and a fold button, the
controls and the comparison with and without the work beside them, `work_preview.gd`, with the charts of the flow range on demand; project queue, windows for
research (nodes by tier with their prerequisites and unlocks, `UpstreamSim.research_info`), law (every law with its
explanation and the setting of the slider or the choice in words, from `[policy.display]` of
`regions/common/policies.toml` through `UpstreamActions.policy_level_text`), supply with the
"why" panel, Day Zero and the own water of industry and power stations (`_fill_works`), budget) use the class `UpstreamActions`
(`sim/upstream-godot/src/actions_api.rs`); the rules are in `docs/modules/actions.md`. They need the demand
tables in the package: `cargo run --release -p upstream-godot --bin export_demand -- --catchment $C
--water-use regions/austria/water_use.toml --out data/export/ybbs-opponitz`; without them the game runs as before.
Mode of the run (`scripts/mode_screen.gd`, `docs/modules/modes.md`): an interactive start asks for it; `UPSTREAM_MODE=campaign:YEAR`,
`scenario:ID` or `sandbox[:warming_k=2,demand_factor=3,emissions_path=ssp370,free_money=1,free_capital=1,all_knowledge=1,amoc=1,amoc_year=2030,amoc_strength=0.8]` sets it, `ask[:campaign|scenario|sandbox]`
opens the start screen also in a screenshot run. `UPSTREAM_ECONOMY=off` starts a new run without the economic model (`docs/modules/economy.md`, section 1). Automated runs without it play the campaign to 2100. `UPSTREAM_PANEL=run` (or `run_end`,
scrolled down) opens the Run window, `UPSTREAM_PLAY_ON=1` continues a completed run as free play, `UPSTREAM_SEED=N` sets the seed
(1 in automated runs, a new one in every interactive game).
Environment for automated runs: `UPSTREAM_TOOL`, `UPSTREAM_PICK`, `UPSTREAM_PICK2`, `UPSTREAM_PREVIEW`,
`UPSTREAM_ORDER`, `UPSTREAM_PANEL` (research, law, supply, budget), `UPSTREAM_DEMAND_STRESS`,
`UPSTREAM_REGIONS`, `UPSTREAM_REGION`, `UPSTREAM_CLIMATE_WEIGHT` (game weight of the player's emissions), `UPSTREAM_DEV_KEEP_OFFICE`, `UPSTREAM_DEV_OFFERS=1` (the run starts after a narrow victory with a coalition partner to choose; `UPSTREAM_ACCEPT_OFFER=1` takes the first one), `UPSTREAM_DEV_CHOLERA=persons[:first-last]` (infected persons introduced in the seasons first to last, for an epidemic on screen). `UPSTREAM_PANEL` also takes `economy` (the Economy window, `scripts/economy.gd`; only with the economic model on, `docs/modules/economy.md` section 8a), `why`, `why:ID[>ID...]` (a trail of causes), `balance[:country|above:N|unit:N][,year][,m3]`, `advisors`, `politics` (camps, government, programme, promises), `diplomacy` (with `UPSTREAM_NEIGHBOUR=id` for the neighbour in detail), `removal` (the question about giving up the first work), `health`, `law_health`, `law_land` and `law_buildings` (the Law window scrolled to Public health, to Land, fields and roads: soil protection, fertiliser limit, road-salt limit, or to Towns and buildings: the water-saving building code, whose effect on the household demand of a unit the inspector of the water use view shows). `UPSTREAM_PLAN_LAW=id=level[,id=level]` queues laws before the first season (screenshots of laws pending or in force); `UPSTREAM_PLAN_FLOODPLAIN=unit=ha[,unit=ha]` orders floodplain reconnections before the first season (the Floodplains view after their build time); `UPSTREAM_LAW_SLIDER=id=level` moves the slider of one law in the law window, so its quote (capital, delay, money, enforcement, target approval) shows; `UPSTREAM_LAW_ENFORCEMENT=id` unfolds the enforcement of a law in force. `UPSTREAM_TOOL` also takes `landuse` (shares of forest, wetland,
farmland and town of a unit), `wastewater` (upgrade of the plants of a unit) and `wetland` (drain or restore the
wetland of a unit; `UPSTREAM_WETLAND_SHARE=P` sets the target to P percent of the unit; the tool is shown only for
packages with a wetland layer, `docs/modules/wetlands.md`), `floodplain` (`UPSTREAM_FLOOD_MODE=polder`,
`UPSTREAM_FLOOD_HA=H`), `storm_water` (`UPSTREAM_STORM_MEASURE=retention|unsealing|separation`, `UPSTREAM_STORM_SHARE=P`),
`river_restoration` (`UPSTREAM_RESTORE_KM=K`, `docs/modules/river-restoration.md`) and
`soil_care` (`docs/modules/floodplains.md`, `stormwater.md`, `soil.md`); the plant tool has a
treatment-train chooser (`scripts/landuse.gd`, rules in `regions/common/landscape.toml`). `UpstreamActions.wetland_info(unit)`
gives the wetland state and the limits of one order.
