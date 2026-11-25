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
