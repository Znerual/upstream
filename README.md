# Upstream

A turn-based strategy game about drinking water. You lead a real country (first: Austria in
the Danube basin) and keep its people supplied with safe water from rivers, lakes, springs
and groundwater, season by season, from 1950 onward. The weather follows the observed
historic record; your decisions, your neighbours' decisions and global emissions make it
diverge. A scientifically grounded climate, land and hydrology simulation runs underneath a
top-down low-poly map.

Status (2026-12-15): playable, not released. The simulation roadmap of `docs/design.md` section 9 is built: terrain and river
network, groundwater and karst springs, lakes, reservoirs and wetlands, sectoral water demand and allocation, snow, glaciers,
layered soil and land cover, water quality and waterborne disease, a climate layer (FaIR, pattern scaling, EURO-CORDEX
precipitation), an observation model with forecast ensembles, a stochastic weather generator for the years after the record,
a society model (budget, interest groups, laws, diplomacy, neighbours), the whole country as one connected model, land use and
moisture recycling, floodplains and storm water, hydropower, erosion and sediment, river ecology, an hourly step for small
catchments, virtual water and food trade, managed aquifer recharge, land levers and river ice with Alpine hazards. The front end
plays a season per turn from 1950 on the ink-on-paper map: views, a search for regions by measures and limits (`docs/modules/analysis.md`), the weather of each season on the map, the rest of Europe drawn around it, build, research, law,
supply and budget windows, a newspaper of historic world events, a climate window and background music with a recorded soundscape. Game
packages exist for the Ybbs at Opponitz and at Greimpersdorf, the Oetztaler Ache and the whole of Austria (10 km and 5 km
units). `scripts/release.sh` builds a self-contained Linux x86_64 (and, untested, Windows x86_64) release folder and archive. Campaigns can be saved and loaded, and end after 2100
with a grade; scenarios and a sandbox are the other modes. Not done: a test of the Windows build (it is cross-compiled and
exported, never run), and the choice of a licence (an owner decision; `CREDITS.md` lists the attributions and the data that restrict a public
release). The open points are in `docs/design.md` section 10.

## Layout

| Path | Content |
|---|---|
| `docs/design.md` | Current design draft: game loop, mechanics, simulation architecture, data, decisions |
| `docs/research/` | Research reports with sources (models, data, divergence, quality, knowledge tree, runtime, comparable games) |
| `docs/brainstorm/` | Early brainstorm notes |
| `sim/upstream-sim/` | Engine-independent Rust simulation crate |
| `sim/upstream-cli/` | Command-line runner for the simulation |
| `sim/upstream-godot/` | Godot 4 GDExtension (godot-rust) adapting the simulation and the terrain package |
| `sim/upstream-licence/` | Licence keys of a release: a signed text that names its holder and its last day (`docs/modules/licence.md`) |
| `frontend/` | Godot 4 project: low-poly map, season loop UI, sound (see `frontend/README.md`) |
| `regions/` | Region tables and configuration (`common/`, `austria/`); shipped with a release |
| `pipeline/` | Offline data pipeline (Python through `uv`) that builds the game packages |
| `scripts/` | Setup, play, release (`release.sh`) and sound (`fetch_audio.py` fetches and prepares the recordings, `make_sounds.py`) |
| `CREDITS.md` | Data sources, fonts, pictures and software licences of what a release ships, with attribution texts and flags |

## Build and test

```sh
cargo test
cargo run -p upstream-cli -- column <forcing.csv> <latitude_deg>
```

`scripts/gate.sh fast` runs the checks for the work on a change, `scripts/gate.sh merge` those before a merge into main
(`docs/testing.md`).

The forcing CSV has the header `date,precipitation_mm,t_min_c,t_max_c`.

## Reproduce

`docs/reproduce.md` takes a fresh clone to the built game, the Ybbs game packages and the country model from public
sources: `scripts/setup.sh --install` checks and installs the toolchains (Rust, uv, Godot 4.7.2 into `.tools/`, nothing
system-wide), then `pipeline/reproduce.py` builds, downloads in the right order, runs the catchment and country pipelines
with the committed calibration results (`regions/austria/params/`) and runs the checks. `pipeline/raw_sources.toml` lists
every raw data source, its licence and how it is obtained; only the Copernicus CDS (ERA5-Land, RGI 7) needs a free
account. With the data folder of another checkout: `UPSTREAM_DATA_CACHE=/path/to/data scripts/setup.sh --quick`.

## Front end

A Godot 4 front end (godot-rust, GL Compatibility renderer) shows the Ybbs catchment as a
flat-shaded low-poly map coloured by elevation band, with the catchment outline and rivers.
Each turn is one meteorological season: "Next season" runs the simulation for the 90 or so
days of the season and updates snow cover per band (white tint), river width and colour
(by runoff) and the HUD panels (snow, soil moisture, rainfall, evapotranspiration,
simulated versus observed runoff). All hydrology stays in `upstream-sim`; `sim/upstream-godot`
only adapts it, and the GDScript in `frontend/scripts/` is UI glue.

```sh
# the game package (after the catchment steps, docs/reproduce.md)
uv run --project pipeline python -I pipeline/build_region.py regions/austria/catchments/ybbs-opponitz.toml --steps display
frontend/build.sh
scripts/play.sh                  # the game (scripts/play.sh austria: the country map; austria-5km: the 5 km map)
frontend/check.sh                # the gates of the front end
```

See `frontend/README.md` for the toolchain, controls, the headless smoke test and screenshots.

## Release build

```sh
scripts/release.sh                       # build/release/upstream-<version>-<commit>-linux-x86_64/ and .tar.xz
scripts/release.sh --package ybbs-opponitz --package austria
```

The script exports the game with the preset of `frontend/export_presets.cfg`, builds the library with the paths of the
build machine removed, and adds `regions/`, the chosen packages from `data/export/`, `CREDITS.md`, licence texts and a README.
The first run downloads the official Godot export templates into `.release-tools/` (documented in the script). Nothing is
published, tagged or uploaded by it.

A release opens only with a personal licence key (`docs/modules/licence.md`). Make one for each person and send the text:

```sh
cargo run --release -p upstream-cli -- licence issue --name "Anna Example"   # 90 days
```
