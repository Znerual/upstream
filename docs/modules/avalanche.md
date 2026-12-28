# Avalanche danger, release and closed links from a layered snow cover (roadmap item 29, phases 1 and 2)

State: five switches in `regions/austria/avalanche.toml`. `danger` was switched on by the owner on 2026-12-25, `events` after its test of 2026-12-27, `level` and `damage` after their tests of 2026-12-28.

| Switch | Default | What it does |
|---|---|---|
| `danger` | **on** | layers of snow and drift, danger level 1 to 4 for every warning region and winter day, main problem and its place, a line in the season report at level 4. For display: nothing in the game reads the level |
| `level` | **on**, needs `danger` | the level comes from forests of trees that read 30 days of weather and the regions around, in place of the ordered law. Same level as the bulletins on 62.5 against 58.6 % of 2,975 region days never used before (section 1a; sections 37 and 38 of the research) |
| `events` | **on**, needs `danger` | avalanches by unit and day that a cadastre would record, drawn by a law that passed its test on the register of South Tyrol under an amended protocol and on the register of Norway (sections 29 to 33 of the research). For information: they close and damage nothing (section 4a) |
| `release` | **off**, needs `danger` | the release law draws avalanches and closes transport links in place of the snow rule. Off: three laws failed. The last one orders days and lines better than snowfall on roads of Norway and of British Columbia, but failed one criterion in each: the number of closures by valley, and the spread of the winters (sections 36 and 38 of the research) |
| `damage` | **on**, needs `events` | the days on which avalanches can damage works come from a law of the snow model, November to April, in place of the snowfall rule of `hazards.toml`. On Norwegian roads never used before it finds 37.0 % of the damages, the snowfall rule 27.8 % with as many alarms (section 5; section 36 of the research) |

Every text and view of a level has to say that it is simulated and not an official bulletin (`avalanche_disclaimer`). Research, sources and tests: `docs/research/avalanche.md`.

| Path | Content |
|---|---|
| `sim/upstream-sim/src/avalanche/mod.rs` | Cells, weather on slopes, drift, regions, `Avalanches::run`, snapshot |
| `avalanche/column.rs`, `sun.rs`, `fast.rs` | Snow of one slope and its stability; sun on slopes; exponential and logarithm with the same bits everywhere |
| `avalanche/danger.rs`, `problem.rs` | Features and the fitted law of the danger level; main problem, its place and the weather behind it |
| `avalanche/level.rs` | Danger level from forests (switch `level`) |
| `avalanche/release.rs` | Release law, clusters, events on transport links |
| `avalanche/events.rs` | Avalanches by unit and day: law with trees, clusters, draws (switch `events`); days with damages by a second law (switch `damage`) |
| `avalanche/terrain.rs`, `sim/upstream-cli/src/avalanche_cmd.rs` | Offline: tables of a package from rasters |
| `pipeline/avalanche_tables.py` | Offline: brings terrain, units, warning regions and mapped paths onto one grid |
| `sim/upstream-godot/src/avalanche_game.rs` | Switches, tables, weather of the season, start of a loaded game, `SeasonReport::avalanches` |
| `sim/upstream-godot/src/avalanche_view_api.rs` | Read-only accessors for the views (section 5) |
| `regions/common/avalanche.toml`, `regions/austria/avalanche.toml` | Physics and terrain rules; switch, wind factors, sources, fitted law |
| `regions/austria/avalanche_display.toml` | width of the display "2 to 3" |
| `regions/austria/avalanche_events.json`, `avalanche_works.json`, `avalanche_level.json` | laws of the events, of the damages and of the level, the output of `pipeline/avalanche_forest.py`, `avalanche_roads.py` and `avalanche_level.py` as they were tested; a test compares them with the frozen files of the research |
| `regions/austria/avalanche_centres.json` | centres of the warning regions, km in EPSG:3035 |
| `sim/upstream-godot/examples/avalanche_hindcast.rs` | Cost, comparison with the prototype and with recorded danger levels |
| `sim/upstream-godot/examples/avalanche_campaign.rs` | Cost and danger levels of a campaign to 2100; how a loaded game comes back to them |

