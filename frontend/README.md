# Upstream front end (Godot 4)

Vertical slice: the upper Ybbs above the gauge Opponitz as a low-poly map with a season
loop. The simulation is the distributed basin model of `sim/upstream-sim` (one land column per
unit catchment, river routing, aquifer); `sim/upstream-godot` adapts it. The GDScript here
is UI glue.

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

The game reads a package directory (default `data/export/ybbs/` at the repository root,
override with the environment variable `UPSTREAM_DATA`). It has two parts, both written
from the processed pipeline output (see the top-level README for how that is produced;
`P` is a checkout holding `data/processed/`).

1. The display terrain (`terrain.json`, `elevation.f32`, `mask.u8`, `band.u8`; 250 m grid
   with margin and the river polylines):

   ```sh
   uv run --project pipeline python -I pipeline/terrain_export.py \
     $P/data/processed/ybbs/dem25.tif $P/data/processed/ybbs/catchment data/export/ybbs
   ```

2. The basin package for the distributed model, written by a Rust binary (all aggregation
   uses `upstream_sim::forcing`):

   ```sh
   cargo run --release -p upstream-godot --bin export_package -- \
     [--processed $P/data/processed/ybbs] [--units 200|40] [--out data/export/ybbs]
   ```

   `--units 200` (default) uses the 5 km unit catchments (23 units, 6.7 MB package),
   `--units 40` the 1 km units (449 units, 124 MB). It reads `units-<n>/` (units, links,
   labels, parameters), `spartacus-raw/` (RR, TN, TX cubes, dates, cell index) and
   `discharge.csv`, and writes next to the terrain files:

   | File | Content |
   |---|---|
   | `basin.json` | manifest: units, outlet unit, days, first and last date |
   | `units.csv`, `links.csv` | unit table (area, reach length, mean and outlet elevation, downstream) and aquifer links |
   | `params.txt` | `params-basin-gw.txt` if present, else `params-basin.txt`: land, velocity and aquifer parameters; a missing `rain_correction` is 1.0, no aquifer keys means the conceptual lower zone |
   | `dates.txt` | forcing dates, consecutive days |
   | `forcing_precipitation.f32`, `forcing_tmin.f32`, `forcing_tmax.f32` | float32, days x units, day-major: area-weighted unit means of mm per day and degrees C |
   | `discharge_m3s.f32` | observed outlet discharge in m3/s per day, NaN if missing |
   | `unit.u16` | unit index per display cell (majority of the 25 m labels), 65535 outside |

   Re-run it after the forcing, the unit catchments or the parameters change; the display
   terrain has to exist first because the unit raster follows its grid. The old band files
   (`bands.csv`, `forcing_bands.csv`, `params-hargreaves.txt`) are no longer read.

PET is Hargreaves-Samani per unit from the unit mean `t_min` and `t_max` at latitude 47.85
(Penman-Monteith per unit is not available yet).

## Build and run

```sh
frontend/build.sh            # cargo build --release, copies the library to frontend/bin/
godot --path frontend        # run the game (add --rendering-driver opengl3 under a virtual display)
godot --path frontend --editor
```

`frontend/build.sh --debug` builds an unoptimised library instead.

Controls: "Next season" advances one meteorological season (DJF, MAM, JJA, SON; the game
starts in spring 1963 from a spun-up state, see below). The layer buttons at the bottom
colour the unit catchments by: terrain (elevation bands with snow tint), soil moisture, snow, groundwater head
above the drain or river outflow, with a legend. Drag with any mouse button or use the
arrow keys to pan, wheel to zoom.

Spin-up: the first two forcing years (1961 and 1962) are run repeatedly as one cycle until
the active storage (all water stores minus the water below the aquifer drain level, which
is constant) changes by less than 1 % between two cycles (at most 40 cycles); then January
and February 1963 are run once more and the calendar stands at 1 March 1963. The method and
its limits are described in the module documentation of `sim/upstream-godot/src/game.rs`.
On the 5 km package it converges after 2 cycles. It does not remove the spring 1963
overshoot (521 mm simulated against 373 mm observed): the model carries a snowpack of
about 370 mm into March 1963 after the very cold winter, which is a property of the
calibrated model, not of the initial state (the continuous run of `upstream-cli basin`
gives 460 mm).

