# Upstream

A turn-based strategy game about drinking water. You lead a real country (first: Austria in
the Danube basin) and keep its people supplied with safe water from rivers, lakes, springs
and groundwater, season by season, from 1950 onward. The weather follows the observed
historic record; your decisions, your neighbours' decisions and global emissions make it
diverge. A scientifically grounded climate, land and hydrology simulation runs underneath a
top-down low-poly map.

Status: design phase, simulation v0 and a first front-end vertical slice (Ybbs map and season loop).

## Layout

| Path | Content |
|---|---|
| `docs/design.md` | Current design draft: game loop, mechanics, simulation architecture, data, decisions |
| `docs/research/` | Research reports with sources (models, data, divergence, quality, knowledge tree, runtime, comparable games) |
| `docs/brainstorm/` | Early brainstorm notes |
| `sim/upstream-sim/` | Engine-independent Rust simulation crate |
| `sim/upstream-cli/` | Command-line runner for the simulation |
| `sim/upstream-godot/` | Godot 4 GDExtension (godot-rust) adapting the simulation and the terrain package |
| `frontend/` | Godot 4 project: low-poly map, season loop UI (see `frontend/README.md`) |

## Build and test

```sh
cargo test
cargo run -p upstream-cli -- column <forcing.csv> <latitude_deg>
```

The forcing CSV has the header `date,precipitation_mm,t_min_c,t_max_c`.

## Reproduce the Ybbs v0 run

First validation catchment: Ybbs at Opponitz (Mirenau), eHYD HZB 207654, 506.9 km2.

```sh
# Gauges (eHYD surface-water bundle, about 105 MB)
mkdir -p data/raw/ehyd && curl -L -o data/raw/ehyd/owf.zip \
  "https://ehyd.gv.at/services/AreaSelection/download?cat=owf&reg=10" && \
  unzip -q data/raw/ehyd/owf.zip -d data/raw/ehyd/owf
uv run --project pipeline python -I pipeline/ehyd_stations.py data/raw/ehyd/owf --river Ybbs

# Climate (SPARTACUS 1 km daily, 1961-2023) and terrain (BEV ALS DTM read at 25 m)
uv run --project pipeline python -I pipeline/spartacus_download.py data/raw/spartacus/ybbs \
  --bbox 47.65,14.6,48.0,15.25 --years 1961-2023
uv run --project pipeline python -I pipeline/dem_bev.py data/processed/ybbs/dem25.tif \
  --bbox 47.65,14.6,48.0,15.25

# Catchment, elevation bands, band forcing, observed runoff
uv run --project pipeline python -I pipeline/catchment.py data/processed/ybbs/dem25.tif \
  data/processed/ybbs/catchment --outlet 512013.5,444598.61 --outlet-crs 31287 --area 506.9
uv run --project pipeline python -I pipeline/forcing_bands.py data/processed/ybbs/catchment \
  data/raw/spartacus/ybbs data/raw/ehyd/owf/Q-Tagesmittel/Q-Tagesmittel-207654.csv data/processed/ybbs

# Simulate and score
cargo run --release -p upstream-cli -- bands data/processed/ybbs 47.85
```

ERA5-Land (from 1950) needs a Copernicus CDS account and `~/.cdsapirc`; see
`pipeline/era5land_download.py`.

## Front end

A Godot 4 front end (godot-rust, GL Compatibility renderer) shows the Ybbs catchment as a
flat-shaded low-poly map coloured by elevation band, with the catchment outline and rivers.
Each turn is one meteorological season: "Next season" runs the simulation for the 90 or so
days of the season and updates snow cover per band (white tint), river width and colour
(by runoff) and the HUD panels (snow, soil moisture, rainfall, evapotranspiration,
simulated versus observed runoff). All hydrology stays in `upstream-sim`; `sim/upstream-godot`
only adapts it, and the GDScript in `frontend/scripts/` is UI glue.

```sh
P=/path/to/main/checkout   # holds data/processed/ybbs
uv run --project pipeline python -I pipeline/terrain_export.py $P/data/processed/ybbs/dem25.tif \
  $P/data/processed/ybbs/catchment data/export/ybbs
frontend/build.sh
godot --path frontend            # Godot 4.7 editor binary
```

See `frontend/README.md` for the toolchain, controls, the headless smoke test and screenshots.