## 0. What the game should use for what

**Law of the events (switch `events`), 2026-12-27.** On the register of South Tyrol, 19 winters never seen, it ranks days (area 0.898 against 0.817) and winters (0.913 against 0.817) better than snowfall, and again on the register of Norway, 33 winters (0.866 against 0.805; 0.664 against 0.612). The rest of this section speaks of the older release law and of the danger level.

**Law of the damages (switch `damage`) and level from forests (switch `level`), 2026-12-28.** Both passed on data never used before (sections 36 and 38 of the research). The table below is older and speaks of the ordered law of the level.

**State of 2026-12-26.** Plain snowfall ranks the winters and dates the closures at least as well as this model. What the layers add is the order of the days in the danger level.

| Task | Record | Snowfall | This model | Better |
|---|---|---|---|---|
| Rank of winters, 75 Swiss winters, fatal avalanches onto buildings and roads | rank correlation | **0.44** (three-day sum) | 0.41 (snowfall part of the release law; layers not tested here) | none |
| the same, 20 winters, avalanches with damage | rank correlation | 0.61 | 0.62 (the same part) | none |
| the same, Davos, 21 winters; weak record | rank correlation | **0.30** | 0.12 and -0.17 (with layers, station snow and reanalysis) | snowfall |
| Dates of closures, Arlberg railway | found of 8; false alarms in six winters | 4; **1** (95 mm in three days) | 4; 3 to 4 at the same frequency | snowfall |
| Danger level, Tyrol, development winters, by region | same level | 48.5 % (three-day sum), 53.3 % (release bands and season) | **57.0 %** | layers |
| Danger level, Tyrol, four winters **never seen**, one value a day | same level | 56.1 % and **59.2 %** | 58.0 % | none |
| the same | rank correlation | 0.49 and 0.50 | **0.55** | layers |
| the same, level 4 (16 days) | found; false alarms | 50 %; 84 to 85 % | 38 %; 85 % | too few days |

The rows on the danger level belong to the law of 2026-12-25-53 to -57. **Since 2026-12-25-58** the law has one feature more (the depth of the snow before the last snowfall) and limits from newer winters. Against the bulletins of all states from November 2021 to December 2023, most of them never fitted, it has the same level on 55.9 % of the region days, before 52.4 % (section 20 of the research). **The law now in the region table** (section 22) knows the snowfall of each of the last three days and has a law of its own for level 4: 56.2 %. It was not compared with the snowfall rules again.

The gain from 48 to 57 % is thus against the simplest rule and in winters that were used to develop the model. Against the better snowfall rule it is 3.7 points there, and it was gone in the winters never seen.

**Use** (sections 18, 36 and 38 of the research):

| Part of the game | Use | Reason |
|---|---|---|
| When a link closes in winter | the snow rule of the transport model, 95 mm in three days | same dates found, fewer false alarms, no layers needed, works in previews |
| Which links lie under avalanche paths | `link_release.csv`, as information for the views (`avalanche_links`) | the snow rule of the transport model stays as it is on all links with the mark `avalanche`; no closure depends on the paths |
| Danger level on the map | this model, for display only, named as simulated | it orders the days better and can name a cause (new snow, drift, weak layer, wet snow). It must not be presented as more accurate than snowfall, and level 4 not as a warning to rely on |
| Release law and its closures | off | gate of the great winters not met, no better than snowfall on independent records. The law of the events found 32 of 50 closures of a Swiss road against 28 by snowfall, but with 19 against 18 false alarms: failed. The laws of 2026-12-28 failed as well, each by one criterion |
| Avalanches by unit and day | the law of the events, for information only | passed on South Tyrol; the size of great winters is too low (section 4a) |
| Damages of the game | the law of the damages, November to April; the snowfall rule of `hazards.toml` in the other months | passed on Norwegian roads (section 36 of the research) |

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
- **Danger level without the forests** (section 1a): 21 features of a region, weighted with the release terrain, in an ordered logistic law with levels 1 to 4 (4 stands for 4 and 5),
  November to April. Level 4 has weights and a limit of its own on the same features (`[region.extreme]`); when they reach it, the level is 4 whatever the first law says.

