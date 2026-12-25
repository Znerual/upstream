# Avalanche danger from a layered snow cover (roadmap item 29, phase 1)

State: built, **switched off** (`enabled = false` in `regions/austria/avalanche.toml`). It gives a danger level for every warning region and
winter day. Nothing in the game reads it yet: no damage, no closure, no view. Research, sources and tests: `docs/research/avalanche.md`.

| Path | Content |
|---|---|
| `sim/upstream-sim/src/avalanche/mod.rs` | Cells, weather on slopes, drift, regions, `Avalanches::run`, snapshot |
| `avalanche/column.rs`, `sun.rs`, `fast.rs` | Snow of one slope and its stability; sun on slopes; exponential and logarithm with the same bits everywhere |
| `avalanche/danger.rs` | Features and the fitted law of the danger level |
| `avalanche/terrain.rs`, `sim/upstream-cli/src/avalanche_cmd.rs` | Offline: tables of a package from rasters |
| `pipeline/avalanche_tables.py` | Offline: brings terrain, units, warning regions and mapped paths onto one grid |
| `sim/upstream-godot/src/avalanche_game.rs` | Switch, tables, weather of the season, `SeasonReport::avalanches` |
| `regions/common/avalanche.toml`, `regions/austria/avalanche.toml` | Physics and terrain rules; switch, wind factors, sources, fitted law |
| `sim/upstream-godot/examples/avalanche_hindcast.rs` | Cost, comparison with the prototype and with recorded danger levels |

## 1. Model

- **Cell:** the release terrain (28 to 55 degrees, above 1,000 m) of a unit in one of four elevation bands, with four slopes of 38 degrees facing north, east,
  south and west. Austria on the 10 km map: 1,317 cells, 12,258 km2, 5,268 slopes.
- **Snow:** up to six layers with water equivalent, density, temperature, liquid water, grain state, buried surface hoar and age. Two steps a day.
  The slopes start bare on 31 August.
- **Weather:** the daily weather of the unit, moved to the height of the cell (0.55 K per 100 m), with the snowfall correction of the package.
- **Wind:** the daily wind at 2 m, brought to 10 m (FAO-56, eq. 47) and to the crest by a factor from the terrain. The direction is drawn once a day for the
  whole country, as a function of the seed and the date, and read from the wind rose of each unit (weighted with the transport).
- **Drift:** above the threshold of Li and Pomeroy (1997) dry, loose snow moves over the crest at the rate of Pomeroy (1991).
- **Stability:** stress over strength at every layer boundary under at least 15 cm of snow, by its own weight and with a skier.
- **Danger level:** 17 features of a region, weighted with the release terrain, in an ordered logistic law with levels 1 to 4 (4 stands for 4 and 5),
  November to April.

One change against the prototype: water that freezes in the pack fills the pores, so the layer keeps its thickness and becomes denser. In the prototype the layer
grew instead. Snow that the wind takes keeps its account: what is too little for a layer (0.2 mm) counts as sublimated.

## 2. Beside the snow store

The model reads the weather only. The basin, the snow store and the discharge do not depend on it. The weather of a season is kept and the model runs at the end of the
season in one piece, because then the threads meet only every 16 days. The result has the same bits with any number of threads. Previews never run it.

**Save.** The layers are in the group `optional` of the game's snapshot (`snapshot.rs`): with the switch off, a save has the same bytes as before. A save made
without the model loads with the switch on; the winter so far is then computed first. A save made with the model loads with the switch off and loses the layers.

## 3. Tables of a package

`uv run --project pipeline python -I pipeline/build_country.py <config> --steps avalanche --avalanche eaws-wlv` writes `avalanche/` into an existing package:

| File | Content |
|---|---|
| `cells.csv` | unit, band, height, wind factor of the crest, release terrain by aspect |
| `regions.csv`, `region_cells.csv` | warning regions (EAWS micro regions, 140 with release terrain) and their release terrain by cell |
| `wind_rose.csv` | share of the snow transport by the direction the wind comes from |
| `paths.csv`, `path_cells.csv` | mapped avalanche paths of the control service and the release terrain inside each, by cell and aspect. **For phase 2; not read yet** |

The raw folders are `data/raw/eaws-regions/` and `data/raw/wlv-avalanche/` (names in `regions/austria/avalanche.toml`), besides the surface model and ERA5-Land. Without the file of
the paths the two path tables are empty and everything else stays the same: release terrain always comes from the terrain, so a country without mapped paths works.

## 4. Interface for phase 2 (release and reach)

`Avalanches::run` hands over a `Day` per day: `regions` (level, score, means, three-day snowfall) and `cells` in the order of
`Avalanches::cells()`. A `CellDay` has the new snow, the rain and, by aspect, the drift deposit and the stability (natural, with a skier, persistent
layer, wetness, depth). `path_cells.csv` ties a mapped path to cells and aspects.

The transport links take events, not probabilities. On the branch game/transport-4 (read on 2026-12-25, not merged) `economy2/transport/closures.rs` has the cause
`Avalanche` and `LinkTrigger { day, link, cause, days: Option<f64> }`. Phase 2 therefore has to give **one event for every link and day with a release that reaches it**; `days` is the
duration if the size is known, `None` lets the transport model draw it as for snow. The draws belong to the avalanche model (winter, storm and region factors
are shared between links).

## 5. Tests

Water is conserved with drift through a winter; layers never go negative; strength and its loss with water against Jamieson and Johnston (2001) and
Yamanoi and Endo (2002); radiation against example 8 of FAO-56; a season in one call and in single days, and a restored model, give the same bits; the
basin is identical with and without the model.

## 6. Limits

- The level is a simulation and must be named so; it is not a bulletin.
- On four winters of bulletins never seen before, the layers did not agree more often than plain snowfall; they order the days better.
- Levels 4 and 5 are one level. Level 4 is found on 58 % of its days, with 55 % false alarms, about as well as by the bulletin of the day before.
- Growth of facets and hoar, lee length, loss in the drift and lapse rates are estimates.
- No release, size, reach, forest or defence structures. The avalanche rule of `hazards.toml` (50 mm in three days) still makes the damages of the game.

## 7. Cost

Austria on the 10 km map, a winter season of 90 days: 0.43 s of one core; 0.14 s with all sixteen threads and 0.19 to 0.33 s with three, measured on an overloaded
machine (load above 20 on 16 cores). Budget: 0.2 s. A save in winter grows from 20.1 to 21.4 MB.
