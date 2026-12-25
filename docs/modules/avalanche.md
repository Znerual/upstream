# Avalanche danger, release and closed links from a layered snow cover (roadmap item 29, phases 1 and 2)

State: built, **switched off** (`enabled = false` in `regions/austria/avalanche.toml`). It gives a danger level for every warning region and
winter day, and the transport links that avalanches close (`SeasonReport::avalanches`). The transport model does not read them yet; no damage, no view. It stays off because the release law failed the test of the great winters. Research, sources and tests: `docs/research/avalanche.md`.

| Path | Content |
|---|---|
| `sim/upstream-sim/src/avalanche/mod.rs` | Cells, weather on slopes, drift, regions, `Avalanches::run`, snapshot |
| `avalanche/column.rs`, `sun.rs`, `fast.rs` | Snow of one slope and its stability; sun on slopes; exponential and logarithm with the same bits everywhere |
| `avalanche/danger.rs` | Features and the fitted law of the danger level |
| `avalanche/release.rs` | Release law, clusters, events on transport links |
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
| `release_units.csv` | warning region group of the unit and the Gumbel law of its largest snowfall sums of 15 and 30 days (`upstream-cli avalanche extremes`, from the weather record of the package) |
| `link_release.csv` | share of the release terrain of a unit from which avalanches reach a link (`upstream-cli avalanche links`) |
| `wind_rose.csv` | share of the snow transport by the direction the wind comes from |
| `paths.csv`, `path_cells.csv` | mapped avalanche paths of the control service and the release terrain inside each, by cell and aspect. Not read by the game |

The two release tables need the transport step before (`transport/inputs/link_points.csv`). Without them the model gives danger levels only.

The raw folders are `data/raw/eaws-regions/` and `data/raw/wlv-avalanche/` (names in `regions/austria/avalanche.toml`), besides the surface model and ERA5-Land. Without the file of
the paths the two path tables are empty and everything else stays the same: release terrain always comes from the terrain, so a country without mapped paths works.

## 4. Release and reach

`Release::step` takes the cells of a day (`CellDay::means`) and returns the links that avalanches close.

1. **Rate** of a unit with more than 2 km2 of release terrain, November to April: log-linear in 16 features (snowfall of 1, 3 and 30 days, depth, season, rain, wetness, stability, persistent layers, local return periods of 15 and 30 days,
   their product with the new snow, share of the country in an extreme situation), the area and the province.
2. **Clusters:** gamma factors with mean 1 for the winter, for five days in the country and for five days in a group of warning regions.
3. **Reach:** share of the release terrain inside the mapped paths that the link crosses in the open. In paths above 10 km2, and without mapped paths, tracks down the steepest way to the angle alpha = 0.946 beta - 0.83 degrees (Lied et al. 1995).
4. **Closure:** 4.5 for each avalanche that reaches the line, set on the Arlberg railway.

Draws depend on the seed, the date, the group and the name of the link only: the number of threads, the order of links and further links change none of them. The state is the snowfall of 30 days by unit; it is in the optional group
`avalanche_release` of a save.

**Into the transport model.** `SeasonDanger::closures` holds (day of the season, name of the link). On the branch game/transport-4 (not merged) each becomes a `LinkTrigger { day, link, cause: Avalanche, days: None }`; `None` lets the transport model draw the duration
from its recorded list. While this model is on it replaces the snow rule of the links, because the record does not support two causes (`docs/research/avalanche.md`, section 15).

## 5. Tests

Water is conserved with drift through a winter; layers never go negative; strength and its loss with water against Jamieson and Johnston (2001) and
Yamanoi and Endo (2002); radiation against example 8 of FAO-56; a season in one call and in single days, and a restored model, give the same bits; the
basin is identical with and without the model. Release: the return period of a Gumbel law, mean and variance of the gamma draws, frequency and clustering of closures, a restored release draws the same, reach of a slope by hand.

## 6. Limits

- The level is a simulation and must be named so; it is not a bulletin.
- On four winters of bulletins never seen before, the layers did not agree more often than plain snowfall; they order the days better.
- Levels 4 and 5 are one level. Level 4 is found on 58 % of its days, with 55 % false alarms, about as well as by the bulletin of the day before.
- Growth of facets and hoar, lee length, loss in the drift and lapse rates are estimates.
- The release law gives 2 of 7 held-out great winters within a factor of 2 (5 were required): winters without a long accumulation of snow come out 3 to 6 times too small.
- On a Swiss record with measured snow the law is no better than the three-day sum of new snow, and it misses short storms on little old snow (1953/54, 1983/84). Before 1961 the weather of the game is reanalysis and too weak in storms (section 17 of the research).
- The frequency of closures is set on one line, the Arlberg railway. Their dates are no better than with a limit on snowfall.
- No size, forest or single defence works; tracks from the terrain reach 2.7 times the terrain of the mapped paths. The avalanche rule of `hazards.toml` (50 mm in three days) still makes the damages of the game.

## 7. Cost

With the release and eight threads, the reference of a normal player machine: 0.11 to 0.13 s for a winter season of 90 days on the 10 km map of Austria (load 13 to 19 on 16 cores), 0.17 to 0.27 s at load 19 to 31. Earlier, without the release: 0.43 s of one core; 0.14 s with all sixteen threads and 0.19 to 0.33 s with three, measured on an overloaded
machine (load above 20 on 16 cores). Budget: 0.2 s. A save in winter grows from 20.1 to 21.4 MB.