One change against the prototype: water that freezes in the pack fills the pores, so the layer keeps its thickness and becomes denser. In the prototype the layer
grew instead. Snow that the wind takes keeps its account: what is too little for a layer (0.2 mm) counts as sublimated.

## 1a. The level from forests

`level.rs` reads `avalanche_level.json`: three forests of 100 small trees give the chance of level 2, 3 and 4 or more, and the level is the highest whose chance reaches 0.65, 0.45 and 0.35. They read 27 quantities of the region (snowfall over 1 to 30 days, depth, wetness, stability, season), four of them averaged over the regions around (normal weights, 50 km), and the warning service whose practice the level follows. Fitted to the bulletins of Tyrol, South Tyrol and Norway, all with open licences.

The law needs 30 days of weather, like the events. **A save from before 2026-12-28**, and a game that starts in winter without its autumn, keeps the ordered law of `[region]` until the next summer has passed; `Avalanches::levels_ready` says which one is used. The snowfall of the regions is in a save (`past`, empty in an older one).

The levels agree with the frozen script on all 7,280 region days from 1 November to 22 December 2026 (`avalanche_hindcast --forests on`).

## 2. Beside the snow store

The model reads the weather only. The basin, the snow store and the discharge do not depend on it. The weather of a season is kept and the model runs at the end of the
season in one piece, because then the threads meet only every 16 days. The result has the same bits with any number of threads. **Previews and trial runs leave it out**: their copies of the basin have no layers of snow and show no danger level.

**Save.** The layers are in the group `optional` of the game's snapshot (`snapshot.rs`); the levels of the last season and what is behind them are in its report. With `danger` off, a save has the same bytes as before the model.

**A save made without the model** (before 2026-12-25, or from a package without tables) loads and gets the model. `Game::catch_up_avalanches` brings the snow to the day before the next season by the first rule that applies:

