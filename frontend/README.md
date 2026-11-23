# Upstream front end (Godot 4)

Vertical slice: the upper Ybbs above the gauge Opponitz as a low-poly map with a season
loop. Logic is in Rust (`sim/upstream-godot` adapting `sim/upstream-sim`); the GDScript here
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
override with the environment variable `UPSTREAM_DATA`). Create it from the processed
pipeline output (see the top-level README for how that is produced):

```sh
P=/path/to/checkout/with/data/processed
uv run --project pipeline python -I pipeline/terrain_export.py \
  $P/data/processed/ybbs/dem25.tif $P/data/processed/ybbs/catchment data/export/ybbs
```

This writes `terrain.json`, `elevation.f32`, `mask.u8`, `band.u8` (250 m grid with margin)
and copies `bands.csv`, `forcing_bands.csv`, `discharge.csv` and `params-*.txt`. Re-run it
after the forcing or parameters change. If `forcing_bands.csv` has the columns
`vapour_pressure_kpa`, `solar_radiation_mj` and `wind_2m_ms` the simulation uses
Penman-Monteith PET and `params-pm.txt`; otherwise Hargreaves-Samani and
`params-hargreaves.txt`; without a parameter file the library defaults apply.

## Build and run

```sh
frontend/build.sh            # cargo build --release, copies the library to frontend/bin/
godot --path frontend        # run the game (add --rendering-driver opengl3 under a virtual display)
godot --path frontend --editor
```

`frontend/build.sh --debug` builds an unoptimised library instead.

Controls: "Next season" advances one meteorological season (DJF, MAM, JJA, SON; the game
starts in spring 1963 after a two-year silent warm-up from 1961). Drag with any mouse
button or use the arrow keys to pan, wheel to zoom.

## Checks

```sh
cargo test && cargo clippy --all-targets && cargo fmt --check

# First run in a fresh checkout: import the project once so Godot registers the
# extension classes (the import may abort on exit; the cache is written anyway).
godot --headless --path frontend --import
# Headless smoke test: loads the extension and the package, advances 8 seasons, prints values.
godot --headless --path frontend -s res://scripts/smoke.gd

# Screenshot under a virtual display (N seasons are advanced first).
UPSTREAM_SEASONS=4 UPSTREAM_SCREENSHOT=$PWD/screenshots/map.png \
  xvfb-run -a -s "-screen 0 1440x810x24" godot --path frontend --rendering-driver opengl3
```

## Layout

| Path | Content |
|---|---|
| `project.godot`, `upstream.gdextension` | Project settings; extension manifest pointing at `bin/libupstream_godot.so` |
| `scenes/main.tscn` | Root node; `scripts/main.gd` builds the rest in code |
| `scripts/main.gd` | Map, camera, season loop, feedback to shaders |
| `scripts/hud.gd` | HUD panels and charts |
| `scripts/smoke.gd` | Headless smoke test |
| `shaders/` | `terrain` (band colour, snow tint), `river` (width and colour by runoff), `flat` (outline) |

## Extension API (classes in `sim/upstream-godot/src/lib.rs`)

- `UpstreamSim`: `load(dir, latitude_deg)`, `advance_season()`, `can_advance()`,
  `current_date()`, `current_season()`, `current_year()`, `last_season()` (dictionary of
  season totals in mm), `daily_runoff()`, `daily_observed()`, `band_snow()`, `band_soil()`,
  `catchment_snow()`, `catchment_soil()`, `field_capacity()`, `pet_method()`.
- `UpstreamTerrain`: `load(dir)`, `terrain_mesh()`, `outline_mesh(width, lift)`,
  `river_mesh(lift)`, `band_limits()`, `band_color(i)`, `area_km2()`, `outlet_position()`.

## Design choices

- Camera: orthographic, tilted 52 degrees, north up. Vertical exaggeration 2.
- One world unit is one 250 m grid cell. Meshes are flat-shaded with unshared vertices.
- Snow cover per band: `1 - exp(-SWE / 40 mm)`, blended to white. River flow factor:
  season mean runoff divided by 2.5 mm per day.
- The first turn starts after a two-year warm-up because the forcing starts in 1961.