## Checks

```sh
cargo test && cargo clippy --all-targets && cargo fmt --check

# First run in a fresh checkout: import the project once so Godot registers the
# extension classes (the import may abort on exit; the cache is written anyway).
godot --headless --path frontend --import
# Headless smoke test: loads the extension and the package, advances 8 seasons, checks the
# spin-up, the per-unit arrays and the water balance, prints values and SMOKE OK.
godot --headless --path frontend -s res://scripts/smoke.gd

# Screenshot under a virtual display (N seasons are advanced first; UPSTREAM_LAYER is one of
# terrain, soil, snow, groundwater, flow).
UPSTREAM_SEASONS=4 UPSTREAM_LAYER=flow UPSTREAM_SCREENSHOT=$PWD/screenshots/map.png \
  xvfb-run -a -s "-screen 0 1440x810x24" godot --path frontend --rendering-driver opengl3
```

## Layout

| Path | Content |
|---|---|
| `project.godot`, `upstream.gdextension` | Project settings; extension manifest pointing at `bin/libupstream_godot.so` |
| `scenes/main.tscn` | Root node; `scripts/main.gd` builds the rest in code |
| `scripts/main.gd` | Map, camera, season loop, feedback to shaders |
| `scripts/hud.gd` | HUD panels, layer buttons, legend and charts |
| `scripts/smoke.gd` | Headless smoke test |
| `shaders/` | `terrain` (band colour with snow tint, or a layer ramp per unit), `river` (width and colour by the unit outflow), `flat` (outline) |

## Extension API (classes in `sim/upstream-godot/src/lib.rs`)

- `UpstreamSim`: `load(dir, latitude_deg)` (runs the spin-up), `spinup()`, `advance_season()`,
  `can_advance()`, `current_date()`, `current_season()`, `current_year()`, `has_report()`,
  `last_season()` (dictionary: precipitation, evapotranspiration, generated_runoff, discharge,
  observed_discharge in mm over the basin, mean_discharge and mean_observed in m3/s,
  storage_start, storage_end, balance_error), `daily_discharge()`, `daily_observed()` (m3/s at
  the outlet), per-unit arrays `unit_snow()`, `unit_soil()` (mm), `unit_head()` (m above the
  drain, empty without aquifer), `unit_outflow()` (season mean, m3/s), `unit_area_km2()`,
  `unit_count()`, `outlet_unit()`, `has_groundwater()`, `catchment_snow()`, `catchment_soil()`,
  `catchment_head()`, `storage()`, `field_capacity()`, `area_km2()`, `pet_method()`.
- `UpstreamTerrain`: `load(dir)`, `terrain_mesh()` (`UV.x` band, `UV2.x` unit), `outline_mesh(width, lift)`,
  `river_mesh(lift)` (`UV2.x` unit), `band_limits()`, `band_color(i)`, `area_km2()`, `outlet_position()`.

## Design choices

- Camera: orthographic, tilted 52 degrees, north up. Vertical exaggeration 2.
- One world unit is one 250 m grid cell. Meshes are flat-shaded with unshared vertices.
- Per-unit values reach the shaders as a float texture with one texel per unit (row 0: the
  layer normalised to 0 to 1, row 1: snow cover `1 - exp(-SWE / 40 mm)`); the terrain mesh
  carries the unit index in `UV2.x`. River width follows `0.12 + 0.8 * (Q / 40 m3/s)^0.45`
  with Q the season mean outflow of the unit; before the first season Q is the upstream
  area times the long-term mean observed discharge per area.
- Flow layer scale: logarithmic, 0.1 to 100 m3/s.
- The first turn starts after the spin-up described above because the forcing starts in 1961.