1. The weather since the last 31 August is known: the winter so far is played, and the slopes are those of a game that always had the model. This holds in the years of the weather record. Changes of the weather by the player's land use are left out.
2. It is not known, because a save keeps only the last two days of generated weather: every slope starts with the **snow store of its unit** (water equivalent of the basin's snow store) as a plain pack of three layers, the lowest half faceted (`SETTLED` in `column.rs`, estimates).
   The store is that of the mean height of the unit, so high slopes start with too little snow and low ones with too much. The snow remembers nothing else of the winter so far.

What the player sees in such a save: no levels for the season played before it was made, because its report does not hold them. From the next season on there are levels, after rule 2 with these errors against a game that always had the model (winters 1976 to 2000, all regions):

| Saved before | Week 1 | Week 2 | Week 4 | Week 8 |
|---|---|---|---|---|
| 1 December: same level; mean error | 47 %; -0.7 | 61 %; -0.4 | 83 %; -0.1 | 90 %; 0.0 |
| 1 March | 61 %; -0.3 | 69 %; -0.1 | 79 %; 0.0 | 82 %; -0.1 |

So the danger is **too low in the first two to three weeks**. From the next autumn on the start does not matter, because the slopes are bare on 31 August.

A save made with the model loads with the switch off and loses the layers.

**A package without the folder `avalanche/`** plays without the part and says so once at the start (`avalanche_note`), as does a package with tables that cannot be read.

## 3. Tables of a package

The country build writes them after the transport links when `danger` is on and the raw folders exist. Into an existing package:

```
curl -fsS -o data/raw/eaws-regions/names-de.json https://gitlab.com/eaws/eaws-regions/-/raw/master/public/micro-regions_names/de.json
uv run --project pipeline python -I pipeline/build_country.py regions/austria/country.toml --steps avalanche
```

`--avalanche eaws-wlv` builds them with the switch off. The flood record of the package stays valid.

| File | Content |
|---|---|
| `cells.csv` | unit, band, height, wind factor of the crest, release terrain by aspect |
| `regions.csv`, `region_cells.csv` | warning regions (EAWS micro regions, 140 with release terrain) and their release terrain by cell |
| `region_names.csv` | German names of the regions; without the raw file the game shows the codes |
| `region_lines.json` | outlines of the regions for the map, every line once with the codes of the regions beside it, in display-grid cells, simplified to a quarter of a cell (`pipeline/avalanche_region_lines.py`; Austria 174 KB, a raster of the display grid would have 245 KB). A package without it shows no outlines |
| `release_units.csv` | warning region group of the unit and the Gumbel law of its largest snowfall sums of 15 and 30 days (`upstream-cli avalanche extremes`, from the weather record of the package) |
| `event_units.csv` | the same group, and the Gumbel laws of 3, 15 and 30 days without the first winter of the record, which it holds only in part (same command); only for `events` |
| `link_release.csv` | share of the release terrain of a unit from which avalanches reach a link (`upstream-cli avalanche links`) |
| `wind_rose.csv` | share of the snow transport by the direction the wind comes from |
| `paths.csv`, `path_cells.csv` | mapped avalanche paths of the control service and the release terrain inside each, by cell and aspect. Not read by the game |

The two release tables need the transport step before: it writes `data/processed/<country>/transport/inputs/link_points.csv`, which is an intermediate file and not in the package. Without it the model gives danger levels only, and `avalanche_links` is empty.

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

**Into the transport model** (`actions/transport.rs`), only with `release` on: each closure of `SeasonDanger::closures` becomes a `LinkTrigger { day, link, cause: Avalanche, days: None }`; `None` lets the transport model draw the duration from its recorded list. Three conditions:

1. Links without the mark `avalanche` stay open: five of the 23 links under paths are protected motorways.
2. The closures replace the snow rule on **all** links, because the record does not support two causes and no dated closure lies on a link without paths (`docs/research/transport.md`, section 13).
3. Without the release tables, in previews and with `release` off, the snow rule stays.

## 4a. Avalanches for information

`Events::step` takes the same cells and returns the units with an avalanche on the day, November to April. These avalanches decide nothing in the game; the days with damages of section 5 come from a second law on the same features.

1. **Rate** of a unit with more than 2 km2 of release terrain and a warning region: geometric mean of a log-linear law (26 features) and of 80 small trees (34 features), both read from `avalanche_events.json`. The features are the means of the snow model, snowfall over 1 to 30 days, its local return periods over 3, 15 and
   30 days (`event_units.csv`) and their means over the country. The rate means days with an avalanche that the Austrian cadastre would have recorded, at its mean completeness since 1961: 30 a winter in the country.
2. **Clusters** as in section 4. **Draw:** at most one a day and unit.
3. **Start:** the law needs 30 days of weather. A game that starts in winter replays the autumn when its weather is known; otherwise, and in a save from before the law, there are no avalanches until the next summer has passed (`SeasonDanger::events` is `None`).

The rates agree with the frozen script: within 1 % on 99.6 % of 4.8 million unit days, 0.06 % in the sum; the rest are flips at a limit of a tree. A package needs `event_units.csv` (`upstream-cli avalanche extremes`); without it there are none, and everything else runs as before.

**What may be said:** the order of days, places and winters is better than by snowfall. The median of great winters is too low (0.19 to 0.47 of the record in six of the seven greatest in South Tyrol, 0.33 to 1.26 in Norway). Most of this is no fault of the form: a right law has it too, because a winter is called great for its large record (section 32 of the research). The draws hold great winters of the right number and size over decades; the law cannot tell well which winter they fall on. They are not a forecast and not the avalanches that happened.

## 5. Accessors for the views

`UpstreamActions` in Godot, read-only, all about the last season played (`avalanche_view_api.rs`):

| Function | Gives |
|---|---|
| `avalanche_on()`, `avalanche_note()`, `avalanche_disclaimer()` | whether the model runs; why not, as text; the sentence every view must show |
| `avalanche_level_names()` | names of the levels 1 to 4 |
| `avalanche_regions()` | list of regions: `id`, `name`, `units`, `share` of the release terrain by unit |
| `avalanche_unit_regions()` | region of every unit that holds most of its release terrain, -1 without any: a map by units. **An approximation for drawing**: 359 of 475 units touch more than one region, 70 % of the release terrain lies in the region of its unit, and 9 regions own no unit, so such a map never shows them. The level itself does not use it |
| `avalanche_region_lines()` | outlines of the regions: `a` and `b` (regions beside the line, -1 for none), `outer`, `points` in display-grid cells |
| `avalanche_region_areas(width, height, scale)` | the same regions as areas on the display grid: `texels` (region plus one, 0 outside) and `middles` (a point inside every region) |
| `avalanche_season()` | `year`, `season`, `start`, `days`, `short_history` (section 2, rule 2: the levels of the first weeks are too low), `highest` level and `level_days` (days at levels 1 to 4) by region |
| `avalanche_levels(day)`, `avalanche_region_levels(region)` | levels of all regions on a day; of a region on all days |
| `avalanche_between(day)` | 1 for the regions shown as "2 to 3" on a day, else 0; empty in a loaded game until the next season |
| `avalanche_why(region, day)` | level, main problem with its text, elevation band and aspect where it is largest, snowfall of one and three days, drifted snow, rain, air temperature, wind, depth and wetness of the snow: the inputs for the page Why |
| `avalanche_events()` | `on`, and one entry for every simulated avalanche of the season: `days` (from 0) and `units`. Information only |
| `avalanche_links()` | transport links under avalanche paths with the release terrain above them. Information only |

`season` counts from winter (0) to autumn (3). Texts come in English and pass the translation like all others. The message of the season report has the kind `avalanche`.

### Figures the views may quote

The only place to quote from; a change of the law or of the weather changes this table. Model: the law of the switch `level` (validation of 2026-12-28), on the winters **2021/22 to 2025/26**, 91,502 region days, November to April; every winter was judged by a law fitted without it. Bulletins: the highest level of the warning services by region and day. Level 4 stands for 4 and 5.

| Figure | Model | Bulletins |
|---|---|---|
| Region days with the same level | 62.4 % | |
| Region days at most one level apart | 99.0 % | |
| Region days at level 3 or 4 | 23.2 % | 20.4 % |
| Region days at level 4 | 2.0 % | 1.9 % |
| Region days at level 4, Lower Austria | 2.1 % | 0.5 % |
| Days at level 4 that the model finds, and all of the bulletins | 1,071 | 1,760 |
| Days at level 4 of the model on which the bulletin is lower | 41 % | |
| Days shown as 2 to 3, and level 2; level 3; another level in the bulletins on them | 18.4 % | 61.6 %; 28.7 %; 9.7 % |
| Bulletin inside the shown range; same as the single level | 69.1 %; 62.4 % | |
| November and December 2026, never used before: region days with the same level | 62.5 % | |
| November and December 2026: region days at level 3 or 4 | 37.8 % | 33.3 % |
| November and December 2026: region days at level 4 | 3.1 % | 3.6 % |
| November and December 2026: days at level 4 that the model finds, and all of the bulletins | 27 | 106 |
| Norway, six winters never used before: region days with the same level | 61.8 % | |
| Avalanches in South Tyrol, never used before: winters compared; greatest winters with less than half of the recorded number | 19 | 6 of 7 |
| Avalanches in Norway, never used before: winters compared; greatest winters with less than half of the recorded number | 33 | 2 of 7 |

`frontend/scripts/danger_window_checks.gd` reads this table, so its columns and the names of its rows stay as they are. The same level by winter, 2021/22 to 2025/26: 59.6, 63.5, 64.9, 64.1 and 59.0 %; by state from 60.5 % (Lower Austria) to 64.7 % (Vorarlberg). The figures of the ordered law, which was the level of the game until 2026-12-28 (56.2 % on November 2021 to December 2023, 54.9 % on January to April 2024, 57.8 and 58.2 % on the two winters after), are in the history of this file and in sections 24 to 27 of the research.

**Level 4 is not found reliably.** On the unseen days of 2026 the forests found 27 of 106 days at level 4 and showed 64 wrong ones; the ordered law found 79 and showed 178 wrong ones. No view may present level 4 as a warning to rely on.

Conditions: always with "simulated, no official bulletin"; as figures of these winters, not as a quality in general, because they were also used to find the faults of the law; the ratings by region themselves must not be shown (licence). The former figures 3.6 %, 70 %, 51 % and 105 regions belong to the law before and are out of date.

**Display "2 to 3"** (section 27 of the research, validation 2026-12-27-08). A region day at level 2 or 3 whose chance of level 3 or more lies within 0.150427 of its limit of 0.45 is shown as "2 to 3" (`band_level_3`; with the ordered law: whose score lies within 0.495516 of the limit between them, `band_2_3`; both in `regions/austria/avalanche_display.toml`, a file of its own so that the tables of a package stay valid) is shown as "2 to 3". Both widths mark 22 % of the region days of Tyrol, 2021/22 to 2024/25; no rating entered them. The display with the forests had no test of its own on unseen days; the table above has its figures from winters left out of the fit.
With the ordered law, in its one test, winter 2025/26, all states, it met all six criteria fixed before: 16.3 % of the region days marked, 43 % of the days on which the model is too high among them, the bulletin at 2 or 3 on 86 % of them, and inside the shown range on 64.4 % of all region days against 58.2 % with the single level.
A view that shows the mark has to say that the bulletins had 2 more often than 3 on such days, and that days without it can be wrong as well: more than half of the errors between 2 and 3 are not marked. It is weaker in Upper and Lower Austria (69 and 52 % at 2 or 3, on 137 marked days). The level stays one number everywhere else, and nothing in the game reads the marks.
The marks are **not in a save**, so saves keep their bytes: a game loaded after a winter shows single levels until the next season, and the panel says so.

**Main problem** (`problem.rs`, limits in `[snow.problem]`), for levels from 2, the first that applies: wet snow (1 % liquid water in the mean), new snow (20 mm in three days and more than eight times the drifted snow), wind slab (0.05 mm of drifted snow in three days), new snow (10 mm), old snow. It is a rule of its own beside the level and
**has modest skill**: against the bulletins of Tyrol of 2020/21 and December 2021 the named problem is among those of the bulletin on 69 % of the region days (always "wind slab": 83 %) and equal to the first on 48 %. The aspect is one of those listed on 90 % of the days; with the same aspects in a random order it would be 87 %.
Views should show it as "main problem in the simulation", not as advice.

### Damages with the switch `damage`

November to April, an avalanche can damage the works of a unit with release terrain (more than 2 km2) on a day whose rate by the law of `avalanche_works.json` reaches 0.004459 (`[works]` in `regions/austria/avalanche.toml`), and then not for two days. The law has the form of the events, fitted to avalanches that damaged Norwegian roads before July 2018 and to the registers of Austria and South Tyrol. The limit gives as many such days in Austria from 1961/62 to 2022/23 as the rule of `hazards.toml` (25,562): fewer in November and December, more from January to March, and in 422 instead of 295 units. The chance of a damage, its size and its repair are those of `hazards.toml`.

The avalanches of the season enter its hazards at its end, in place of those of the rule. In May to October, while the law has no whole autumn (a save from before the switch `events`), in previews and in trial runs the rule of `hazards.toml` stays, so a preview and the season can differ. Tests: sections 35 and 36 of the research; the older trigger by the danger level (sections 21 and 23) failed and is gone.

### The level in autumn, for a rule that closes lines

There are levels from November to April only: in September, October and May the level is 0, "no level", not "low". Weather of 1993/94 to 2022/23, snowfall by the unit's mean temperature, units of at least 1,200 m with release terrain:

| | Share in autumn |
|---|---|
| Unit days with 95 mm of snowfall in three days | 26 % (September 29, October 97, November 547 of 2,630) |
| the same, and level 4 in the region of the unit | 17 % |
| Region days at level 4, without a limit on the snowfall | 5.4 % (November) |

- **As a second condition beside 95 mm the level helps little.** On such days it is nearly always high: 4 on 71 % and 3 on 28 % of them in November, 4 on 96 % from December to April. It removes September and October, where it does not exist, and a quarter of November.
- **In place of the snowfall it should do better in autumn.** The level reads the depth of the snow before the storm (November median 0.2 m, February 1.1 m), and the same snowfall counts for less on thin snow. In December to April it is also at 4 without 95 mm, by drift and old weak layers, so its share in autumn is smaller. It is at 4 on many more days than the rule fires, so a closure needs a chance or another condition.
- **Weak evidence for November.** The law was fitted on Tyrol, with 2,000 rated region days in November against 32,000 to 50,000 in each other month. On those the model gives level 4 on 2.8 % and the bulletins on 3.4 %; most of these days were used for the fit. None of this was tested against closed lines.

## 6. Tests

The blind test on January to April 2024 was made once, on 2026-12-26 (`pipeline/avalanche_blind.py` of commit 916d4796, section 24 of the research). The refit on Tyrol and its one test on the winter 2024/25 followed on 2026-12-27 (`pipeline/avalanche_blind.py`, steps `weather`, `fit` and `test`, section 25); the frozen laws are in `docs/research/avalanche-2025/`. The display "2 to 3" was tested once on the winter 2025/26 (`pipeline/avalanche_band.py`, section 27, frozen in `docs/research/avalanche-2026/`).

Water is conserved with drift through a winter; layers never go negative; strength and its loss with water against Jamieson and Johnston (2001) and
Yamanoi and Endo (2002); radiation against example 8 of FAO-56; a season in one call and in single days, and a restored model, give the same bits; the
basin is identical with and without the model. Release: the return period of a Gumbel law, mean and variance of the gamma draws, frequency and clustering of closures, a restored release draws the same, reach of a slope by hand.

## 7. Limits

The entries on the danger level against bulletins up to 2025/26 speak of the ordered law, the level of the game until 2026-12-28; the figures of the forests are in section 5.

- The level is a simulation and must be named so; it is not a bulletin.
- **To 2100** the level falls (days at level 3 and 4 from 60 to 35 per region and winter between 1991 to 2020 and 2081 to 2100), dry problems halve and wet snow moves into the winter. The direction agrees with studies of the Alps. Below 2,000 m the model keeps its wet-snow days, where a Swiss study expects 15 to 20 % fewer, and the rise higher up is too strong
  (sections 19 and 20 of the research). The law was fitted on 1994 to 2020.
- Regions that share a unit and height band share its snow, so neighbours differ less than in a bulletin (section 20).
- The main problem and its aspect have modest skill (section 5).
- On four winters of bulletins never seen before, the layers did not agree more often than plain snowfall; they order the days better.
- Levels 4 and 5 are one level. Against the bulletins of 2021 to 2023 level 4 is found on 71 % of its region days, with 43 % false alarms. It is too frequent (3.1 against 2.5 % of the region days), most of all in **Lower and Upper Austria** (5.7 against 2.1 %): the drift there is far larger than where the law was fitted, and the law does not know what snowfall a region is used to. A correction failed two tests and was dropped for good (sections 22 and 24). In the winter 2024/25 level 4 was not too frequent there in a way that could be judged: 0.4 to 0.5 % of the region days, none in the bulletins.
- **Blind test, January to April 2024:** 55 % of the region days have the same level, as many as with the law before; level 4 is found on 30 % of its few days. Level 3 is too frequent there, 25 against 15 % of the region days.
- **Test on the winter 2024/25** (validation 2026-12-27-01): the same level on 58 % of 18,108 region days, 41 of 87 days at level 4 found with 59 % false alarms, level 3 or 4 on 21 % of the region days against 11 % in the bulletins. A refit on Tyrol with three more winters failed there in both steps, the limits and weights of levels 1 to 3 and the law of level 4 with the snowfall of the next day (section 25 of the research). The law is unchanged, and the excess of level 3 is a known limit. Its main cause is new snow of 5 to 20 mm in three days, which raises the level from 2 to 3 far more often than the bulletins do, in every state; elevation bands, weather nodes and the border are not the cause (section 26 of the research, with three proposals). A law in which small snowfalls count less and dry days have terms of their own gained nothing in Tyrol and was given up; the snowfall agrees with the stations on the false days (section 27).
- **Winter 2025/26** (validation 2026-12-27-08), 18,890 region days, never used before: the same level on 58 %, level 3 or 4 on 23.7 against 25.0 %, so no excess in that winter, although the errors behind it are the same. **Level 4 was too rare**, 1.5 against 2.8 %, 158 of 529 days found with 45 % false alarms: in the storms of 17 to 25 February 2026 the bulletins stayed at level 4 for days on which the model had already left it.
- On the first day on which the bulletin leaves level 4, 18 % of the regions stay at it. In Tyrol 60 % of the days at level 4 are found.
- The law follows the present practice of the services. The bulletins of the 1990s gave the levels 3 and 4 more often, so in winters before about 2006 the level is lower than the bulletin was.
- Growth of facets and hoar, lee length, loss in the drift and lapse rates are estimates.
- The release law gives 2 of 7 held-out great winters within a factor of 2 (5 were required): winters without a long accumulation of snow come out 3 to 6 times too small.
- A last refit of the release law without layers is frozen and waits for the event cadastre of the canton of Bern (`pipeline/avalanche_bern.py`, section 18 of the research); its server did not answer again on 2026-12-27. It is not in the region table.
- On a Swiss record with measured snow the law is no better than the three-day sum of new snow, and it misses short storms on little old snow (1953/54, 1983/84). Before 1961 the weather of the game is reanalysis and too weak in storms (section 17 of the research).
- **South Tyrol, December 2018 to April 2026** (section 31 of the research), 35,081 region days, never used before: the present law has the same level on 50.5 %, level 3 or 4 on 16.1 against 29.4 % and finds 15.9 % of the days at level 4. The law does not carry over to the drier side of the main ridge. A law with trees that gained 8 points in Tyrol did worse there (47.4 %) and was dropped.
- The frequency of closures is set on one line, the Arlberg railway. Their dates are no better than with a limit on snowfall.
- No size, forest or single defence works; tracks from the terrain reach 2.7 times the terrain of the mapped paths. A trigger from the release rate, with as many triggers, finds more of all avalanches in Austria and Norway but fewer of those that damaged buildings and railways in Norway (15 against 20 % of 99; section 33 of the research), so it was not built. The law of the damages was tested on roads only; on the 78 days with damaged buildings and railways, all of them seen before, it was no better than the snowfall rule (16.7 against 20.5 %).

## 8. Cost

**With the forests of the level and the law of the damages**, 2026-12-28, model alone at load 30, winter season on one thread, two runs each: 0.72 s, without the forests 0.61 s, without forests and events 0.51 s. That is about a sixth more than before on the same machine at the same load; with 3 threads on a quieter machine about 0.03 s more than the 0.19 s below, so **the budget of 0.2 s is slightly exceeded**. It was not measured on a quiet machine.

**With the events**, 2026-12-27, model alone, winter season with 3 threads at load 15, three runs: 0.189 s against 0.146 s without them. The budget of 0.2 s is kept with little to spare; under more load it is exceeded.

**On the way of the game**, 2026-12-26, without the events, with the memory of the snow depth, the snowfall of each day and the law of level 4: a winter season (December to February) takes **0.15 to 0.24 s, mean 0.19 s**: the winters 2023/24 and 2024/25 in six runs with **3 threads** at load 10 to 12 on 16 cores. That covers all that the game does with the model at the end of the season, levels and reasons included. The budget of 0.2 s is kept in the mean and exceeded in two of the six. March to May takes 0.13 to 0.19 s, autumn 0.07 to 0.15 s, summer 0.02 to 0.04 s.
The model alone over ten winters: 0.19 s with 3 threads, 0.47 s with one.

Before these additions, model alone with 8 threads: 0.11 to 0.13 s at load 13 to 19, 0.22 s at load 32 (once 0.42 s); 0.43 s of one core. So the additions cost hardly anything, at most a tenth (0.47 against 0.43 s, measured on different days). A passive campaign to 2100 takes 2.9 % longer (3,064 against 2,978 s, both at load 30 to 45, before the additions).
A save after the winter 2023/24 has 21.6 MB, without the model 20.2 MB; after the spring 20.1 against 19.6 MB. The three depths for each region are lost in that. With the release 0.1 MB more.
