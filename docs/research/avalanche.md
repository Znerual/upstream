# Avalanches from a layered snowpack and wind drift: research, data, design and prototype

State: phase 0 (sections 1 to 10), phase 0b (sections 11 and 12) and the Rust core of phase 1 (section 13) finished 2026-12-25; phase 2 (sections 14 and 15): release and reach built, the test of the great winters **failed again**. Section 1 was committed before any
model result was compared with a record (commit e080d1f), section 11 before the comparisons of phase 0b (7132d73).

## Summary

- The game holds one snow number per unit, at its mean elevation, and an avalanche rule of 50 mm of snowfall in three days.
  It has no layers, no elevation bands for snow, no aspects, no wind direction and mountain winds that are far too weak (stations measure 1.1 to 8.9 times as much).
- A layered snowpack with wind drift, run on 5,276 slopes, matches the Tyrolean danger level on 57.0 % of the test days,
  against 48.5 % for three-day snowfall of the unit and 53.3 % for snowfall at the release bands with the season.
  In the other Austrian states, never used for fitting, it reaches 55.9 % against 44.4 % and 45.6 %.
- **It does not predict level 4 or recorded avalanches better than snowfall does.** Level 4: hit rate 0.61 against 0.60 at
  about the same false alarms. Avalanche events: no gain over snowfall with a ten-day memory.
- Wind drift adds 1.9 points of agreement. A wind direction taken from another year does as well as the true one, so
  the weather generator needs no direction for the danger level.
- Six layers and two steps a day score as well as ten layers and four steps, at 40 % of the cost: about 0.3 s of one core
  in a winter season of the 10 km map.
- The number of avalanches in the great winters is far too low (1998/99: 51 against 138 unit days). The release law
  needs regional clustering.
- **Phase 0b:** on four held-out winters of bulletins the layers do **not** agree more often than snowfall (58.0 against 59.2 %); only the
  rank correlation is better (0.55 against 0.50). Clustered draws and a better law are still too low for the great winters: 3 of 7 held-out winters
  within a factor of 2, 5 were required. **Failed**; the release law stays open for phase 2. The wind factor from terrain passed.
  Every constant is now checked in its paper or marked as an estimate (section 12).
- **Phase 2:** the snowfall of the game is not too low in the great winters since 1961, so the input is not their cause; in 1950/51 it is too weak (section 17). A release law with local return periods
  over 15 and 30 days brings 1998/99 into place when that winter is left out (155 against 138 unit days), but only 2 of 7 held-out great winters are within a factor
  of 2. **Failed**; the model stays off. On an independent Swiss record with measured snow the law is no better than the three-day sum of new snow (section 17). A last refit is frozen and waits for a record not seen before (section 18). Since 2026-12-25 the danger level is on by default for display and the release law off (section 19). Closures of the Arlberg railway come with the right frequency, which was set, but not on better dates than with the snow rule (section 15).

- **Danger level on winters never seen** (sections 24 to 26): the same level on 55 % (January to April 2024) and 58 % (2024/25) of the region days. Level 3 is too frequent, and a refit on Tyrol did not cure it.
  Snowfalls of 5 to 20 mm in three days raise the level too often in every state; elevation bands, weather nodes and the border are not the cause.
- **Display "2 to 3"** (section 27): a law in which small snowfalls count less gained nothing in Tyrol and was given up. Days whose score lies near the limit between 2 and 3 are shown as
  "2 to 3"; on the winter 2025/26, never seen before, this passed its test: the bulletin lies in the shown range on 64 instead of 58 % of the region days. There was no excess of level 3 in that winter (24 against 25 %), and level 4 was too rare (1.5 against 2.8 %).

## 1. Test protocol, fixed before the comparison

**Records**

| Record | Use | Period |
|---|---|---|
| Danger level of the Tyrolean bulletin, 12 regions, highest value of the day over elevation and time of day | fit and test | 1993/94 to 2017/18 (CAAML archive), 2018/19 on (Avalanche.report) |
| Highest danger level of the other Austrian services (Techel 2018, EnviDat) | test only, other regions | 2011/12 to 2014/15 |
| Avalanches of the event cadastre of the torrent and avalanche control service, day known, day of month not 1 (placeholder) | fit and test | winters 1961/62 on; 1950/51 and 1953/54 apart |
| Eight dated closures of the Arlberg railway (`transport.md`, section 10) | test only | 1999, 2012, 2018, 2019, 2021 |

**Split by winter (November to April)**

- Fit: 1993/94 to 1997/98 and 1999/2000 to 2010/11. Event cadastre also 1961/62 to 1992/93.
- Test: 1998/99 (Galtür) and 2011/12 to the end of the weather record. 1950/51 and 1953/54 are test winters of the
  event cadastre; their weather is scaled reanalysis.
- All parameters of the snowpack come from publications and are not fitted. Wind factors are fitted on station wind of
  the fit winters. Only the last step (features to danger level, features to release) is fitted to the records.

**Models compared, all with the same fitted last step** (ordinal logistic regression, same days and regions)

- B0: the rule of the game, 50 mm water equivalent of snowfall in three days (yes or no). Also 57 and 95 mm.
- B1: three-day snowfall of the unit alone.
- B2: snowfall of one and three days at the release bands and the season (sine and cosine of the date); no snowpack, no wind.
- M1: B2 and the layered snowpack without drift.
- M2: B2 and the layered snowpack with drift.

M2 is worth building only if it beats B2 on the test winters. M1 against M2 shows the worth of the wind.

**Measures.** Exact agreement, agreement within one level, mean of the recalls per level, rank correlation, hit rate and
false alarm ratio for "level 4 or 5", days per winter and level. For events: area under the ROC curve per unit and
day, and hit rate at an equal number of alarm days. For closures: alarm on a closure day or the day before; alarm days
per winter. The previous day's bulletin level is never an input.

**Not blind.** The eight closures, the number of cadastre events per winter and on the worst days, and the known
avalanche winters were seen before this protocol. No danger level statistics were computed before it.

**Deviations from the protocol.** (1) The CAAML archive has no files for the winters 2006/07 to 2009/10, so the fit has 13
winters instead of 17. (2) Two controls were added: B3 (B2 with a ten-day memory of snowfall and rain) and B2 with drift
only. (3) The protocol did not state how a score becomes a level: for every model the limits are set so that the level
frequencies in the fit winters are right. (4) A yes/no rule cannot fill four levels, so B0 is judged on level 4 only.
(5) The sensitivity runs of section 6 used the test winters; no parameter was changed after them.

## 2. State of the game

| Subject | What the game has | What avalanches need |
|---|---|---|
| Snow of the land | One water equivalent (mm) per unit, degree-day melt, at the mean elevation of units of about 108 km2 | Snow at the release elevations, by band and aspect |
| Snow physics | Optional single layer with cold content, liquid water and albedo (`snow.rs`), off for the country; glaciers have 50 m bands | Layers with density, temperature, liquid water, grain state |
| Wind | Daily mean speed at 2 m from ERA5-Land; no direction, no gusts, no hours. The direction on the map is invented for display | Ridge wind with a threshold and a transport rate |
| Temperature, radiation | Daily minimum and maximum, daily solar radiation, vapour pressure | Enough: the day is split by formula |
| Generated weather after 2023 | The same six variables, correlated between units | Enough for drift by speed (section 6) |
| Climate layer | Warming by month, wind about -1 % per K | Enough |
| Trigger | 50 mm of snowfall in three days on units of at least 1,200 m **mean** elevation; damage chance 0.5 %, repair EUR 0.4 million | Danger level, release, reach, exposed object |

## 3. Literature

"Read" means the named parts of the full text. "Search summary" means that only a summary was seen.

| Topic | Source | Read | Result used here |
|---|---|---|---|
| Danger level from a model | Perez-Guillen et al. 2022, NHESS 22, 2031 | sections 1 to 6.1 | Random forest on weather and SNOWPACK: accuracy 0.74 at stations; new and drifted snow lead the features |
| Natural avalanche days | Mayer et al. 2023, NHESS 23, 3445 | abstract, data, methods, first part of the results | F1 0.71 for the snowpack model, 0.65 for three-day snow, 0.75 for the mean of both. Four slopes of 38 degrees |
| Instability of a layer | Mayer et al. 2022, TC 16, 4593 | sections 4.1 and 4.2 in part | Six features, accuracy 88 % |
| Climate change | Mayer et al. 2024, TC 18, 5495 | abstract, introduction | Avalanche activity falls by under 10 % to 60 % by 2100; wet avalanches come earlier in winter |
| Meaning of the levels | Schweizer et al. 2020, TC 14, 737 | abstract, introduction | Level 4 means at least 10 avalanches per 100 km2; size hardly grows with the level |
| Consistency of bulletins | Techel et al. 2018, NHESS 18, 2697 | abstract, parts of the methods | Neighbouring regions agree on about 60 % of days across a border of services, 90 % within a service |
| Layered snowpack | Vionnet et al. 2012 (Crocus), GMD 5, 773 | sections 3.4 to 3.11 | Compaction, conductivity, water holding |
| Drift | Baron et al. 2024 (SnowPappus), GMD 17, 1297 | parts on threshold and results | A constant, well-chosen threshold wind does as well as one from grain shape |
| Drift and slides, few layers | Queno et al. 2024, TC 18, 3533 | abstract, introduction, run times | Drift adds 30 % to the run time at 25 m; the wind field costs more than the snow |
| Road closures | Schweizer, Mitterer and Stoffel 2008, ISSW Whistler | tables and discussion | Three-day snow finds 75 to 100 % of the avalanches that reached the road, with over 90 % false alarms |
| Runout by angle | Lied and Bakkehoi 1980; AvaFrame com2AB | search summary | Reach from the slope angle; Austrian calibration exists |
| Threshold wind, transport rate, shear strength, skier stress, wet snow | Li and Pomeroy 1997; Pomeroy 1991; Jamieson and Johnston 1998, 2001; Monti et al. 2016; Yamanoi and Endo 2002 | the equations and tables used (phase 0b) | See section 12. The rate of Tabler used in phase 0 was not found in a source and is replaced |
| Predictor of extreme avalanches | Schweizer et al. 2009, Cold Reg. Sci. Technol. 59, 234 | sections 3 to 5 | February 1999: three-day sums below 10 years, avalanches about 100 years; critical snowfall is 2 to 5 times more frequent than the avalanche |
| Winter 1998/99 | Bruendl et al. 2019, WSL Berichte 76 | p. 34 ff. | Sum of 30 days 5.5 to 7.5 m of new snow, 80 to 100 years |
| January 2019 in Austria | Control service, event documentation 2019 | section 2.3 | Three-day sums not remarkable, sum of the whole period extraordinary; the record is not complete |
| Share of active release areas | Hafner et al. 2024, ISSW | results | Grisons: 19 % in 1999, 16 % in 2018, 8 % in 2019 |
| Reach by angle in the Austrian Alps | Lied et al. 1995, in Oller et al. 2021, J. Glaciol. 67 | table 1 | alpha = 0.946 beta - 0.83 degrees, deviation 1.5 degrees, 80 paths |

SNOWPACK and Alpine3D (LGPL), RAMMS (commercial) are references only. No code was copied.

## 4. Data and licences

Every folder under `data/logs/avalanche/raw/` has a `SOURCE.txt`. **Decision of the owner, 2026-12-25:** the data marked as offline until confirmed may be used in
the package and the model now; the licences are settled at the end of the project. The verdicts below stay, and `CREDITS.md` lists them (rows 80 to 82, flags 27 and 28).
Excluded all the same: the ratings of the other services, which the open data page takes out of its licence.

| Source | Content | Licence | Verdict |
|---|---|---|---|
| Avalanche.report, Tyrol | Danger levels 1993 to 2006, 2010 to 2018 (CAAML), 2018 on (JSON); PDF from 1960 | CC BY 4.0, open data page read | May ship with attribution; used offline. `transport.md` says that no licence was found; that is out of date |
| Avalanche.report, ratings of other services | Danger levels in Europe from 2021 | Excluded from the CC BY licence | Offline only |
| EnviDat 53 (Techel 2018) | Highest level in the Alps, 2011/12 to 2014/15 | ODbL | Offline only |
| EAWS micro regions | Region polygons | CC0 | Ships (warning regions of the model) |
| Event cadastre of the control service | 8,752 avalanches, 5,219 dated; 4,241 after dropping the first day of a month, often a placeholder (451 on 1 February 1999) | "No conditions apply" on data.gv.at | Offline only until the owner confirms; probably ships |
| Avalanche catchments of the control service | 8,527 mapped paths, 3,564 km2, partly with the state of the works | the same | the same. **Best source for release and reach** |
| Hazard zone plans | 1,839 red and 3,668 yellow avalanche zones (77 and 93 km2) | the same | the same. `hazards.md` said that they are not open |
| Protection forest map (446 MB), protected forests | Not downloaded | Licence field empty | Blocked until clarified |
| GeoSphere stations | Wind, gusts, direction, snow depth; 25 mountain stations used | CC BY 4.0 | Ships |
| GeoSphere SNOWGRID-CL, INCA | Snow depth and water from 1961; hourly analysis with wind on 1 km from March 2011. Metadata seen only | CC BY 4.0 expected, to be checked per data set | Offline check of phase 1 |
| ERA5-Land hourly wind vectors | Already in the project, 1950 to 2023 | Copernicus licence, in use | Ships as derived values |
| Station archive of the warning service | CC BY 4.0, but only the last hours were found | CC BY 4.0 | No archive found |
| Snow sheds along roads and rail | The GIP lists bridges and tunnels; a type for sheds was not confirmed. OpenStreetMap has one (ODbL) | CC BY 4.0 / ODbL | Open |
| Copernicus DEM, 90 m | Slope and aspect | In use | Ships as derived values |

Records of the winters: 1950/51 431 avalanches, 1953/54 149, 1998/99 812, 2018/19 350 (cadastre, placeholders included).

## 5. Prototype

Scripts in `data/logs/avalanche/scripts/` (not versioned): `prep.py`, `wind.py`, `snowpack.py`, `levels.py`, `evaluate.py`,
`exposure.py`.

**Terrain.** Cells of 28 to 55 degrees above 1,000 m from the 90 m model, in four bands (1,000, 1,500, 2,000, 2,500 m and
above) and four aspects: 12,270 km2, 1,319 unit bands, 5,276 slopes.

**Weather.** The daily weather of the game, 0.55 K per 100 m, the snow correction of the package, four steps a day.

**Wind.** ERA5-Land in blocks of six hours, multiplied by 2.5 at 1,250 m and 0.3 more per 100 m. At 24 stations the
measured winter wind is 1.1 to 8.9 times ERA5-Land; the rank correlation of daily means is -0.20 to 0.71 (median about
0.4), and the direction is within 45 degrees on 2 to 79 % of windy days. The factor describes ridges, not valleys.

**Snowpack.** Up to ten layers with water equivalent, density, temperature, liquid water, a grain number from 0 (new or
rounded) to 1 (faceted), buried surface hoar and age. Surface energy balance, implicit heat conduction, percolation and
refreezing, compaction of Crocus. Faceting above 5 K/m and hoar growth are simplifications of this project.

**Drift.** Above the threshold wind, snow leaves the slopes that face the wind, as long as it is dry and loose, and settles
on the lee slopes over 150 m; 15 % is lost to sublimation.

**Stability.** Shear strength over shear stress for every layer boundary at 38 degrees, natural and with a skier.

Snow depth against 22 stations (December to April, 1994 to 2011, nothing fitted): correlation 0.63 to 0.94. High stations
are close (Obergurgl 79 against 68 cm, Rudolfshuette 160 against 173); valley and southern stations are too deep (St. Anton 90
against 44, Kanzelhoehe 106 against 34).

## 6. Results on the test winters

**Danger level, Tyrol, 12 regions, 22,340 region days** (1998/99 and 2011/12 to 2022/23):

| Model | Same level | Within one | Mean recall | Rank correlation | Level 4+: hit rate | Level 4+: false alarms |
|---|---|---|---|---|---|---|
| Always level 2 | 0.470 | | | | 0 | |
| Rule of the game, 50 mm, as a warning of level 4 | | | | | 0.51 | 0.52 |
| B1 snowfall of the unit, 3 days | 0.485 | 0.948 | 0.470 | 0.492 | 0.60 | 0.56 |
| B2 snowfall at the bands, season | 0.533 | 0.963 | 0.462 | 0.505 | 0.60 | 0.57 |
| B3 with ten-day memory and rain | 0.534 | 0.967 | 0.482 | 0.534 | 0.63 | 0.60 |
| M1 layers | 0.551 | 0.976 | 0.485 | 0.541 | 0.59 | 0.54 |
| **M2 layers and drift** | **0.570** | **0.978** | **0.500** | **0.576** | 0.61 | 0.55 |

Gain of M2 in agreement, with 95 % ranges from resampling the winters: 3.9 points over B2 (1.7 to 5.3), 3.6 over B3 (1.1 to
6.1), 1.9 over M1 (0.7 to 3.3).

**Other Austrian services, 2011/12 to 2014/15, 15,467 region days:** same level 0.444 (B1), 0.456 (B2), 0.498 (B3), 0.524 (M1),
0.559 (M2). Level 4+: M2 hits 0.60 with 0.70 false alarms, B1 0.58 with 0.73.

**Days per region and winter** (143 bulletin days a winter):

| Level | 1 | 2 | 3 | 4 and 5 |
|---|---|---|---|---|
| Bulletin | 11.6 | 67.3 | 57.6 | 6.7 |
| B1 | 21.4 | 43.4 | 69.2 | 9.3 |
| M2 | 9.5 | 56.9 | 67.7 | 9.1 |

The bulletin itself gave level 3 less often in the test winters than in the fit winters, which every model misses. The model
puts only 312 of the 1,802 days of level 1 at level 1. In 2019/20 M2 agrees on 45 % of days, less than always choosing the most frequent
level (57 %).

**Dated cases.** Silvretta, 16 to 26 February 1999: bulletin 3, 3, 4, 4, then 5; M2 3, 3, then 4 until 25 February, then 3. The model
has no level 5, because the record has too few such days. Snowfall alone gives the same series. January 2019, Arlberg: every day
right except that level 5 is given as 4; again the same for snowfall.

**Recorded avalanches**, unit days from November to April (fit 1,388, test 510, winters 1950/51 and 1953/54 230):

| Model | Area under the curve, test | Hits on the 1 % most dangerous unit days, test | Same, 1951 and 1954 | Rank correlation of winter totals, fit / test |
|---|---|---|---|---|
| Rule of 50 mm | 0.857 | 0.45 | 0.54 | 0.55 / 0.79 |
| B1 | 0.920 | 0.47 | 0.57 | 0.59 / 0.59 |
| B2 | 0.945 | 0.54 | 0.64 | 0.59 / 0.71 |
| B3 | 0.957 | 0.59 | 0.58 | 0.64 / 0.67 |
| M1 | 0.961 | 0.56 | 0.54 | 0.78 / 0.69 |
| M2 | 0.960 | 0.56 | 0.56 | 0.77 / 0.70 |

**Negative result.** Layers and drift do not find recorded avalanches better than B3. All models fail on the size of the great
cycles: M2 expects 51, 27 and 37 unit days in 1998/99, 2011/12 and 2018/19; the cadastre has 138, 38 and 192. Damaging
avalanches come in clusters that independent draws per unit cannot give.

**Eight closures of the Arlberg railway** (release score of the five units; alarm on the first day of the closure or the day before):

| Alarm days per winter | 3-day snowfall | B3 | M2 | Alarm days without a closure, M2 |
|---|---|---|---|---|
| 2 | 2 of 8 | 5 | 4 | 46 % |
| 5 | 5 of 8 | 6 | **8** | 60 % |
| 10 | 7 of 8 | 7 | 8 | 75 % |

At five alarm days all three closures of 2011/12 are found, which the 95 mm rule missed. Eight events are few: two or three more hits
are not proof, and at two alarm days, which is the real frequency, M2 finds fewer than B3 (4 against 5).

**Sensitivity** (same level in Tyrol / other services; events, area under the curve; closures at five days):

| Variant | Tyrol | Other | Events | Closures | Relative cost |
|---|---|---|---|---|---|
| 10 layers, 4 steps | 0.570 | 0.559 | 0.960 | 8 | 1 |
| Daily mean wind, direction of another year | 0.570 | 0.553 | 0.960 | 7 | 1 |
| 6 layers, 4 steps | 0.569 | 0.564 | 0.959 | 7 | 0.7 |
| 4 layers, 4 steps | 0.581 | 0.559 | 0.960 | 8 | 0.65 (three threads) |
| **6 layers, 2 steps** | 0.581 | 0.576 | 0.961 | 8 | **0.4** |

The differences lie within the scatter between winters. Six layers and two steps are recommended for their cost.

**Two degrees warmer**, same precipitation, Tyrol 1991/92 to 2020/21: days at level 3 or more fall from 87 to 61 a winter, at level 4 or more from 9.4 to 6.6.
The sign agrees with Mayer et al. 2024. Wet avalanches are weak in the model, so the fall is probably too large.

**Exposure.** The Arlberg railway crosses the most mapped paths of all 135 transport links (83 paths, tunnels not taken out),
then the road through the Enns valley (61) and the Arlberg road (48). 29 links cross at least one path, 22 a hazard zone. 79 % of the
dated events lie inside a mapped path. This ranking uses no fit.

## 7. Cost

Measured with compiled Python (numba) on a loaded machine, 5,276 slopes:

| Variant | Microseconds per slope and day, one thread | One year, one thread | Winter season of 91 days, one thread (computed) |
|---|---|---|---|
| 10 layers, 4 steps | 1.44 | 2.8 s | 0.8 s |
| 6 layers, 4 steps | 1.02 | 2.0 s | 0.6 s |
| 6 layers, 2 steps | 0.57 | 1.1 s | 0.3 s |

A season of the country takes 0.7 to 1.1 s. **Proposed budget: 0.2 s of waiting time per winter season on the 10 km map**, on three
threads. The 74 years took 43 s with the recommended variant on three threads, which is 0.17 s per winter season (87 s and 0.36 s for ten layers
and four steps). Rust speed is not measured. The 5 km map has 3.9 times the units; its slopes were not counted. Previews must not run the layers for each member: that would
multiply the cost by the number of members.

State: 5,276 slopes x 6 layers x 7 numbers x 4 bytes = 0.9 MB in a save.

## 8. Design options and recommendation

Fixed by the owner: the layered snow runs beside the present snow store and leaves water balance and calibration
byte-identical; exposed objects in the order transport links, settlements, power lines, hydropower intakes; works of the player come in
a later phase; on by default once it matches the record and fits the budget.

| Question | Options | Recommendation |
|---|---|---|
| (a) State | One layer with a memory; 4 to 10 layers; full SNOWPACK | 6 layers per unit, band and aspect, only where release terrain exceeds 0.2 km2 |
| (b) Wind | Direction from ERA5-Land; speed only; wind model on a grid | Daily speed times a factor by elevation. Direction from a static wind rose of ERA5-Land per unit, drawn from a stream of its own, for the aspect display only |
| (c) Danger to release | Rule on snowfall; danger level only; both | Danger level from M2. Release from a separate law on snowfall, memory and danger, with a shared random factor per region and storm so that cycles cluster |
| Reach | Alpha-beta per path; mapped paths; flow model | Mapped paths of the control service cut with the objects, offline. Alpha-beta only for gaps |
| (d) Time step and device | Hourly; 4 or 2 steps; GPU | 2 steps on the CPU. It is cheap enough, and seasons need identical bits |
| (e) Hydrology | Replace, beside | Beside (owner) |
| (f) Player | Map, bulletin, reasons | Danger map by region and band, one bulletin line per region, reasons (new snow, drift, weak layer, wet) on the page Why. Name it a simulation, not an official bulletin |
| (g) Save, determinism | | Layers in the snapshot; an old save starts with bare slopes on 1 September or fills from the snow store; own random stream |

## 9. Build plan

1. **Phase 1, core (built, section 13).** `avalanche/` in Rust: columns, drift, stability, danger level; offline step for terrain classes and wind
   factor; tests for mass and energy, byte-identical discharge, comparison with this prototype; hindcast against the bulletin. Switch
   off at first. Before it: read the papers whose constants came from memory.
2. **Phase 2, release and reach.** Release law with regional clustering, fitted on the fit winters only; path exposure of the
   transport links, handed to the closures module; then settlements, power lines and intakes; replaces the 50 mm rule. Gate:
   winter totals of 1998/99 and 2018/19 within a factor of 2 in the spread of the draws, closures of the Arlberg at 0.7 a winter.
3. **Phase 3, views and works.** Danger map, bulletin, Why; galleries, defence structures, protection forest, artificial release with
   German texts.
4. **Later.** Layered snow in place of the snow store, only if it matches discharge as well.

## 10. Limits

- The bulletin is a forecast by people, not a measurement; services disagree on up to 40 % of days across borders. Agreement of 57 %
  cannot be read as 43 % errors.
- The cadastre holds mostly damaging avalanches and depends on reporting. The fitted probability is that of a record.
- No size, no glide avalanches, weak wet avalanches, no level 5, no forest, no cornices, no gusts.
- Weather is a mean over about 108 km2; the storm of one valley is smoothed.
- Snow is too deep in valleys and in the south, because one snow correction holds for a whole group of units.
- Terrain from a 90 m model loses short steep slopes.

## 11. Phase 0b: protocol, fixed before the comparison

Two faults of phase 0 are examined: too few avalanches in the great winters, and the weak wind of the reanalysis. The test
winters of section 1 have been seen and **count as development winters from here on**.

| Use | Danger level | Avalanche events | Wind |
|---|---|---|---|
| Fit | the 13 fit winters of section 1 | winters 1961/62 to 2022/23 without the held-out ones; 1998/99 and 2018/19 are now fitted | GeoSphere mountain stations without the held-out ones |
| Development, seen | 1998/99, 2011/12 to 2022/23; other services | the same winters, by leaving out one winter at a time | |
| **Held out, one look** | 2006/07 to 2009/10: highest level named in the text of the Tyrolean bulletin (PDF); never looked at | great: 1950/51, 1953/54, 1969/70, 1974/75, 1983/84, 1987/88, 2008/09; ordinary: 1963/64, 1971/72, 1979/80, 1989/90, 2004/05 | every third station, sorted by height, starting with the second |

Known beforehand: the number of cadastre records of most great winters, and one pooled score of 1950/51 with 1953/54. The held-out
winters from 1962 on were part of the fit in phase 0; all laws are fitted again without them.

**(a) Great winters.** Candidates: snowfall at the release height against stations (gradient, undercatch), the shape of the
release law for extreme sums, a changing completeness of the record, a random factor shared by a region and storm. Chosen by
the likelihood of left-out development winters. **Passed** if the median of the simulated total lies within a factor of 2 of the record in at
least five of the seven held-out great winters, and the record lies in the 90 % spread of the draws in at least ten of the twelve.

**(b) Wind.** A factor from terrain (height above the surroundings, slope) and height, fitted on daily means and high quantiles.
**Passed** if the error of the 90 % quantile at the held-out stations is smaller than with one factor by height alone. Then the drift
is run again and compared with no drift.

**(d) Level 4.** Limits are measured on the bulletin itself (neighbouring regions, day to day). Two improvements are tested:
corrected precipitation, and a memory of the model's own danger of the days before. The bulletin of the day before is never an input.

## 12. Phase 0b: results

### Constants

| Quantity | Value | Source |
|---|---|---|
| Threshold wind of dry snow, 10 m | 9.43 + 0.18 T + 0.0033 T2 m/s, standard error 1.97 m/s | Li and Pomeroy 1997, J. Appl. Meteorol. 36, eq. (3), p. 211 |
| Transport rate, 0 to 5 m | u10^4.04 / 458800 kg/m/s | Pomeroy 1991, IAHS Publ. 205, p. 132. For level ground covered with loose snow; the paper says that scoured alpine ground carries orders of magnitude less |
| Shear strength, new and rounded snow (group I) | 14.5 (rho/917)^1.73 kPa, R2 0.63 | Jamieson and Johnston 2001, Ann. Glaciol. 32, table 8, eq. (9), p. 65 |
| Shear strength, facets and depth hoar (group II) | 18.5 (rho/917)^2.11 kPa, R2 0.54 | the same, eq. (10), p. 66 |
| Stress of a skier at 38 degrees | 0.155/h kPa, h in m | Monti et al. 2016, NHESS 16, 775, after eq. (4). Jamieson and Johnston 1998 give 0.14/h |
| Loss of strength with water | exp(-0.235 theta), theta in % of the volume | Yamanoi and Endo 2002, Seppyo 64, eq. (10) |
| Compaction, conductivity, new snow, water holding | as in section 5 | Vionnet et al. 2012 |

**Estimates of this project, without a source:** rate of faceting (10 days), decay of facets (30 days, 2 days when wet) and of buried hoar (20 days),
weakening by hoar (0.6), a full hoar layer of 0.25 kg/m2, lee length 150 m, 15 % sublimation of drifting snow, erodible below
260 kg/m3, density of drifted snow 180 kg/m3 and more, lapse rate 0.55 K per 100 m.

### Wind: passed

Factor on the wind of ERA5-Land = exp(1.30 + 1.15 h), h the height in km above the mean of the surrounding 4 km. Chosen by leaving out one
fit station at a time. Held-out stations: error of the 90 % quantile (rms of the logarithm) 0.434, against 0.483 with height alone and 0.583 with
one constant. Median factor on the crests by band: 4.5, 5.2, 5.6, 6.0; on the slopes 3.67.

| Same danger level, development winters | Tyrol | Other services |
|---|---|---|
| Layers, no drift | 0.558 | 0.540 |
| Drift, old factor by height | 0.580 | 0.575 |
| Drift, crest wind | 0.574 | 0.547 |

Drift adds 1.6 points (0.5 to 2.6). The crest wind is right at more stations but does **not** improve the danger level (-0.7, -1.7 to 0.6). It is
kept because it is the wind that was tested.

### Great winters: cause found, criterion failed

- **Precipitation is not the cause.** The game has more snowfall than the gauges (median ratio 1.36 with the snow correction; three-day extremes 87 against 60 mm). 27 January to
  25 February 1999: 338 against 246 mm. The three-day sums correlate at 0.92.
- **The law is not too flat.** The best exponent on the sum of a storm is 1. Several-day and regional sums with steeper parts raise the likelihood
  of left-out winters and 1998/99 from 46 to 66 to 80 expected unit days (record 138).
- **The records cluster.** Independent draws are the main fault: loss 4970 without, 4584 with shared factors. Variances: winter 0.40, storm over the country 0.59, storm
  in a region 1.62.
- **The record changes.** The size "extreme" is given to 0 to 2 % of the records before 2010 and to 37 to 48 % after. Counts of different decades are not fully comparable.

| Held-out winter | Record, unit days | 5, 50, 95 % of the draws | Median within a factor of 2 | In the spread |
|---|---|---|---|---|
| 1950/51 | 172 | 12, 48, 138 | no | no |
| 1953/54 | 58 | 3, 16, 49 | no | no |
| 1969/70 | 74 | 13, 52, 151 | yes | yes |
| 1974/75 | 78 | 14, 72, 219 | yes | yes |
| 1983/84 | 72 | 6, 30, 108 | no | yes |
| 1987/88 | 63 | 7, 32, 89 | yes | yes |
| 2008/09 | 143 | 7, 35, 100 | no | no |
| 1963/64 (ordinary) | 2 | 0, 4, 12 | yes | yes |
| 1971/72 | 6 | 1, 7, 20 | yes | yes |
| 1979/80 | 44 | 7, 29, 80 | yes | yes |
| 1989/90 | 2 | 3, 22, 81 | no | no |
| 2004/05 | 51 | 4, 18, 52 | no | yes |

**Three of seven (five required) and eight of twelve (ten required): failed.** Of the fitted great winters 1998/99 now lies in the spread (16, 61, 188; record 138),
2018/19 does not (11, 52, 162; record 192). The law belongs to phase 2, so this does not block the layers and the danger level. These twelve
winters are now seen and cannot serve as a test again.

### Level 4: limited by the target

- The bulletin of the day before finds only 53 % of the days at level 4, with 48 % false alarms. An average other region of Tyrol has level 4 on 66 % of a region's
  level 4 days. The model (58 %, 56 %) is already at the level of the day before.
- Snowfall of the stations as an extra input changes nothing (59 %, 56 %). The precipitation of the game is not the limit.
- A memory of the model's own danger gives 1.4 points in Tyrol (0.2 to 2.5) but loses 2.3 points at the other services. **Rejected.**

### Held-out bulletins, 2006/07 to 2009/10

Highest level of Tyrol, read from the text of the PDF; 569 days, 16 of them at level 4. The reading agrees with the CAAML files on 85.5 % of the days that
both have.

| Model | Same level | Within one | Rank correlation | Level 4: hit rate | False alarms |
|---|---|---|---|---|---|
| B1 three-day snowfall | 0.561 | 0.958 | 0.491 | 0.50 | 0.85 |
| B2 snowfall at the bands, season | **0.592** | 0.946 | 0.502 | 0.50 | 0.84 |
| B3 with memory and rain | 0.582 | 0.946 | 0.502 | 0.50 | 0.86 |
| Layers, no drift | 0.564 | 0.956 | 0.512 | 0.50 | 0.83 |
| Layers and drift, old wind | 0.587 | 0.958 | **0.556** | 0.38 | 0.87 |
| Layers and drift, crest wind | 0.580 | **0.968** | 0.549 | 0.38 | 0.85 |

**On data never seen, layers and drift do not agree more often than snowfall.** They order the days better. The 16 days at level 4 are too few for a verdict
on it. The gain of section 6 (3.9 points over B2) rests on the development winters and on single regions; this test has one value for all of Tyrol.

## 13. Phase 1: the model in Rust

Module: `docs/modules/avalanche.md`. Switched off. Validation: 2026-12-25-52.

**Reproduction.** With the terrain classes, the half-day wind and the law of the prototype, the last 20 years:

| Feature of a cell | Correlation | Mean, prototype and Rust |
|---|---|---|
| New snow, rain | 1.0000 | equal |
| Snow depth, m | 0.9998 | 0.748, 0.735 |
| Drift deposit, mm | 0.987 | 0.684, 0.669 |
| Stability ratios (logarithm), natural and skier | 0.980 to 0.993 | lower by 0.03 |
| Persistent layers | 0.980 | -2.06, -2.08 |

One change is deliberate: refrozen water now fills the pores instead of thickening the layer. It probably explains most of the differences; this was not tested apart.

**Danger level** (same level / level 4 hit rate / false alarms). The development winters were seen before.

| Variant | Tyrol, development | Tyrol, fit | Other services |
|---|---|---|---|
| Python prototype, crest wind | 0.574 / 0.58 / 0.56 | 0.605 / 0.46 / 0.54 | 0.547 / 0.59 / 0.72 |
| Rust, inputs and law of the prototype | 0.577 / 0.57 / 0.54 | 0.598 / 0.44 / 0.53 | 0.548 / 0.56 / 0.71 |
| Rust, daily wind of the game, drawn direction, same law | 0.581 / 0.57 / 0.55 | 0.598 / 0.45 / 0.54 | 0.558 / 0.57 / 0.72 |
| **Rust, weather of the game, law fitted on it (shipped)** | **0.574 / 0.58 / 0.55** | 0.599 / 0.46 / 0.54 | 0.553 / 0.57 / 0.72 |
| The same on the 140 EAWS regions, averaged back to the regions of the record | 0.570 / 0.57 / 0.56 | 0.592 / 0.46 / 0.55 | 0.551 / 0.57 / 0.72 |

The wind of the game needs no factor of its own: brought to 10 m it has the mean of the hourly reanalysis (ratio 1.00, 5 to 95 % of the units 0.96 to 1.05) and
its days (correlation 0.998). The law moves from the 46 old regions to the 140 smaller ones without a new fit.

**Mapped paths.** `path_cells.csv` holds the release terrain inside the mapped paths of the control service (1,892 km2 in 6,233 of the 8,527 paths, 15 % of all release terrain). The danger level does not use it, because the
bulletin speaks of all slopes. It is meant for the release onto objects in phase 2; release terrain from the terrain model stays the base everywhere.

## 14. Phase 2: protocol, fixed before the comparison

**What is left to test with.** The record has about a dozen great winters in 73 years. The total of every one of them has been seen in phase 0 or 0b, so no unseen great
winter exists. A second look at the same winters is weaker evidence than a first one, and one winter more or less within the limits can be chance.

| Use | Winters |
|---|---|
| Fit and choice of the law, by leaving out winters in ten groups | the 50 development winters of section 11, with the great winters 1998/99, 2005/06, 2011/12 and 2018/19 |
| **Second look, once, after the choice** | the 12 winters held out in section 11 |

**Input check first.** Snowfall and snow of the game at the height of the release terrain against new snow of the stations and SNOWGRID-CL (1 km, GeoSphere, CC BY 4.0),
20 January to 28 February 1999 and 25 December 2018 to 20 January 2019. The input is corrected only if it is too **low**; no correction is fitted on avalanches.

**Candidates for the release law, all from published findings:**

1. Sums over 15 and 30 days as a **local** return period. Schweizer et al. 2009 (section 4): in February 1999 the three-day sums had return periods below 10 years, the avalanches about 100
   years, "HN3d was not the appropriate predictor". The sum of 30 days had 80 to 100 years (SLF 2000 in Bründl et al. 2019, p. 34). January 2019 in Austria: three-day sums
   not remarkable, the sum of the whole period extraordinary (control service, event documentation 2019, section 2.3).
2. New snow on top of a filled terrain: product of the three-day sum and the 30-day return period.
3. Extent: share of the release terrain of the region and of the country above a return period of 5 years.
4. Clustering: storm factors that last longer than five days, and an own factor for the completeness of the record by period and province, estimated without the great winters.

**Choice:** highest likelihood of the left-out development winters, with the clustering. **Gate, unchanged:** median of the draws within a factor of 2 in at least five of the
seven great winters and the record in the 90 % spread in at least ten of the twelve; and on the Arlberg railway about 0.7 closures and 2 days a winter.
Also given, for information: the same for the four great development winters when left out, and the share of each province in the great winters, which was not looked at before.

**Closures.** The Arlberg record (eight closures, all seen) is compared with (a) the snow rule of 95 mm, (b) avalanches alone, (c) both. The snow rule stays only if it adds closures that (b)
misses without more false alarms.

## 15. Phase 2: results

### Input: not too low

Cells above 1,500 m, by elevation band. The first number of the game is the raw snowfall, the second with the snowfall correction of the package.

| Period | Reference | Reference, mm | Game, mm | Correlation |
|---|---|---|---|---|
| 20 January to 28 February 1999 | SNOWGRID-CL, gain of snow | 204, 223, 195 | 207, 221, 216; 265, 284, 277 | 0.92 |
| the same, largest tenth | | 488 | 440; 565 | |
| 25 December 2018 to 20 January 2019 | SNOWGRID-CL | 163, 166, 137 | 164, 160, 152; 211, 206, 195 | 0.91 |
| the same, largest tenth | | 362 | 316; 405 | |
| 1999, 25 stations | gauges | 246 | 338 | |
| 2019, 25 stations | gauges | 158 | 248 | |

At the stations the game has 1.36 times the snowfall of the gauges with the correction and 1.06 times without; gauges catch too little snow in wind. The extremes of three days are 87 against 60 mm. Against new snow
read on the board the game has 0.93 mm of water per cm, a usual density. **The forcing does not explain the missing avalanches, and no correction was made.**

### Release law

Loss of the left-out development winters with the clustering; lower is better. "Complete" means that the completeness of the record by decade and province is fitted, and that winters in which 40 % of
the release terrain has a 30-day sum above 10 years count as fully recorded.

| Law | Plain | Complete |
|---|---|---|
| snowfall | 4492.7 | 4409.6 |
| + layers of this model | 4492.9 | 4389.8 |
| + local return periods of 15 and 30 days | 4439.7 | 4365.0 |
| + new snow on a filled terrain | 4440.8 | 4358.0 |
| + extent (chosen) | 4438.5 | **4355.7** |
| the chosen one without the layers | | 4367.4 |

The local return periods are the largest gain. The layers now add something, which they did not in phase 0. The limit of 40 % was set after its table had been seen, and its gain rests on two winters.

**Second look at the 12 held-out winters, once** (median and 90 % spread of the draws, unit days):

| Great winter | Record | Law | Within a factor of 2 | In the spread |
|---|---|---|---|---|
| 1950/51 | 172 | 31 (10 to 84) | no | no |
| 1953/54 | 58 | 14 (4 to 38) | no | no |
| 1969/70 | 74 | 146 (50 to 403) | yes | yes |
| 1974/75 | 78 | 120 (43 to 296) | yes | yes |
| 1983/84 | 72 | 22 (6 to 52) | no | no |
| 1987/88 | 63 | 22 (7 to 57) | no | no |
| 2008/09 | 143 | 37 (12 to 89) | no | no |

| Test | Required | Phase 0b | Phase 2 | Outcome |
|---|---|---|---|---|
| great winters within a factor of 2 | 5 of 7 | 3 | **2** | **failed** |
| all twelve in the 90 % spread | 10 of 12 | 8 | **7** | **failed** |

Development winters when left out: 1998/99 155 against 138 (45 to 435), 2018/19 86 against 192 (28 to 247), 2005/06 18 against 68 and 2011/12 15 against 38, both outside the spread.

**Reading.**

- This is not bad luck. With the scatter of this law a true law would pass the first line with a chance of 70 % and the second with 89 %; two or fewer of seven come with 2 %.
- There are two kinds of great winters. In 1969/70, 1974/75, 1998/99 and 2018/19 snow piled up over a month in much of the country, and the law gives large numbers. In 1950/51, 1953/54, 1983/84, 1987/88 and 2008/09 the snowfall of
  the game over 30 days is not exceptional in more than a fifth of the terrain (0 to 19 %), and the record has 3 to 6 times what the law gives. Single storms of a few days, wind, a weak layer that this model does not have, or
  a better record of those winters can be the reason; the data here do not tell them apart.
- The completeness of the cadastre changes by decade: 29 to 66 unit days in an ordinary winter of the 1960s to 1980s, 1 to 20 since the 1990s. A law that is fitted to this record learns the record.
- **The evidence is thin.** There are 11 great winters in 73 years, all seen by now. Four of them went into the fit. Further rounds on the same winters would fit the test, so none was made.
  Only new winters, or an independent record (the Swiss one, or closures of roads), can decide.

The law that ships in the region table is fitted on all development winters, uses the EAWS warning regions in place of the ODbL ones, and leaves out three features of small weight.

### Reach and exposure

A link in the open every 50 m (tunnels taken out) against 8,527 mapped paths. The rate of a unit counts with the share of its release terrain inside the paths that the link crosses. 71 fully built paths are left out.

- **Mapped paths larger than 10 km2 are collections** (the largest, 37 km2, runs along the Karawanken and "threatened" the whole tunnel road there). In them, and in countries without mapped paths, tracks from the release terrain count: down the steepest way until the line back to the
  start is flatter than alpha.
- 23 of 135 links are reached: release terrain above the Felbertauern road 23.7 km2, Arlberg road 14.6, Arlberg railway 13.6, Fern pass roads 9.5 each, Murau road 8.9, Tauern railway 7.1.
- **Tracks against mapped paths:** 42 links and 277 km2 against 23 links and 105 km2; rank correlation 0.75. Without mapped paths the exposure is about 2.7 times too high, because the track knows no forest, no size and no small avalanches that stop
  early. A country that needs the fallback must set its own ratio of closures.
- Hardly any path states how far it is built up (23 partly, 1 fully among those at the links), and galleries are in the network data only as pieces below ground. Protection is therefore in the ratio below, not per path.

### Closures of the Arlberg railway

Eight dated closures (1999, three in 2011/12, two in 2017/18, 2019, 2021).

| Rule | Found of 8 | of 3 in 2011/12 | False alarms in the six winters | Closures a winter | Days a winter |
|---|---|---|---|---|---|
| snow, 95 mm in three days | 4 | 0 | 1 | 0.65 | 1.9 |
| avalanche rate above a limit, same frequency | 4 | 0 | 3 to 4 | 0.7 | 1.5 to 1.6 |
| either of both | 4 | 0 | more | 0.95 | |
| avalanche rate, limit at 1.3 a winter | 6 | 2 | 9 | 1.3 | |

- By the protocol **the record does not support two causes**: together they find no further closure and give more false alarms. While the avalanche model is on, it replaces the snow rule of the links; while it is off, the snow rule stays.
- The avalanche rate is **not better at the dates** than the snow rule. What it adds is a cause, a place (only links under slopes) and clusters, not skill.
- The law expects 0.19 avalanches a winter onto the line. The railway is closed on a warning more often than it is hit, so the ratio is set to **4.5 closures for each avalanche**, which gives 0.73 closures a winter in 20 draws of 63 winters. With the recorded mean duration of 2.9 days
  that is about 2 days a winter. The frequency is thus a calibration and no test. Most closures fall in 1981/82, 1998/99, 1991/92 and 1967/68 (2.4 to 1.8 in the mean).
- The same ratio on the other links, with no record to check it: Arlberg road 0.73 closures a winter, Felbertauern road 0.49, the rest 0.15 and less.

## 16. Phase 2b: protocol for an independent record, fixed before the comparison

**What had been seen when this was written.** The downloads and their column names; from search results and page heads the Swiss number of avalanches with damage in four winters (133 in 1999/2000, 413 in 2011/12, 151 in
2016/17, 384 in 2018/19) and means of 181 and 214 a winter; the well-known list of Swiss avalanche winters. No other number of the Swiss records, and no comparison with the law.

**Nothing is fitted on Swiss data**, except one scale for the number of recorded avalanches, set on the ordinary winters.

| Test | Law | Snow and weather | Record | Winters |
|---|---|---|---|---|
| S1, Swiss Alps | the snowfall part of the law (no layers), fitted on the 50 Austrian development winters | measured new snow and depth of the manual SLF stations (CC BY 4.0) | dated fatal avalanches onto buildings and roads (SLF, CC BY 4.0) and, where a table is published, avalanches with damage by winter | all with stations |
| S2, Davos | the shipped law with its layers, unchanged | reanalysis node 46.8 N, 9.9 E that the game already has; snowfall once from it and once from the stations | mapped avalanches by day (SLF, ODbL: offline check only) | 1998/99 to 2018/19 |

The game's map ends at the Austrian border in the west (Davos, the Engadin and Livigno have no units), so both tests run beside the game with the same code or the same law.

**Great winters of S1**, by the published list and not by the result: 1950/51, 1953/54, 1967/68, 1969/70, 1974/75, 1983/84, 1998/99, 2017/18 and 2018/19. **Ordinary winters:** all others. Defences and roads change over 70 years, so the record is divided by
the mean of the ordinary winters within 15 years.

**Criteria.**

1. Great winters with a ratio (record against its ordinary winters, over law against its ordinary winters) between 0.5 and 2: at least two thirds.
2. Rank correlation of all winters: higher than with the largest three-day sum of new snow.
3. S2: rank correlation of the 21 winters above that of the three-day sum, and winters 1998/99 and 2018/19 within a factor of 2 (scale from the others).

These criteria are new and do **not** replace the gate of section 14. They tell whether the law or the Austrian record is at fault.

**Why 1951, 1954, 1984, 1988 and 2009 fail.** Three causes are told apart by rules set now:

- **Forcing:** return periods of the 3-, 15- and 30-day snowfall of the winter at Austrian stations that exist in GeoSphere's archive, against those of the game at the same place. If the law with the station snow reaches half the recorded number and with
  the game's does not, the forcing is the cause. The gridded observations of the game start in 1961; 1950/51 and 1953/54 run on scaled reanalysis.
- **Record:** a reporting rate by decade from events that are hardly ever missed (deaths, destroyed buildings) against all events, with a published source on the completeness of the same cadastre. If the recorded number divided by the rate falls within the 90 % spread, the record is the cause.
- **Law:** what is left.

**Addition S3, written after S1 and S2 had been looked at and before the file was opened. Replaced by section 18.** The event cadastre of the canton of Bern (StorMe, open terms, days of the events) against the same law, unchanged, with the stations of the Bernese Alps. Counted are avalanches by
winter; criteria 1 and 2 of S1 with the same list of great winters, normalised in the same way. Also given: the area under the curve for days with recorded avalanches, law against three-day sum.

## 17. Phase 2b: results

### Sources and licences

| Source | Content | Licence | Verdict |
|---|---|---|---|
| SLF, fatal avalanche accidents since 1936/37 (envidat.412) | date, place, activity; 247 onto buildings and roads | CC BY 4.0 | may ship; used offline |
| SLF, manual stations (envidat.408) | new snow and depth, 135 stations, some from the 1930s | CC BY 4.0 | may ship; used offline |
| SLF winter reports 1998/99 and 2018/19 | avalanches with damage by winter, 1999/2000 to 2018/19; about 1,550 in 1998/99 | cited figures | cited |
| Snow avalanche data Davos (envidat.134) | 13,918 mapped avalanches, 1998/99 to 2018/19 | ODbL | offline check only |
| Outlines of February 1999 (envidat) | 11,120 outlines of one situation | CC BY-SA 4.0 | not used: one winter; share-alike |
| SLF database of avalanches with damage | since 1936, by event | on request, against a fee | not available |
| Canton of Bern, event cadastre (StorMe) | events with days | open terms | **the server did not answer; test S3 was not made** |
| Canton of Uri, avalanche cadastre | outlines without the day of the event | open terms | unsuited |
| Canton of St. Gallen, event cadastre | events | open terms | the server refused the connection |
| South Tyrol, event cadastre LAKA | events | not found in the record | no download found |
| Bavaria, avalanche cadastre | paths that threaten infrastructure | CC BY-SA 4.0 by a search summary | not used: paths, no days |
| Tyrol, Vorarlberg | web maps since 2015 | none stated | no open event data found |
| Closure logs of roads and railways | | | no list by winter found besides the Arlberg dates of section 15 |

### S1: the law on measured Swiss snow

The snowfall part of the law, fitted in Austria, at 119 stations. Every number is divided by the ordinary winters within 15 years (avalanches with damage: by the mean of 1999/2000 to 2016/17; 1950/51: about 1,300 by the Historical Dictionary of Switzerland, read in a search summary, by an estimate of 136, three quarters of the long mean).

| Winter | Law | Fatal avalanches onto buildings and roads: number, ratio | Law over record | Avalanches with damage: ratio | Law over record |
|---|---|---|---|---|---|
| 1950/51 | 4.3 | 30, 8.6 | 0.50 | 9.6 | 0.45 |
| 1953/54 | 0.9 | 17, 5.0 | **0.18** | | |
| 1967/68 | 3.5 | 11, 3.9 | 0.90 | | |
| 1969/70 | 2.4 | 2, 0.7 | 3.4 | | |
| 1974/75 | 2.0 | 8, 2.8 | 0.70 | | |
| 1983/84 | 1.3 | 8, 4.8 | **0.28** | | |
| 1998/99 | 6.0 | 6, 6.4 | 0.92 | 7.9 | 0.75 |
| 2017/18 | 2.2 | 1, 3.5 | 0.64 | 1.8 | 1.21 |
| 2018/19 | 1.4 | 1, 3.3 | 0.42 | 2.0 | 0.71 |

| Criterion | Result | Outcome |
|---|---|---|
| great winters within a factor of 2: two thirds | 4 of 9 with the fatal avalanches; 3 of 4 with those with damage | **failed** on the longer record |
| rank correlation above that of the three-day sum | 0.41 against 0.44 in 75 winters (fatal); 0.62 against 0.61 in 20 winters (damage) | **failed**; no better than snowfall |

The fatal avalanches onto buildings and roads are few (one each in 2017/18 and 2018/19), so single ratios scatter widely.

### S2: Davos with the shipped law and its layers

| Winters 1998/99 to 2018/19 | Law, reanalysis | Law, station snow | Three-day sum |
|---|---|---|---|
| rank correlation, natural avalanches of size 3 and more | -0.17 | 0.12 | 0.30 |
| record over law, 1998/99 and 2018/19 | 0.05, 0.59 | 0.03, 0.47 | |

**Failed.** The record is also unsuited for totals, which was only seen afterwards: it is dominated by wet avalanches in March and April, and it holds 95 natural avalanches in 1998/99 against 786 in 2018/19, because more was mapped later. Looked at after the fact, for dry avalanches from November
to March: area under the curve for days with avalanches of size 3 the same for the law and the three-day sum (0.72 and 0.72).

### Reporting rate of the Austrian cadastre

Recorded unit days in ordinary winters over the law at the level of the completely recorded winters 1998/99 and 2018/19. In brackets the 90 % range from resampled winters.

| Decade from | 1950 | 1960 | 1970 | 1980 | 1990 | 2000 | 2010 | 2020 |
|---|---|---|---|---|---|---|---|---|
| Reporting rate | 0.38 (0.21 to 0.55) | 0.39 (0.31 to 0.45) | 0.50 (0.39 to 0.62) | 0.42 (0.26 to 0.55) | **0.16** (0.12 to 0.19) | 0.77 (0.49 to 1.00) | 0.29 (0.19 to 0.38) | 0.61 (0.34 to 0.84) |

- The rate depends on the law, so it is not a measurement of its own. A published analysis of the torrent part of the same cadastre exists (Heiser et al. 2019, Landslides 16, 2115); it finds different periods of completeness by process and intensity. Only its abstract could be read, in search summaries; a later abstract
  takes the cadastre as complete after 1945 (Schloegl et al., EGU24-3987, also from a summary). It says nothing about avalanches.
- **1998/99 itself is incomplete:** 469 of its 812 avalanches have no day (first of a month, 451 of them on 1 February) and were left out from the start. The 138 unit days are a lower limit; with the undated ones spread like the dated ones it would be about 300. The good agreement of the law in that winter (section 15) is therefore weaker than it looks.
- Taken as **complete**, all eleven winters with a published avalanche cycle (Hoeller 2006, ISSW) or a great total lie in the 90 % spread of the law. Taken at the rate of their decade, seven of the eleven lie above it. This does not pass the gate: the list was made from winters with many avalanches, so the
  assumption uses the result.

### Why five great winters fail

Law at 25 stations of GeoSphere, once with their precipitation since 1950 and once with that of the game at the same place, both with the same simple snow depth. Before 1961 the game runs on scaled reanalysis. Its three-day sums correlate with the stations by 0.80 in 1951 to 1960 and by 0.92 in 1961 to 1980.

| Winter | Law with station snow over law with the snow of the game | Return period of the largest three-day sum, stations and game, years | Law over record in Switzerland, measured snow | Cause |
|---|---|---|---|---|
| 1950/51 | **2.4** | 8.9 and 4.6 | 0.5 | **forcing**, and a record that is more complete than in ordinary winters. The law with complete record gives 80 against 172; 2.4 times that is 190 |
| 1953/54 | 1.5 | 5.7 and 4.2 | **0.18** | **law**, with a part from the forcing: a storm of three days (10 to 12 January) on 15 cm of old snow |
| 1983/84 | 1.0 | 3.4 and 3.5 | **0.28** | **law**: a storm of four days (6 to 9 February). The forcing is ruled out |
| 1987/88 | 1.1 | 2.4 and 3.2 | 1.0 (2 fatal avalanches) | forcing ruled out; **law or record**, not decided. A storm of 10 to 13 March, 110 cm in one day at St. Anton |
| 2008/09 | 1.1 | 3.8 and 2.8 | 1.6 with damage | forcing ruled out; probably the **record**: not a special winter in Switzerland, and the cadastre lists 147 of its 258 avalanches in Upper Austria, Styria and Lower Austria |

The rule of section 16 for the record (recorded number over the rate of the decade within the spread) is met by **none** of the five: the rate of an ordinary winter makes the gap larger. Only a record that becomes complete in great winters closes it.

**Reading.** The law has two faults that no completion of the record removes. It is no better than the three-day sum on an independent record, and it misses short storms on little old snow. It works for months of accumulating snow (1967/68, 1998/99). Station snow shows that the forcing before 1961 is too weak in storms.
**The gate is not met by the independent record either, and the model stays off.**

**What could change this.** A return period of the three-day sum was computed but was not a candidate of section 14; the two storm winters point to it. It would have to be fitted on the Austrian development winters and tested on a record that has not been looked at, such as the canton of Bern or an extract of the SLF database.

## 18. Last refit, frozen before its test

**State.** Fitted and frozen; **not tested**. No file of the cadastre of the canton of Bern was in a working copy of this project when law, predictions, criteria and script were committed (its server did not answer, last tried on 2026-12-27). This section replaces addition S3 of section 16.

**Refit.** The snowfall part of the law with one more feature, the local return period of the three-day sum (`t3`), fitted on the 50 Austrian development winters of section 11. One variant, no choice among several.

| Left-out development winters | Loss (lower is better) | Rank correlation | 1998/99, 2018/19 (record 138, 192) |
|---|---|---|---|
| without `t3` (law of S1) | 5313.6 | 0.73 | 156, 125 |
| with `t3` | 5302.6 | 0.74 | 154, 123 |

- **The gain is small** and the weight of `t3` is low (0.06; the three-day sum itself has 0.58). In the development winters the new feature tells little that the others do not. The refit is therefore unlikely to cure the short storms.
- The losses use the groups of the EAWS regions and cannot be compared with the table of section 15.
- The held-out Austrian winters and the Swiss records of section 17 were **not** looked at with this law. A result there would prove nothing, because both suggested the feature.
- The law has no layers. If it passes, this law is what may go into the game, and not the layered release law, which the test does not touch.

**Frozen files**, `docs/research/avalanche-bern/`: `law.json` (weights, scatter, stations), `winters.csv` and `days.csv` (predictions for the 75 winters 1950/51 to 2024/25, November to April, from 13 SLF stations between 1,190 and 1,970 m in the canton; 4 stations in 1950/51, 7 in 1953/54, 13 since the 1990s). The share of the country in an extreme
situation uses all Swiss stations. The script checks the hashes of the three files.

**Command**, once the file is there:

```
uv run --project pipeline python -I pipeline/avalanche_bern.py [file]
```

Default path: `data/logs/avalanche/raw/bern/ngkatlgt.gpkg.zip`. Source: https://geofiles.be.ch/geoportal/pub/download/NGKATLGT/ngkatlgt.gpkg.zip (event cadastre, light version, canton of Bern, open terms). The names of its columns are not known. If the script does not recognise them, it stops before counting and lists them;
naming them with `--process`, `--date`, `--event` and `--layer` is allowed, any other change is not.

**Record.** Avalanches dated November to April, one for each event number. Counted are days with an avalanche in a square of 10 km, which is what the law predicts. The first of a month counts for the winter and not for the days. Law and record are divided by the mean of the ordinary winters within 15 years. A great winter
is judged if its ordinary winters have at least one recorded cell day in the mean.

**Criteria.** Great winters as in section 16: 1950/51, 1953/54, 1967/68, 1969/70, 1974/75, 1983/84, 1998/99, 2017/18, 2018/19.

1. At least two thirds of the judged great winters with law over record between 0.5 and 2.
2. Rank correlation of the winters above that of the largest three-day sum in at least 90 % of the resampled winters. A tie, as in S1, is not enough.
3. Days with a recorded avalanche: area under the curve not below that of the three-day sum (larger value of the day and the next morning, for both).

| Outcome | Condition |
|---|---|
| **Passed** | all three |
| **Rejected** | not passed, and fewer than three quarters of the judged great winters in the 90 % spread of the draws, or criterion 2 reversed (law higher in at most 10 %) |
| **Not passed** | anything else: no evidence for the law, and none that would exclude it |
| **Undecided** | fewer than six great winters can be judged |

Only "passed" changes anything. After any other outcome the snowfall rule stays and the law is not fitted again.

**What the test can show**, from 300 invented records each, with 5 and 20 recorded cell days in an ordinary winter (criteria 1 and 2 only):

| If in truth | Passed | Rejected |
|---|---|---|
| the law is right | 26 %, 39 % | 4 %, 6 % |
| the law is right, and great winters are recorded twice as completely | 21 %, 25 % | 50 %, 46 % |
| 1950/51, 1953/54 and 1983/84 have four times the avalanches of the law | 17 %, 18 % | 30 %, 41 % |
| the record follows the three-day sum (fourth power) | 0 %, 0 % | 74 %, 77 % |
| winters differ by chance only | 0 %, 0 % | 32 %, 54 % |

- A pass is hard even for a right law, because avalanches cluster and the region is small. Criterion 1 was kept because section 16 had set it; it was not loosened after this calculation.
- A pass shows that the law is better than the three-day sum. It does **not** show that the short storms are right: a law that is four times too low there still passes in 17 to 18 % of the cases. The table of the single winters has to be read with it.

**Limits of its independence.** The storms are those of the Swiss records of section 17, and some fatal avalanches in them lie in this canton. New is the record, not the weather.

## 19. Danger level on by default: problem, loaded games, warming

**Decision of the owner, 2026-12-25.** The danger level is on by default, for display. The release law and its closures stay off until the law passes a fresh test. Nothing in this section is such a test.

### Main problem

The rule (module document, section 5) follows the order of Reuter et al. 2022 (Cold Reg. Sci. Technol. 194, 103462): drifted snow makes a wind slab and not new snow, and wet snow starts at a limit of the liquid water. The limits were chosen on the first problem of the Tyrolean bulletins of 2018/19 and 2019/20 and
checked on 2020/21 and December 2021, region days with a level of 2 or more. The Rust model on 6,252 of these region days:

| Measure | Rule | Compared with |
|---|---|---|
| Named problem is among those of the bulletin | 69 % | 83 % for "always wind slab" |
| Same first problem | 48 % | |
| Recall of the four problems, mean | 0.53 | 0.25 by chance |
| Named aspect is among those of the same problem | 90 % | 87 % for the same aspects on other days |

The rule tells the problems apart better than chance, but a constant answer agrees more often with the list of the bulletin, because wind slab is nearly always in it. The aspect holds almost no information beyond "north is always listed". Bulletins also use observations that a daily simulation has not.

### Games loaded without the model

A save keeps two days of generated weather. The start from the snow store was tried with ten packs in the winters 1950 to 1975. One uniform layer gave levels that were 1.3 too low in the first week of March and still 0.5 too low at the end of April, because a pack without a layer boundary has no weak place. Three layers with a faceted base came back
fastest. Checked on 1976 to 2000: the same level on 47 % of the region days in the first week of December, 83 % in the fourth; 61 % in the first week of March and 79 % in the fourth. The first weeks are too low (0.7 and 0.3 of a level).

### Warming to 2100

One passive campaign on the 10 km map of Austria, seed 1, world path SSP2-4.5 of the game, played from 1950 to 2100 (`examples/avalanche_campaign.rs`). Days from November to April per region and winter; "dry" is new snow, wind slab and old snow, "wet" is wet snow, both as the main problem at level 2 or more.

| Winters | Level 3 and 4 | Level 4 | Dry | Wet | Snow depth December to February, m | Air at the slopes, degrees C |
|---|---|---|---|---|---|---|
| 1961 to 1990 | 87.7 | 11.4 | 111 | 30 | 1.06 | -5.4 |
| 1991 to 2020 | 69.0 | 8.4 | 89 | 35 | 0.91 | -4.3 |
| 2021 to 2040 | 60.5 | 7.4 | 78 | 38 | 0.89 | -2.9 |
| 2041 to 2060 | 54.2 | 6.1 | 61 | 40 | 0.76 | -2.3 |
| 2061 to 2080 | 46.7 | 5.6 | 53 | 38 | 0.73 | -2.5 |
| 2081 to 2100 | 41.2 | 5.1 | 44 | 39 | 0.66 | -1.6 |

| 1991 to 2020 against 2081 to 2100 | Dry | Wet | Level 3 and 4 |
|---|---|---|---|
| 116 regions with a mean height of the release terrain below 2,000 m | 78 to 33 (-57 %) | 38 to 40 (+6 %) | 62 to 35 |
| 24 regions above | 143 to 96 (-33 %) | 20 to 35 (+73 %) | 104 to 70 |

Wet-snow days move into the winter: December to February from 8 to 21, March and April from 22 to 16. The winter line of 0 degrees C, from the mean air at the slopes (1,650 m) and the lapse rate of the model, rises from about 870 to 1,350 m. The danger already falls within the record, by a fifth between the first two periods.

**Against the literature** (read: Mayer et al. 2024, The Cryosphere 18, 5495; abstract and parts of Castebrunet et al. 2014, The Cryosphere 8, 1673; Eckert et al. 2024, Nat. Rev. Earth Environ. 5, 369, only in its summary for the ISSW 2024):

| Statement of the source | Model | Agreement |
|---|---|---|
| Swiss Alps, December to May: days with dry-snow avalanches fall at all heights, 45 to 65 % by the end of the century under RCP8.5 | -51 % on the path of the game, which is milder | direction yes; the size is at the upper end |
| Days with wet-snow avalanches rise above 2,300 m, 5 to 20 % under RCP2.6 and RCP4.5, 10 to 30 % at the peak under RCP8.5 | +73 % in the high regions | direction yes, **much too strong** |
| They **fall** below 2,300 m, 15 to 20 % (RCP2.6 and RCP4.5), 50 to 60 % (RCP8.5) | +6 % below 2,000 m, with a peak around 2040 to 2060 | **no** |
| Wet-snow avalanches come earlier in the winter | yes | yes |
| All avalanche days: less than 10 % to 60 % fewer | level 3 and 4: -40 % | within the range |
| French Alps: 20 to 30 % less activity, most in spring and at low altitude; in winter more at high altitude by wet snow | the same order by height; spring falls | direction |

- More wet-snow avalanches at **middle** heights are thus not what the Swiss study expects; it expects them above 2,300 m.
- The numbers do not count the same thing: a level and a main problem of a region are not avalanche days at a station, and this is one campaign with one seed, not an ensemble.
- The law of the level was fitted on 1993 to 2011. In a warmer climate it works outside the weather it was fitted to; the fall in the level is a result of the model, not a checked forecast.
- The model names wet snow from a mean liquid water of 1 % and has no check of the wet snow at low heights. It probably gives too many wet days there.

### Cost and saves

| Quantity | Result |
|---|---|
| Season of 90 winter days, 8 threads | 0.11 to 0.13 s at load 13 to 19; 0.22, 0.22 and 0.42 s at load 32 on 16 cores |
| Campaign 1950 to 2100, 8 threads, both runs at the same time, load 30 to 45 | 3,064 s with and 2,978 s without: +86 s, 2.9 %; processor time 2,159 against 1,971 s |
| Median winter season in it | 4.85 s with, 4.65 s without; paired difference 0.15 s (noise of the pairs: 0.1 s in summer, when the model hardly works) |
| Save after a winter, Austria | 21.49 MB against 20.09 MB |

So the budget of 0.2 s for a winter season holds on a machine that is not overloaded, and narrowly misses it at load 32.

**Nothing else changes.** Two saved campaigns with the same package, once with and once without the danger level, hold the same bytes in everything but the state of the model, the levels in the report of the last season and one line of the season report (Austria 12 and 4 seasons, Ybbs 560 and 30).

## 20. Extent of the high levels: protocol for a new law, fixed before its test

**Question of the coordinator, 2026-12-25.** On 4 February 2023 the game shows level 4 in 99 of 140 regions, and 121 regions reach it in the winter. Is that too much, above all in the east?

**What was already looked at.** The shipped law against the ratings of all Austrian services in the EAWS archive, November 2021 to December 2023, region by region. No other law has been compared with these data. The services besides Tyrol are used for checks only, because their ratings are not licensed for a fit.

**Causes, found without the EAWS winters** (Tyrol 1994 to 2020 and the highest levels of the other services, 2011/12 to 2014/15):

1. The limits between the levels are quantiles of the bulletins of 1994 to 2011. The bulletins have since given level 3 and 4 less often: in Tyrol 2012 to 2020 the law has 53 % of the days at level 3 or 4 and the bulletin 45 %; level 4 6.1 against 4.0 %.
2. The error is largest at the start of the winter: level 4 on 8.2 % of the December days against 2.3 %, in November 14 against 6 %. The law hardly uses the depth of the snow (weight 0.0004).
3. The height and the amount of release terrain of a region are **not** the cause: the share of level 4 is about twice the record in low and in high regions, and both quantities as features gain nothing.

**New law.** The 17 features and one more, the logarithm of the snow depth of three days before (0.1 m at least). Little old snow leaves the ground rough, and that hinders slab release. Weights from Tyrol 1994 to 2020, limits as quantiles of Tyrol 2006 to 2020. Chosen among 20 variants (the protocol first said 14, a wrong count, corrected after the test) by Tyrol with winters left out, where it is the best, and looked at with the other services 2011/12 to 2014/15, which rank it second.

| Same level | Shipped | New |
|---|---|---|
| Tyrol 2012 to 2020, winters left out | 0.558 | 0.622 |
| Other services, 2011/12 to 2014/15 (not fitted, but used to choose) | 0.542 | 0.584 |

**Test**, once, on the EAWS winters 2021/22, 2022/23 and November and December 2023. The states besides Tyrol were never fitted. Lower Austria, Styria and Upper Austria are reported apart. The new law replaces the shipped one if all hold:

1. Same level: higher over all regions, and not lower by more than one point in Tyrol.
2. Level 4: the number of region days nearer to the bulletins over all regions, with a hit rate that falls by at most ten points.
3. On the five days with the most regions at level 4 in the bulletins, at least 80 % of the regions that the shipped law finds are still found.

### Results

**Not fully blind.** The test winters are those in which the fault was seen. Before the new law was made, the levels of the shipped law in them were known, with far too many regions at level 4 in early December 2023. So "too much at the start of the winter" was known from both data sets. No variant was compared with these winters, and the test was made once.

Region days November to April with a rating, 2021/22 to December 2023 (37,371):

| | Same level, shipped | New | Share at level 4, shipped | New | Bulletin | Level 4 found, shipped | New | False alarms, shipped | New |
|---|---|---|---|---|---|---|---|---|---|
| All | 0.524 | **0.559** | 0.052 | **0.036** | 0.025 | 0.74 | 0.70 | 0.64 | **0.51** |
| Tyrol | 0.537 | 0.575 | 0.054 | 0.036 | 0.039 | 0.68 | 0.59 | 0.50 | 0.36 |
| All other states (never fitted) | 0.518 | 0.553 | 0.051 | 0.036 | 0.020 | 0.79 | 0.80 | 0.70 | 0.57 |
| Lower and Upper Austria, Styria | 0.552 | 0.586 | 0.056 | 0.047 | 0.018 | 0.87 | 0.91 | 0.72 | 0.64 |
| Carinthia | 0.522 | 0.524 | 0.028 | 0.012 | 0.012 | 0.60 | 0.56 | 0.75 | 0.45 |
| Lower Austria | 0.575 | 0.617 | 0.050 | 0.051 | 0.010 | 0.69 | 1.00 | 0.87 | 0.81 |
| Upper Austria | 0.442 | 0.534 | 0.097 | 0.083 | 0.027 | 0.95 | 1.00 | 0.73 | 0.67 |
| Salzburg | 0.456 | 0.510 | 0.062 | 0.044 | 0.027 | 0.81 | 0.83 | 0.64 | 0.49 |
| Styria | 0.582 | 0.596 | 0.044 | 0.034 | 0.017 | 0.84 | 0.86 | 0.67 | 0.58 |
| Vorarlberg | 0.512 | 0.601 | 0.073 | 0.041 | 0.031 | 0.76 | 0.68 | 0.68 | 0.49 |

Regions that reach level 4 on a day with a rating (shipped, new, bulletin), of 140:

| Winter | All | Tyrol (40) | Vorarlberg (9) | Salzburg (21) | Upper Austria (9) | Lower Austria (6) | Styria (27) | Carinthia (28) |
|---|---|---|---|---|---|---|---|---|
| 2021/22 | 96, 89, 93 | 34, 33, 35 | 8, 8, 8 | 20, 20, 20 | 9, 9, 8 | 3, 3, 1 | 14, 11, 15 | 8, 5, 6 |
| 2022/23 | 119, 112, 107 | 32, 32, 36 | 9, 8, 4 | 21, 21, 20 | 9, 9, 8 | 6, 6, 1 | 22, 23, 21 | 20, 13, 17 |
| November and December 2023 | 136, 105, 89 | 37, 32, 36 | 9, 9, 9 | 21, 21, 18 | 9, 9, 5 | 6, 6, 4 | 26, 19, 10 | 28, 9, 7 |

Regions at level 4 on single days:

| Day | Bulletin | Shipped, of them right | New, of them right |
|---|---|---|---|
| 2 February 2022 | 92 | 85, 81 | 89, 85 |
| 3 February 2022 | 90 | 91, 85 | 89, 84 |
| 4 February 2023 | 90 | 99, 80 | 105, 83 |
| 5 February 2023 | 68 | 67, 47 | 68, 42 |
| 2 December 2023 | 51 | 102, 45 | 53, 38 |
| 3 December 2023 | 49 | 129, 48 | 69, 33 |
| 4 December 2023 | 0 | 102, 0 | 40, 0 |
| 23 December 2023 | 75 | 102, 70 | 88, 68 |
| 24 December 2023 | 16 | 104, 16 | 81, 16 |

**All three criteria hold**: 0.559 against 0.524, in Tyrol 0.575 against 0.537; share of level 4 at 3.6 against 5.2 % (bulletin 2.5 %) with 3.7 points fewer found; 352 of 363 regions still found on the five days. The new law is in the region table.

**The winter 2022/23 was not the fault.** On 4 February 2023 the bulletins gave level 4 in 90 of 140 regions, also outside the west: Salzburg 20 of 21, Upper Austria 8 of 9, Styria 14 of 27, Carinthia 7 of 28, Vorarlberg 4 of 9, Lower Austria 1 of 6, Tyrol 36 of 40. In that winter 107 regions reached it. The shipped law was close to that; its real error was in early winter and in the days after a storm.

**What stays wrong**

- 4 February 2023 does not get better: 105 regions. Lower Austria (6 of 6 against 1) and Styria (22 of 27 against 14) stay too high.
- Level 4 is still too frequent outside Tyrol, 3.6 against 2.0 %, most of all in Lower and Upper Austria (5.1 against 1.0, 8.3 against 2.7 %). The height and the amount of terrain do not explain it, and a correction by state would need the ratings that must not be used for a fit.
- The level falls too slowly after a storm (4 and 24 December 2023).
- In Tyrol the new law finds fewer of the days at level 4, 59 against 68 %.
- The winters 2012 to 2020 of Tyrol, a check until now, are used for the fit from here on.

**In the game**, record 1994 to 2023, days per region and winter at levels 1 to 4: 54, 70, 55, 5.0 with the new law against 60, 55, 60, 8.1. The level changes on 19 % of the region days. On average 101 regions reach level 4 in a winter, before 120. The Rust model gives the same levels as the script on all but 12 of 769,720 region days.

### Warming to 2100 with the new law

The campaign of section 19 again (seed 1, passive, to 2100). Days per region and winter; the weather and the snow are the same, only the levels and with them the days with a problem at level 2 or more change.

| Winters | Level 3 and 4, before | New | Level 4, before | New | Dry, new | Wet, new |
|---|---|---|---|---|---|---|
| 1961 to 1990 | 87.7 | 75.6 | 11.4 | 7.1 | 114 | 31 |
| 1991 to 2020 | 69.0 | 60.0 | 8.4 | 5.2 | 93 | 37 |
| 2021 to 2040 | 60.5 | 49.1 | 7.4 | 4.1 | 79 | 39 |
| 2041 to 2060 | 54.2 | 45.0 | 6.1 | 3.0 | 63 | 43 |
| 2061 to 2080 | 46.7 | 39.8 | 5.6 | 3.3 | 56 | 41 |
| 2081 to 2100 | 41.2 | 34.6 | 5.1 | 2.8 | 46 | 42 |

Level 3 and 4 fall by 42 % between 1991 to 2020 and 2081 to 2100, before by 40 %. Below 2,000 m wet days rise by 3 %, above by 92 %: the disagreement with the Swiss study stays, and in the high regions it is larger.

### Regions, units and height bands

The level of a region is computed from **its own** release terrain: the cells (unit and height band) with a weight by the area of the region in each. The assignment of a unit to one region is not used. It does not touch the levels, the fit or the comparisons above, which are all by region. It matters in two places:

- **Trigger of damages** (below): the level on the day was read in the main region of the unit. By the shares of the release terrain instead, the figures are 69, 28, 2.2 and 0.5 % for the levels 4 to 1, the same.
- **A map coloured by units:** 359 of 475 units touch more than one region, and 70 % of the release terrain lies in the region of its unit. On 94 % of terrain and winter days the colour is still the level of the right region, because neighbours mostly have the same level. But 9 of 140 regions own no unit and never appear. The outlines of the regions are now in the package step (`region_lines.json`).

A real limit stands behind it: regions that share a cell share its snow. 867 of 1,246 cells lie in more than one region, and only 16 % of the release terrain is in cells of one region. Neighbours therefore differ by their mix of cells, not by weather of their own, and the model shows borders between regions less sharply than a bulletin can.

### The older trigger of damages (`hazards.toml`)

It fires on units with a mean height of at least 1,200 m and 50 mm of snowfall in three days, does not know the danger level, and damages the supply works with a chance of 0.5 %. Weather of 1993 to 2023, all units (a game counts only the player's units with connected people), new law:

| Question | Result |
|---|---|
| Triggers a year | 406; 12 % of them from May to October, when there is no level |
| Level of the region on the day of the trigger, November to April | 4: 69 %; 3: 27 %; 2: 2.2 %; 1: 0.4 %; no region: 0.5 % |
| Region days at level 4 with a trigger in the region that day or the two before | 57 % |
| Units with a trigger possible but less than 2 km2 of release terrain | 26 of 295 |
| Units without a trigger but with at least 2 km2 | 138, with units below 1,200 m holding 17 % of the release terrain |

So the trigger **hardly ever fires at low danger** (3 % of its winter days). The reverse is common: 43 % of the region days at level 4 have no trigger, by drift, weak layers, wet snow and units below 1,200 m.

Against the 910 unit days with a dated avalanche in the event cadastre, 1993 to 2023, within one day:

| Rule | Triggers a year | Recorded events found |
|---|---|---|
| Present | 406 | 33.7 % |
| Present, and level 3 or more | 344 | 33.7 % |
| Present, and level 4 | 247 | 32.9 % |
| Level 4 in units with at least 2 km2, every day | 2,294 | 56.3 % |
| Level 4 there, first day only | 876 | 32.3 % |
| **50 mm in three days, level 3 or more, at least 2 km2, any height** | 409 | **39.0 %** |

**Proposal, not built:** the last row. It never contradicts the map, needs release terrain instead of a mean height, finds more recorded events and triggers as often, so the chance of damage can stay. The rule was compared on these events only and has no test on others. The danger level is computed at the end of the season and the trigger every day, so the avalanche trigger would move to the end of the season; the player's projects and the draws would change in every campaign with winters. Without the tables of the model the present rule stays.

## 21. Common trigger of damages: protocol, fixed before its test

**Decision of the owner's coordinator, 2026-12-26:** the common trigger is built as its own step with its own switch (`damage`, off).

**Rule**, as in the table of section 20: 50 mm of snowfall in three days (sum starts again after a trigger), danger level 3 or more in the region that holds most of the release terrain of the unit, at least 2 km2 of release terrain in the unit, any height, November to April. The chance of damage and its cost stay as they are.

**What was seen.** The rule was chosen on the weather and the dated avalanches of November to April 1993 to 2023, all states. Not yet looked at with it: the winters **1961/62 to 1991/92**. (The release law of section 15 was fitted on dated events of these winters, the danger law of section 20 on Tyrolean bulletins from 1994 on. Neither fit used this rule.)

**Test**, once, on these 31 winters: unit days with a dated avalanche of the event cadastre (first days of a month left out, as before), found when a trigger of the unit falls on the day, the day before or the day after. The rule is confirmed if both hold:

1. it finds a larger share of the events than the present trigger, and the difference is above zero in at least 95 % of 2,000 samples of whole winters drawn with replacement;
2. it triggers at most 10 % more often than the present trigger, and its share of found events per trigger is not smaller.

Reported besides: the same by state, and the share of triggers of both rules by danger level.

**Effect on campaigns**, reported and not a criterion: seeds 1 to 3, passive, to 2100, with the switch off and on: triggers on the player's units, damages, repair cost, by period.

### Results

Not confirmed. The first criterion holds, the second does not.

| Winters 1961/62 to 1991/92, 985 dated unit days | Present trigger | Common trigger |
|---|---|---|
| Recorded events found | 36.9 % | **39.3 %** (difference 2.4 points, above zero in 100 % of the samples, 5 to 95 %: 1.3 to 3.8) |
| Triggers a year, November to April | 475 | 560 (**+18 %**, 10 % allowed) |
| Found events per trigger | **0.0246** | 0.0223 |
| Triggers a year, whole year | 544 | 560 (+3 %) |
| Triggers at level 3 or more, November to April | 98.1 % | 100 % |

- **Error in section 20:** "triggers as often" (409 against 406) set winter triggers of the common rule against those of the whole year of the present one. From November to April the common rule fired 16 % more often in 1993/94 to 2022/23 as well (395 against 341), with the same number of found events per trigger. The protocol above speaks of triggers without naming the months; the strict reading, November to April, is taken.
- The gain lies in the low states: Upper Austria 8 of 15 events against none, Lower Austria 3 of 8 against none, Styria 8.5 against 2.4 %, Carinthia 12 of 21 against 10. In Tyrol and Vorarlberg, with 70 % of the events, there is no difference (43.6 and 52.0 % for both).
- What is left for the rule is consistency: no damage at a low level or without release terrain, and none from May to October.

The rule is built behind the switch `damage`, which stays off. Its effect on campaigns is in section 23.

## 22. Upper and Lower Austria, days after a storm, Tyrol's level 4: protocol, fixed before the test

**What was looked at.** Tyrol 1994 to 2020, with five groups of winters or three of twelve regions left out in turn, and the highest levels of the other services 2011/12 to 2014/15 (used to look, never to fit). About 35 variants. The winters from November 2021 to December 2023 have been compared twice before (section 20), so their results by state are known for the two earlier laws; no variant of this section was compared with them.

**Findings on these data**

1. *Precipitation at the northern rim:* not shown to be the cause. Yearly largest three-day snowfall of the package against the rise of the depth at stations: 1.19 at Feuerkogel and 0.77 at Krippenstein in Upper Austria (mm per cm), median 0.77 at nine stations in Tyrol, 1.09 at three in Vorarlberg. Two stations are too few to say more, and there is none in the mountains of Lower Austria.
2. *Little release terrain:* no. The share of false level 4 does not depend on the area (rank correlation 0.00), and hardly on the height (-0.24).
3. *Drift:* yes, in part. The reanalysis has far more wind in the east: the median of the drift feature on days with much snow is 1.26 in Lower and 0.83 in Upper Austria, 0.19 in Tyrol. The law was fitted on the small values and goes on in a straight line. On the false alarms in Upper Austria drift adds 1.35 to the score, on the right days in Tyrol 0.61.
4. *Snow climate:* yes, in part. Level 4 is too frequent where the yearly largest snowfall is large, also within Tyrol (rank correlation 0.61 over all old regions). The bulletins judge a snowfall against what the region is used to.
5. *After a storm:* the sum of three days counts snow of the day before yesterday like snow of today and then drops at once.
6. All but 17 of 238 false alarms in Upper Austria are days at level 3 in the bulletin.

**Three steps, each on top of the last one that passes.** Weights from Tyrol 1994 to 2020, limits from Tyrol 2006 to 2020, as before.

1. *Rim:* both drift features x become x / (1 + x) (an estimate: more wind adds less and less); two more features, the snowfall of three days divided by its mean yearly maximum in the region (winters 1994 to 2020), and the root of it.
2. *Storm:* three more features, the roots of the snowfall of today, of yesterday and of the day before.
3. *Tyrol:* a logistic law of its own for level 4 with the same features (penalty 100), its limit set by the share of level 4 in Tyrol 2006 to 2020.

**Test**, once for all three, on the ratings from November 2021 to December 2023. Kept out of every fit: all these winters, and Upper and Lower Austria in all years. A step passes when all of its criteria hold against the law before it:

1. Upper and Lower Austria together: the share of region days at level 4 above the share of the bulletin falls by at least a third, and at least 80 % of the bulletin's days at level 4 are found. Same level over all regions at most 0.5 points lower.
2. On the first day on which the bulletin leaves level 4, the share of regions that the model keeps at 4 falls by at least 3 points. Over all regions, found days at level 4 fall by at most 3 points and the same level by at most 0.5.
3. Tyrol: at least 1 point more of the days at level 4 found, with a share of false alarms over all regions that is not higher.

If step 1 fails, steps 2 and 3 are tested without its features. The final law is also set against the present one for Tyrol's found days (59 %).

### Results

**Step 1 fails, steps 2 and 3 pass.** The test was made once, on 37,371 region days from November 2021 to December 2023.

| | Present law | Step 1, rim | Step 2, storm (without 1) | Steps 2 and 3, **adopted** | Bulletin |
|---|---|---|---|---|---|
| Same level, all regions | 0.559 | 0.554 | 0.560 | **0.562** | |
| Share at level 4 | 3.6 % | 3.6 % | 3.3 % | **3.1 %** | 2.5 % |
| Level 4 found; false alarms | 70; 51 % | 72; 49 % | 69; 48 % | **71; 43 %** | |
| Regions kept at 4 on the first day on which the bulletin leaves 4 (446) | 43 % | 35 % | 25 % | **18 %** | 0 |
| Tyrol: level 4 found; false alarms | 59; 36 % | 64; 36 % | 56; 36 % | **60; 29 %** | |
| Upper and Lower Austria: share at level 4 | 7.1 % | 4.6 % | 6.8 % | **5.7 %** | 2.1 % |
| the same: level 4 found; false alarms | 100; 71 % | 93; 58 % | 100; 69 % | **95; 65 %** | |

- **Step 1** halves the excess of level 4 at the northern rim (from 5.0 to 2.5 points) and keeps 93 % of the right days. It fails because the same level over all regions falls by slightly more than the allowed 0.5 points (Styria 0.596 to 0.556). By the protocol it is not adopted. **The rim stays wrong.** What was found stands as a hint: the straight line of the drift and the missing snow climate are part of the cause, and a correction has to leave Styria alone.
- **Step 2** corrects the days after a storm: 25 instead of 43 % of the regions stay at level 4 too long. The mean error two days after the last snow falls from 0.41 to 0.18 levels; on the first day it stays at 0.26.
- **Step 3** wins back what step 2 lost in Tyrol, no more: 60 % found against 59 % before both, so **Tyrol's lost days are not recovered** (68 % with the law before section 20). The gain is in false alarms there, 29 against 36 %.

Regions at level 4 (present law, adopted, bulletin):

| Day | All | Upper Austria (9) | Lower Austria (6) | Styria (27) | Tyrol (40) |
|---|---|---|---|---|---|
| 2 February 2022 | 89, 96, 92 | 9, 9, 8 | 3, 4, 1 | 11, 14, 15 | 33, 35, 34 |
| 4 February 2022 | 30, **0**, 0 | 6, 0, 0 | 1, 0, 0 | 3, 0, 0 | 7, 0, 0 |
| 4 February 2023 | 105, 108, 90 | 9, 9, 8 | 6, 6, 1 | 22, 24, 14 | 31, 32, 36 |
| 5 February 2023 | 68, 67, 68 | 9, 9, 3 | 5, 4, 0 | 15, 15, 14 | 17, 15, 36 |
| 3 December 2023 | 69, 59, 49 | 6, 6, 0 | 2, 4, 0 | 10, 10, 0 | 24, 16, 31 |
| 4 December 2023 | 40, **0**, 0 | 4, 0, 0 | 2, 0, 0 | 9, 0, 0 | 10, 0, 0 |
| 24 December 2023 | 81, 50, 16 | 5, 3, 3 | 6, 2, 3 | 17, 13, 10 | 26, 16, 0 |

Regions that reach level 4 in a winter: 96, 121 and 104 against 93, 107 and 89 in the bulletins; the present law had 89, 112 and 105. In the winter 2022/23 that is farther off than before.

**Limits of the test.** These winters have now been used three times, and the days after a storm were named as a fault because they were seen in them. The winters are kept out of every fit, but they are not blind. A blind test needs new winters: ratings of all states for January to May 2024 exist, the weather of the game ends in December 2023.

**In the game**, record 1994 to 2023, days per region and winter at levels 1 to 4: 54, 69, 54, 4.8 against 53, 69, 54, 4.9 with the law before; on average 103 regions reach level 4 in a winter, before 101. The level changes on 5.8 % of the region days. The Rust model gives the same levels as the script on all 769,720 region days.

## 23. Common trigger of damages: effect on campaigns

Passive campaigns of Austria from 1950 to 2100, seeds 1 to 3, switch `damage` off and on (`examples/avalanche_campaign.rs`). Player's units; every damage costs 0.4 million EUR. Mean of the three seeds:

| Period | Triggers, present | Common | Damages, present | Common | Cost, present, million EUR | Common |
|---|---|---|---|---|---|---|
| 1950 to 1974 | 8,504 | 8,715 | 42 | 44 | 16.9 | 17.5 |
| 1975 to 1999 | 12,126 | 13,322 | 63 | 74 | 25.1 | 29.7 |
| 2000 to 2024 | 9,473 | 9,809 | 49 | 54 | 19.7 | 21.5 |
| 2025 to 2049 | 10,813 | 11,412 | 62 | 66 | 24.8 | 26.4 |
| 2050 to 2074 | 7,480 | 8,048 | 32 | 36 | 12.7 | 14.3 |
| 2075 to 2099 | 7,920 | 8,460 | 43 | 47 | 17.2 | 18.8 |
| All, with 2100 | 56,584 | 60,139 (**+6 %**) | 291 | 321 (**+10 %**) | 117 | 129 |
| Seeds 1, 2, 3 | the same in each | 60,145, 60,135, 60,136 | 282, 307, 285 | 307, 339, 318 | 113, 123, 114 | 123, 136, 127 |

- The effect is small: 0.85 instead of 0.77 million EUR a year. The triggers explain 6 of the 10 % more damages; the rest is within the scatter of the draws.
- The seeds share the weather, so they show the scatter of the draws only, not of the climate.
- The campaigns ran with the law of section 20. The law of section 22 changes the level on 5.8 % of the region days and the days at level 3 or more hardly (59.1 against 58.8 per region and winter), so they were not repeated.

**Recommendation: leave the switch off.** The second criterion failed, and the gain is 2.4 points of the recorded events. What speaks for the rule is that no damage contradicts the map.

## 24. Blind test on January to April 2024: request for the weather, and protocol fixed before any data

**Why.** The winters from November 2021 to December 2023 have been compared three times (sections 20 and 22) and prove nothing more. The ratings of all states for January to April 2024 lie in the archive of the services and have never been opened for a comparison. What is missing is the weather of the game for these months: the package ends on 31 December 2023.

### Request to the owner

Needed once: a free account of the Copernicus Climate Data Store, its key in `~/.cdsapirc`, and the accepted licence of ERA5-Land. No other dataset needs a key.

| Item | Value |
|---|---|
| Dataset | `reanalysis-era5-land-timeseries` (hourly values of one grid node per request, the dataset of the package) |
| Variables | `2m_temperature`, `2m_dewpoint_temperature`, `total_precipitation`, `surface_solar_radiation_downwards`, `10m_u_component_of_wind`, `10m_v_component_of_wind`, `surface_pressure` |
| Area | 145 nodes between 46.4 and 48.2 degrees north and 9.6 and 16.2 degrees east, listed in `docs/research/avalanche-2024/nodes.txt`: the nodes of the package that touch a unit with release terrain |
| Dates | **2023-12-01 to 2024-05-31**. December is in the package as well and checks that the new files are the same data. May is part of the request of the coordinator; the levels end on 30 April |
| Format | NetCDF, as the service sends it (zipped, four files a node); the script unpacks it |
| Goes to | `data/raw/era5land/nodes-2024/<lat>_<lon>/`, a new folder: the country build must not find it |

In the main working copy, first the weather that needs a key, then SPARTACUS 2024 (open, CC BY 4.0, about 85 MB), also into a folder of its own:

```
uv run --project pipeline python -I pipeline/era5land_points.py data/processed/austria/units-50/labels data/raw/era5land/nodes-2024 \
    --dates 2023-12-01/2024-05-31 --nodes docs/research/avalanche-2024/nodes.txt --workers 4
uv run --project pipeline python -I pipeline/spartacus_download.py data/raw/spartacus/austria-2024 --full --years 2024-2024
```

145 requests; those for the whole record took about 2.5 minutes each, these are far shorter in time, but how long the queue lasts is not known. The first command can be started again after an interruption and skips what it has. The test can then run in any working copy that shares `data/raw` with the main one; the ratings lie in `upstream-avalanche` (elsewhere: `--ratings`).

### The test

```
cargo build --release -p upstream-cli -p upstream-godot --bins --example avalanche_hindcast
uv run --project pipeline python -I pipeline/avalanche_blind.py weather
uv run --project pipeline python -I pipeline/avalanche_blind.py test
```

`weather` builds the unit weather with the tools of the country build, runs the model from 1 September 2023 and stops when the December differs from the package, when the levels of November and December 2023 differ from the frozen ones, or when the model does not have the frozen law. It opens no rating. `test` prints the verdicts, once.

**Frozen** in `docs/research/avalanche-2024/`, hashes in the script: `laws.json` (three laws, below), `reference.csv` (levels of November and December 2023), and the hash of the 121 rating files of 1 January to 30 April 2024. The files themselves are not in the repository, because the services besides Tyrol give no licence for it. They lie in `data/logs/avalanche/raw/eaws-ratings/` of the working copy `upstream-avalanche`; the address of each is `https://static.avalanche.report/eaws_bulletins/<date>/<date>.ratings.json`. If the model has changed by then, the test runs from the commit of this protocol.

**The laws**

1. *Before:* the law of section 20.
2. *Merged:* the law in the region table (section 22, steps 2 and 3).
3. *Candidate for the northern rim, the only one:* step 1 of section 22 as it was, on top of the merged law. Both drift features x become x / (1 + x); two more features, the snowfall of three days divided by its mean yearly maximum in the region (November to April 1994 to 2020), and the root of it. All weights and the law of level 4 fitted again on Tyrol 1994 to 2020, limits from Tyrol 2006 to 2020. It was not compared with any rating after 2020. In Tyrol with winters left out it has the same level on 62.3 % (merged 62.0 %). A look at the other services of 2011/12 to 2014/15 says what to expect: level 4 at the rim on 4.9 instead of 5.8 % (bulletins 2.8 %), but in Styria on 3.2 instead of 2.6 % (2.8 %). The excess at the rim falls there by 30 %, less than the third asked for below, and 60 % of the days are found, so **a failure is likely**. It is tested all the same because a second candidate, made after the first had failed, would be a choice by the test.

**Criteria.** Region days with a rating, January to April 2024.

*Merged against before.* Confirmed when all hold: the same level at most 0.5 points lower; false alarms at level 4 not more; days at level 4 found at most 3 points fewer; on the first day on which the bulletin leaves level 4, at least 3 points fewer regions kept at it.

*Candidate against merged.* It replaces the merged law when all hold:

1. Upper and Lower Austria together: the distance of the share at level 4 from that of the bulletins falls by at least a third, and falls in at least 90 % of 2,000 samples of five-day blocks.
2. There, at least 80 % of the bulletins' days at level 4 are found.
3. All regions: the same level at most 0.5 points lower, and at most 3 points fewer days at level 4 found.
4. Styria, which spoiled the first test: the same level at most 1 point lower.

*Not judged* is a criterion with too little to count: fewer than 100 region days at level 4 in all bulletins, fewer than 15 at the rim, fewer than 50 regions that leave level 4, or an excess at the rim of at most 0.5 points. One failed criterion decides; without a failure, one that could not be judged leaves the verdict open, and the present law stays.

**What it can and cannot show.** One half winter, without the early winter in which the older law was worst. The days are not independent: a few storms decide. A verdict holds for these months, and the figures by state are printed for information only.

**Rehearsal**, with weather that is already in the package: the same commands for January to May 2023, from the 145 nodes cut to these months. The weather of the 446 units with SPARTACUS and release terrain agrees with the package to the last bit on 180 days; the frozen law gives the levels of the model on all 25,340 region days. Against the levels from the full package 67 region days differ (0.3 %), nearly all in three regions on the border with 20 to 42 % of their terrain in units abroad, which take the scaled reanalysis here. No rating was read. The verdicts are checked on invented records (`pipeline/tests/test_avalanche_blind.py`).

**Canton of Bern** (section 18): one more try on 2026-12-26, no connection after 133 s. The frozen test is still open.

### Before the test: what changed since the protocol (written before any rating of 2024 was read)

The weather of ERA5-Land and SPARTACUS for 2024 has arrived as requested. Since the protocol (97bec787) the package has got corrected temperatures: units that SPARTACUS covers in part, and all units abroad, are moved to the height of the unit (validation 2026-12-26-11). Precipitation is identical. That touches two checks of the frozen script. The December of the new weather would differ from the package, because the script builds the weather without the correction, and the levels of November and December 2023 would differ from the frozen ones. In both cases the script stops, as intended.

| | Fixed by the protocol | Not fixed |
|---|---|---|
| Laws, criteria, thresholds, ratings, period | yes, by hash or in the script | |
| Weather and model | "If the model has changed by then, the test runs from the commit of this protocol": the uncorrected weather, with the frozen levels of November and December 2023 as proof | a run on the corrected weather is not foreseen |
| The old package | | that it no longer lies in the working copies; it is rebuilt from the raw data with the program of 97bec787 and accepted only when the frozen levels come out without a difference |

**The verdict comes from the first run:**

1. *Frozen run.* Script, model and laws of 97bec787, weather without the correction. This is the test.
2. *Second run, for information.* The same laws and criteria on the weather of the game as it is now. The monthly shift of the temperatures, new package minus old, is added to the units with SPARTACUS; the units abroad (0.9 % of the release terrain) stay as in the first run. It decides nothing. Where it differs from the first, both are reported.

Whatever comes out, no law is changed in this round, and the winter 2023/24 is spent as a test.

### Results

**Law of section 22: undecided. Candidate for the northern rim: not confirmed.** Run once, on 2026-12-26. The old package was not rebuilt after all: main holds a copy from before the correction (`data/backup-before-forcing-fix-2026-12-26/export-austria`), and with it all checks of the frozen script pass: December 2023 agrees in 446 units on 29 days without a difference, the levels of November and December 2023 on all 8,540 region days, the frozen law on all 25,480.

15,893 region days with a rating. The high levels were rare: the bulletins have 81 region days at level 4, against 942 from November 2021 to December 2023, and none in Upper and Lower Austria, Styria or Vorarlberg. So six of the ten criteria could not be judged: three ask for 100 days at level 4, three for level 4 at the rim.

| Merged against the law before | Before | Merged | Criterion | |
|---|---|---|---|---|
| Same level | 54.9 % (8,722 days) | 54.9 % (8,723 days) | at most 0.5 points lower | met |
| False alarms at level 4 | 75 % (83 of 110) | 69 % (54 of 78) | not more; needs 100 days at level 4 | not judged |
| Days at level 4 found | 33 % (27 of 81) | 30 % (24 of 81) | at most 3 points fewer; needs 100 | not judged; **would have failed** (3.7 points) |
| Regions kept at 4 on the first day on which the bulletin leaves it (60) | 47 % | 15 % | at least 3 points fewer | met |

| Candidate against merged | Merged | Candidate | Criterion | |
|---|---|---|---|---|
| Rim: distance of the share at level 4 from the bulletins | 0.2 points | 0.3 points | a third smaller; needs an excess above 0.5 points | not judged |
| the same in the samples | | nearer in 0 % | at least 90 % | not judged |
| Rim: days at level 4 found | | | at least 80 %; needs 15 days | not judged, there were none |
| All regions, same level | 54.9 % | 52.8 % | at most 0.5 points lower | **failed** |
| All regions, days at level 4 found | 30 % | 32 % | at most 3 points fewer; needs 100 | not judged |
| Styria, same level | 54.8 % | 50.8 % | at most 1 point lower | **failed** |

**What it says**

- *After a storm* the law of section 22 is better on data never seen: 15 instead of 47 % of the regions stay at level 4 too long. This is the only improvement of section 22 that is confirmed.
- *The same level* is no better than before: one region day of 15,893. The gain of 0.3 points in section 22 was not found again.
- *Level 4* has the right frequency (0.5 % in both) on the wrong days and regions: 24 of 81 found.
- *The rim* shows no excess of level 4 in this half winter (about 3 region days in the model, none in the bulletins). The fault of section 22 can be neither confirmed nor denied, and the candidate is refuted by what it does elsewhere.
- *Level 3 is too frequent:* levels 1 to 4 on 24, 51, 25 and 0.5 % of the region days, in the bulletins 26, 59, 15 and 0.5 %. Not part of the protocol, seen afterwards. April is worst (same level 44 %, March 65 %).

| By state, merged | Region days | Same level | At level 4: model; bulletin |
|---|---|---|---|
| Carinthia | 3,353 | 52.7 % | 0.9; 0.7 % |
| Lower Austria | 382 | 66.5 % | 0.3; 0 % |
| Upper Austria | 880 | 48.9 % | 0.2; 0 % |
| Salzburg | 2,497 | 57.8 % | 0.3; 0.5 % |
| Styria | 2,854 | 54.8 % | 0.0; 0 % |
| Tyrol | 4,840 | 54.0 % | 0.7; 0.9 % |
| Vorarlberg | 1,087 | 59.8 % | 0.2; 0 % |

**Second run, corrected weather, for information.** The same verdicts, criterion by criterion. 118 of 16,940 levels differ (0.7 %). Same level: before 54.6, merged 54.7, candidate 52.5 %. Merged: 30 % of the days at level 4 found, 70 % false alarms, 18 % of the regions kept too long (before 47 %). In 2023 the correction is a constant shift by unit and month, so the way of the second run is exact for the units with SPARTACUS.

**Decision.** By the protocol the present law stays. No law is changed in this round. The winter 2023/24 is spent as a test.

**The candidate for the northern rim is dropped for good** (decision of 2026-12-26). It failed twice on ratings that it had not seen: in section 22 by the same level over all regions, here by the same level over all regions and in Styria. It never was in the game, neither in the Rust model nor as an option of the region tables, so no level and no save changes. Its features and its judgement were removed from `pipeline/avalanche_blind.py`; the script of the test is that of commit 916d4796, and the frozen `laws.json` keeps the candidate as a record. The excess of level 4 in Lower and Upper Austria (5.7 against 2.1 % of the region days from November 2021 to December 2023) stays as a known limit.

## 25. Level 3 too frequent, level 4 on the wrong days: data of winter 2024/25 and protocol fixed before any fit

Status: done on 2026-12-27. **Both steps failed the test; the present law stays.** Protocol accepted by the coordinator on that day; fit on Tyrol only, one request for both winters.

### What is known, from winters that are spent

The law of the game against the bulletins, November 2021 to December 2023 (levels before the correction of the temperatures) and January to April 2024 (levels of the frozen run). No fit.

| | Region days | Level 3 or 4: model; bulletin | Bulletin 2, model 3 | Bulletin 3, model 3 |
|---|---|---|---|---|
| Nov 2021 to Dec 2023, all | 37,371 | 32; 24 % | 28 % | 67 % |
| the same, Tyrol | 10,960 | 39; 36 % | 28 % | 63 % |
| the same, Salzburg | 5,852 | 40; 21 % | 36 % | 78 % |
| the same, Carinthia | 7,451 | 25; 15 % | 26 % | 72 % |
| the same, Styria | 7,104 | 22; 13 % | 22 % | 72 % |
| Jan to Apr 2024, all | 15,893 | 26; 15 % | 27 % | 55 % |
| the same, Tyrol | 4,840 | 34; 22 % | 32 % | 52 % |

- **The excess of level 3 is not new.** It was there in the winters before, 8.7 points, and is 10.4 points in 2024. More than a quarter of the days at level 2 are given level 3.
- **It is larger outside Tyrol**, where the law was not fitted, except in 2024. In Vorarlberg the model had less of level 3 and 4 than the bulletins until 2023. A limit moved on Tyrol alone can therefore correct only a part of it.
- **It is not a fault of April.** The largest excess is in January 2024 (42 against 16 %) and April 2022 (23 against 2 %); in April 2023 and 2024 the shares nearly agree although the days do not.
- **Level 4:** all 57 days missed in 2024 have level 3 in the model. On 22 of them the model gives level 4 one day later, on none one day earlier. All 22 belong to one storm: on 23 February 2024 the bulletins have 39 regions at level 4 and the model 2, a day later both have 28. In the winters before there is no such delay (of 274 missed days, 56 a day later and 48 a day earlier). The delay is a hint from one storm, not a finding.

### Data of the winter 2024/25

| | State on 2026-12-26 |
|---|---|
| Ratings, 1 November 2024 to 30 April 2025 | **complete:** 181 of 181 daily files, all seven services. About 18,100 region days have a rating, none of them in November. By state: Tyrol 5,800, Carinthia 3,595, Salzburg 3,093, Styria 2,871, Vorarlberg 1,297, Upper Austria 1,088, Lower Austria 364. The region codes are those of 2024 but for one in Upper Austria (AT-04-09), which has no rating of its own any more |
| SPARTACUS 2025 and 2026 | on the server (HEAD requests only) |
| ERA5-Land, hourly at single nodes | the catalogue gives the period from 1950 to December 2026; needs the key |
| Weather of January to May 2024 | already in main (`nodes-2024`, `austria-2024`) |
| Winter 2025/26 | also on the server, by samples of six days; not downloaded |

*How the ratings were checked.* The 181 files were downloaded to `data/logs/avalanche/raw/eaws-ratings-2025/` of the working copy `upstream-avalanche`, and a script counted for which regions an entry exists. It had to open the files for that; it printed no level and stored none. The hash of the files (SHA-256 over the lines `<date> <SHA-256 of the file>`) is `4c3b32425788cfb743ba8f6dbc29bfea87962c91ca20ea340f2d68cd84774ebb`. One file of this winter, 14 January 2025, had been downloaded earlier as an example for the region codes; it was not compared with the model.

**Commands**, in the main working copy. Each needs to run once. One request covers both winters, because the rule below may need the second. May 2024 is in `nodes-2024` as well and checks that the data are the same.

```
uv run --project pipeline python -I pipeline/era5land_points.py data/processed/austria/units-50/labels data/raw/era5land/nodes-2026 \
    --dates 2024-05-01/2026-05-31 --nodes docs/research/avalanche-2024/nodes.txt --workers 4
uv run --project pipeline python -I pipeline/spartacus_download.py data/raw/spartacus/austria-2026 --full --years 2025-2026
```

### What may be fitted, and on what

- **Fit: Tyrol only**, 1994 to 2020 as before and now also November 2021 to April 2024. The licence allows no more: the ratings of the other services are excluded from the open licence of the page and are marked "not to be shipped or used for a fit" in `CREDITS.md`.
- **The other services, November 2021 to April 2024: for the diagnosis above only.** They choose no variant and set no limit.
- **Test: all services, winter 2024/25.** No part of it is used for a fit or a choice.
- The weather is that of the game with corrected temperatures, in the fit and in the test. The weather of January 2024 to the end of the test is built with the same correction. As a check, the new weather has to agree with the package in December 2023, and the present law has to give the levels of the game there.

### The two steps

Each has few variants, fixed here. **Choice:** each of the three winters 2021/22 to 2023/24 is left out in turn, Tyrol only; the variant with the most region days at the same level in the winters left out wins. A step in which no variant beats the present law there is given up without a test.

*Step A, level 3.*

1. The limits between levels 1, 2 and 3 set anew by the shares in Tyrol from November 2021 to April 2024; weights as they are.
2. The same, by the shares from 2006 to 2020 and November 2021 to April 2024 together.
3. Weights fitted again with the added winters, limits as in 2.

*Step B, level 4*, on top of A if A was not given up. Only the law of its own for level 4 changes; its limit is set by the share of level 4 in Tyrol, 2006 to 2020 and the added winters.

1. The weights of this law fitted again with the added winters.
2. The same with one more feature, the root of the snowfall of the next day (the bulletin is a forecast and may name a storm a day ahead). For B the variant with more days at level 4 found in the winters left out wins, if its share of false alarms is not higher than now.

If B2 wins and passes, the level of a day would need the weather of the next. How the last day of a season gets it has to be settled before it enters the game.

### Test, once

Frozen by commit before it: the chosen laws, their hashes, the script with the criteria, and the hash of the ratings above.

**Period.** 1 November 2024 to 30 April 2025. The script first counts, without the model, the region days at level 4 in the bulletins. If there are fewer than 60, or if they lie on fewer than 4 days, the winter 2025/26 is added to the period for all criteria. Only this count decides, before any level of the model is compared, and there is no second extension. If the winter 2025/26 is not needed, it stays unseen for a later test.

*Step A against the present law.* It passes when all hold:

| | Criterion | Judged with at least |
|---|---|---|
| A1 | Level 3 or 4: distance of the share from that of the bulletins falls by at least a third | an excess of 2 points with the present law |
| A2 | The distance falls in at least 90 % of 2,000 samples of five-day blocks | the same |
| A3 | Same level, all regions: at least 1 point more | 5,000 region days |
| A4 | Days at level 3 or 4 in the bulletins that the model has at 3 or 4: at most 5 points fewer | 500 such days |
| A5 | Same level in no state more than 1 point lower | states with 1,000 region days |

*Step B against the law before it (A if A passes, else the present law).* It passes when all hold:

| | Criterion | Judged with at least |
|---|---|---|
| B1 | Days at level 4 found: at least 5 points more | 60 region days at level 4 on 4 days |
| B2 | More of them found in at least 80 % of the samples of five-day blocks | the same |
| B3 | False alarms at level 4: share not higher | the same, and 30 region days at level 4 in the model |
| B4 | Regions kept at 4 on the first day on which the bulletin leaves it: at most 3 points more | 30 such regions |
| B5 | Same level, all regions: at most 0.5 points lower | 5,000 region days |

A failed criterion fails the step; without a failure, one that could not be judged leaves the step open, and the law before it stays. If A fails, B is tested on the present law; both versions of B are therefore frozen beforehand. The steps are judged apart, so a winter without level 4 can still decide A.

**How many criteria can be judged.** In the last test six of ten could not. Expected now, from the counts of the ratings and the shares of the spent winters: about 2,700 to 4,300 region days at level 3 or 4 (15 to 24 % of 18,100), so A1 to A5 can all be judged unless the present law has no excess; that would be an answer as well. For level 4, 0.5 to 2.5 % would be 90 to 450 region days; the limit falls from 100 to 60 days, and the second winter is the reserve. No criterion looks at Lower and Upper Austria alone. The lower limit has a price: 60 region days on 4 days are one or two storms, and B1 then rests on them. B2 is there for that reason.

**What to expect.** A can fail at A1, because Tyrol has the smaller part of the excess. If it does, the excess outside Tyrol cannot be corrected without ratings that the licence keeps out of a fit. B is the weaker attempt: its cause is not known, and the delay was seen in one storm.

### Details fixed with the script, before the fit

The protocol leaves these open; `pipeline/avalanche_blind.py` fixes them.

- *Weather.* The package to December 2023, `nodes-2024` from January 2024, `nodes-2026` from 20 May 2024. Units that SPARTACUS covers in part get the height correction of the package: the gradients are those of 1961 to 1990, as in the country build. Units abroad (0.9 % of the release terrain) take the reanalysis, scaled to the nearest unit with SPARTACUS over the years of the new files. The step stops when a unit with SPARTACUS differs from the package in December 2023 by more than 0.01 in any variable, or when more than 1 % of the levels of that month change with the new weather. The fit reads a folder that ends in May 2024.
- *Fit.* The mean and the standard deviation of the features stay those of the present law. "The added winters" are 2021/22, 2022/23 and 2023/24 to April; Tyrol has no record for 2020/21 in this fit, as before. For a winter left out, the limits and the weights come from the other data only. The present law was fitted to 2020, so all three winters are left out for it as well.
- *Choice.* Same level and found days are counted over the three winters together. With equal counts the variant named first wins. For step B a variant has to find more days at level 4 than the present law with a share of false alarms that is not higher.
- *Snowfall of the next day.* The model has no snow in May, so 30 April counts as a day before none.
- *Test.* The limits of B1 to B3 count the region days that also have a level of the model. B3 needs 30 region days at level 4 in both laws. The blocks of the samples start on 1 November of each season, and a sample draws as many blocks as there are. The law of level 4 does not depend on the other limits, so "B on A" is the same law of level 4 with the first law of A.

### Fit and choice, frozen before the test

Fitted on 2026-12-27 on Tyrol only (1994 to 2020 and November 2021 to April 2024). The weather after the package agrees with it in December 2023 without a difference (446 units, 29 days), and the two new pieces agree in May 2024 as well; 38 of 4,200 levels of that month change (0.9 %), by the units abroad. The present law gives the levels of the model on all 786,660 region days from 1993 to April 2024.

Tyrol, each of the three winters left out in turn, 15,800 region days, 470 of them at level 4 (bulletin: level 3 or 4 on 31.4 %, level 4 on 3.0 %):

| | Same level | Level 3 or 4 | Level 4 | Days at level 4 found | False alarms at 4 |
|---|---|---|---|---|---|
| Present law | 56.08 % | 37.6 % | 2.5 % | 57.9 % | 30.4 % |
| A1, limits from the added winters | 54.04 % | 31.3 % | | | |
| A2, limits from 2006 on | 55.98 % | 36.8 % | | | |
| **A3**, weights and limits | **56.11 %** | 37.1 % | | | |
| B1, level 4 fitted again | 56.09 % | | 2.5 % | 59.4 % | 30.6 % |
| **B2**, and the snowfall of the next day | 56.10 % | | 2.5 % | **59.1 %** | **30.3 %** |

By the rule **A3** and **B2** go to the test. B1 finds more days but has more false alarms than the present law. **Both gains are next to nothing:** 0.03 points of the same level are about 5 region days, and 1.3 points of the days found are 6. A3 takes away 0.4 of the 6.1 points of excess at level 3 or 4 in Tyrol. A1, which removes the excess there, loses 2 points of the same level. So A is likely to fail at A1, and B at B1.

Frozen in `docs/research/avalanche-2025/laws.json` (SHA-256 `8606e0c344f0574473c962d041241c730072005c1ec66ff3c017c932f92c5c82`, checked by the script): the present law, A3, B2 on the present law and B2 on A3. The hash of the ratings of the winter 2024/25 stands above and in the script. No level after April 2024 was printed or compared until this commit.

### Results

**Both steps failed. The present law stays.** Run once, on 2026-12-27, after the freeze in commit ff63c698. The bulletins of the winter 2024/25 have 87 region days at level 4 on 8 days, so the winter 2025/26 was not needed: its ratings were not downloaded, and it stays unseen for a later test. 18,108 region days with a rating. All ten criteria could be judged. The present law gives the levels of the model on all 25,340 region days of the winter.

| Step A (A3) against the present law | Present | A3 | Asked for | Result |
|---|---|---|---|---|
| A1 Share at level 3 or 4, distance from the bulletins (10.7 %) | 10.2 points | 9.8 points | at most 6.8 | **failed** |
| A2 Distance smaller in the samples | | 98 % | at least 90 % | met |
| A3 Same level | 57.8 % (10,472) | 58.2 % (10,544) | at least 1 point more | **failed** (0.4) |
| A4 Days at level 3 or 4 found | 69.4 % (1,349 of 1,944) | 68.7 % (1,335) | at most 5 points fewer | met |
| A5 Same level by state, worst | | Vorarlberg, 0.9 points lower | at most 1 point lower | met |

| Step B (B2) against the present law | Present | B2 | Asked for | Result |
|---|---|---|---|---|
| B1 Days at level 4 found | 47 % (41 of 87) | 56 % (49 of 87) | at least 5 points more | met |
| B2 More of them in the samples | | 86 % | at least 80 % | met |
| B3 False alarms at level 4 | 59.4 % (60 of 101) | 59.8 % (73 of 122) | not higher | **failed** (0.4 points) |
| B4 Regions kept at 4 on the first day on which the bulletin leaves it (60) | 1.7 % | 1.7 % | at most 3 points more | met |
| B5 Same level | 57.8 % | 57.8 % | at most 0.5 points lower | met |

**What it says**

- *Level 3 is still far too frequent.* The model has level 3 or 4 on 21.0 % of the region days, the bulletins on 10.7 %. The bulletins gave these levels more rarely than from November 2021 to December 2023 (24 %) and from January to April 2024 (15 %), and the model did not follow far enough. The excess is in every state: Tyrol 27 against 16 %, Salzburg 25 against 9 %, Upper Austria 21 against 5 %, Styria 11 against 2 %. By month it is largest in December (38 against 16 %) and January (30 against 14 %); in April the model has less (7.5 against 12.7 %).
- *Tyrol alone does not hold the correction.* Fitting the weights again takes away 4 % of the distance where a third was asked for. This was expected: with winters left out A3 gained next to nothing in Tyrol as well.
- *The snowfall of the next day finds more of level 4 and pays for it.* 8 more days found, 13 more false alarms. Nearly all of it is one storm: on 28 January 2025 the bulletins have 22 regions at level 4, the present law 52 and B2 62; on 29 January 31, 18 and 26, of them right 15 and 20. The share of false alarms misses the criterion by two region days, so B is close to the line; but the gain rests on one storm as well, and by the protocol the step has failed.
- *The present law on a winter never seen:* the same level on 57.8 %, 47 % of the days at level 4 found, 59 % false alarms, level 4 on 0.6 % of the region days (bulletins 0.5 %). After the storms the level falls in time: 1 of 60 regions is kept at level 4 on the first day on which the bulletin leaves it.

| By state, present law | Region days | Same level | Level 3 or 4: model; bulletin | Level 4: model; bulletin |
|---|---|---|---|---|
| Carinthia | 3,595 | 64.1 % | 16; 12 % | 0.5; 0.4 % |
| Lower Austria | 364 | 70.9 % | 11; 0 % | 0.5; 0 % |
| Upper Austria | 1,088 | 50.9 % | 21; 5 % | 0.4; 0 % |
| Salzburg | 3,093 | 51.9 % | 25; 9 % | 0.5; 0.5 % |
| Styria | 2,871 | 66.8 % | 11; 2 % | 0.0; 0 % |
| Tyrol | 5,800 | 53.1 % | 27; 16 % | 0.9; 0.9 % |
| Vorarlberg | 1,297 | 58.1 % | 24; 16 % | 0.6; 0.3 % |

**Decision.** By the protocol no law changes. The winter 2024/25 is spent as a test. The excess of level 3 is a known limit; a correction fitted on Tyrol alone did not work, and the ratings of the other services are kept out of a fit by their licence. The snowfall of the next day is the only lead for level 4. It would need a test on the winter 2025/26 with a protocol of its own, and an answer to where the game takes the next day from at the end of a season.

## 26. Level 3 too frequent: which input drives it (diagnosis on spent winters, nothing fitted)

Status: 2026-12-27. Data: November 2021 to April 2025, November to April, 71,372 region days with a rating, all of them spent (sections 20 to 25). Present law, weather of section 25. The ratings of the services besides Tyrol are used to look, not to fit. The winter 2025/26 was not opened. The elevation ranges and aspects come from the full bulletins of all seven services (`static.avalanche.report/eaws_bulletins/<date>/<date>-<state>.json`, offline only); they were found for every region day, with the same highest level as in the rating files.

**Finding.** Small and moderate snowfalls drive it, in all states alike. About 10 mm of new snow are enough to lift a usual day at level 2 to level 3. In Tyrol these false days are partly balanced by days at level 3 without new snow, which the model misses; outside Tyrol there are few such days, so the same error shows as an excess. Neither the elevation, nor the aspect, nor the weather nodes, nor the border explain it. Drift adds to it in Upper and Lower Austria and Styria.

### False and missed days

"False": model 3 or 4, bulletin 1 or 2. "Missed": the reverse. The excess is their difference. Shares of all region days; the last column is the share of the days at level 2 to which the model gives 3 or 4.

| | Region days | Model 3 or 4 | Bulletin 3 or 4 | False | Missed | Bulletin 2, model 3 or 4 |
|---|---|---|---|---|---|---|
| Tyrol | 21,600 | 34.7 % | 27.3 % | 16.5 % | 9.1 % | 28.7 % |
| Vorarlberg | 4,782 | 34.1 % | 31.3 % | 13.1 % | 10.4 % | 23.7 % |
| Salzburg | 11,442 | 33.1 % | 16.7 % | 19.6 % | 3.2 % | 31.9 % |
| Carinthia | 14,399 | 22.2 % | 14.2 % | 12.2 % | 4.2 % | 23.4 % |
| Styria | 12,829 | 17.6 % | 9.0 % | 10.2 % | 1.6 % | 21.4 % |
| Upper Austria | 4,229 | 30.5 % | 12.8 % | 19.2 % | 1.6 % | 32.9 % |
| Lower Austria | 2,091 | 16.8 % | 8.1 % | 10.4 % | 1.7 % | 26.7 % |
| All besides Tyrol | 49,772 | 25.1 % | 14.7 % | 14.0 % | 3.6 % | 26.2 % |

- **There are not more false days outside Tyrol but fewer** (14.0 against 16.5 %; difference -4.2 to -1.1 points in 90 % of 2,000 samples of five-day blocks). What differs is the missed days (3.6 against 9.1 %; -7.5 to -3.6 points). It holds in each of the four winters.
- The limits of the law were set so that false and missed days balance in Tyrol, 12.8 % each in 2006 to 2020. Where a region has few missed days, the same limits must give an excess. This is why limits and weights fitted on Tyrol do not remove it.
- In Tyrol 90 % of the missed days have less than 5 mm of new snow in three days. Their first problem in the bulletin is an old weak layer (38 %) or wet snow (36 %); 52 % of the missed days fall in March and April.

### Inputs

Bulletin 2 and model 3 (9,276 region days) against 2 in both (19,915). Means; in brackets the days with 3 in both. The contribution is the difference of the score of the law between the first two groups; the limit between 2 and 3 lies 0.90 above the median of the days with 2 in both.

| State | New snow in 3 days, mm | Drifted snow in 3 days, mm | Air temperature, °C | Its change in 3 days, K | Weak-layer measure (log) |
|---|---|---|---|---|---|
| Tyrol | 11.7; 1.8 (17.3) | 1.3; 0.5 (2.1) | -3.6; -0.7 (-3.7) | -1.5; 0.8 (-0.7) | -1.12; -1.27 (-0.99) |
| Vorarlberg | 13.5; 2.6 (21.9) | 1.5; 0.6 (1.4) | -1.5; 0.5 (-2.8) | -0.6; 0.9 (-1.6) | -1.87; -1.83 (-1.59) |
| Salzburg | 11.7; 2.2 (18.7) | 1.8; 0.6 (4.2) | -3.2; -0.2 (-3.6) | -1.4; 0.8 (-0.6) | -1.17; -1.45 (-1.13) |
| Carinthia | 13.4; 2.4 (19.8) | 1.6; 0.3 (2.6) | -3.0; -0.3 (-3.5) | -1.5; 0.7 (-0.7) | -1.03; -1.32 (-1.00) |
| Styria | 12.8; 3.2 (21.0) | 5.3; 1.5 (10.6) | -2.4; -0.6 (-2.7) | -1.0; 0.3 (-0.4) | -1.49; -1.74 (-1.43) |
| Upper Austria | 12.4; 3.4 (23.8) | 5.5; 1.4 (13.1) | -1.9; 0.4 (-2.0) | -0.9; 0.6 (-0.3) | -2.04; -2.29 (-1.99) |
| Lower Austria | 16.3; 6.7 (26.3) | 21.8; 7.7 (31.8) | -1.6; -1.2 (-2.2) | 0.4; -0.7 (-0.9) | -2.19; -2.65 (-2.43) |

| Contribution to the score | New snow | Drift | Stability | Weak layer | Warmth and wetness | Depth | All |
|---|---|---|---|---|---|---|---|
| Tyrol | 1.53 | 0.13 | 0.16 | 0.09 | 0.00 | -0.18 | 1.75 |
| Vorarlberg | 1.62 | 0.14 | 0.24 | -0.03 | 0.08 | -0.17 | 1.90 |
| Salzburg | 1.44 | 0.19 | 0.14 | 0.17 | 0.03 | -0.18 | 1.79 |
| Carinthia | 1.48 | 0.17 | 0.18 | 0.17 | 0.06 | -0.24 | 1.84 |
| Styria | 1.35 | 0.33 | 0.14 | 0.15 | 0.07 | -0.26 | 1.80 |
| Upper Austria | 1.33 | 0.41 | 0.13 | 0.15 | 0.08 | -0.18 | 1.94 |
| Lower Austria (139 days) | 0.93 | 0.67 | 0.22 | 0.27 | 0.14 | -0.12 | 2.14 |

| Month, all states | New snow in 3 days, mm | Drifted snow, mm | Air temperature, °C | Weak-layer measure | Share of new snow in the difference of the score | Days |
|---|---|---|---|---|---|---|
| November | 15.8; 6.1 | 4.2; 2.8 | -6.2; -5.9 | -2.15; -2.36 | 0.91 of 1.64 | 93 |
| December | 14.5; 2.7 | 3.3; 1.1 | -3.5; -1.8 | -0.93; -1.03 | 1.66 of 1.90 | 1,990 |
| January | 11.4; 2.2 | 2.9; 1.0 | -4.1; -3.8 | -1.07; -1.12 | 1.37 of 1.81 | 2,517 |
| February | 10.8; 1.9 | 3.1; 0.6 | -3.4; -1.1 | -0.96; -1.06 | 1.34 of 1.65 | 1,524 |
| March | 11.6; 2.4 | 1.6; 0.5 | -1.1; 1.4 | -1.38; -1.67 | 1.46 of 1.76 | 1,410 |
| April | 13.0; 2.5 | 1.4; 0.5 | -1.7; 2.8 | -2.17; -2.32 | 1.56 of 1.84 | 1,742 |

- **New snow makes 81 % of the difference**, in every month from December on at least three quarters. Two groups that are split by the score always differ most in the feature with the largest weights, so this alone proves little. The next table does not have this fault: it compares model and bulletin at the same snowfall.
- The days are colder and follow a cooling. That belongs to the snowfall: the right days at level 3 are as cold. The law does not read the air temperature.
- The weak-layer measure hardly differs. It does not drive the excess.

| New snow in 3 days, mm | below 1 | 1 to 5 | 5 to 10 | 10 to 20 | 20 to 40 | above 40 |
|---|---|---|---|---|---|---|
| Level 3 or 4, Tyrol since 2021: model; bulletin | 2; 13 % | 23; 22 % | **62; 25 %** | **91; 45 %** | 99; 71 % | 100; 98 % |
| Salzburg | 1; 5 % | 20; 8 % | **58; 17 %** | **88; 31 %** | 98; 62 % | 100; 95 % |
| Carinthia | 1; 4 % | 18; 11 % | **49; 22 %** | **77; 37 %** | 94; 54 % | 97; 87 % |
| Styria | 1; 1 % | 11; 4 % | **39; 13 %** | **66; 24 %** | 91; 55 % | 98; 91 % |
| Upper Austria | 1; 1 % | 14; 5 % | **52; 6 %** | **78; 28 %** | 99; 54 % | 100; 90 % |
| Tyrol, winters 2006 to 2020 (fitted) | 6; 25 % | 37; 39 % | 77; 52 % | 94; 70 % | 99; 88 % | 100; 97 % |

- **64 % of the region days with bulletin 2 and model 3 have 5 to 20 mm in three days**, 17 % more, 19 % less. In the model the step from 2 to 3 is nearly complete between 5 and 20 mm; the bulletins reach the same share only above 40 mm. A snowfall of 5 mm on one day adds 0.63 to the score, 10 mm add 0.94, and 0.90 are needed. The roots of the snowfall, three days and each day, make the first millimetres count most.
- **The bulletins of Tyrol themselves give level 3 less often at the same snowfall than in the winters of the fit**: at 5 to 10 mm 25 instead of 52 %. Whether practice, snow or both changed cannot be told from these data. It explains why the excess was also there in Tyrol (7.4 points).
- At the same score the other services give level 3 less often than Tyrol: if their days were rated as in Tyrol, 16 to 26 % of them would be at level 3 or 4 against 8 to 17 % in the bulletins (Vorarlberg the other way round, 27 against 31 %). This is **not a jump at the state border**: neighbouring regions on both sides have nearly the same shares in the bulletins (Tyrol and Salzburg 23 and 20 %, 15 pairs; Salzburg and Upper Austria 11 and 14 %; Salzburg and Carinthia 24 and 24 %). In Tyrol itself the bulletins fall from west to east, 31, 29 and 22 %, and the model gives 36, 36 and 32 %. So it looks like a difference of the snow climate, with old weak layers in the inner Alps, and not like habits of single services.
- Drift: on days with 2 in both the western and southern states have 0.3 to 0.6 mm in three days, Styria 1.5, Upper Austria 1.4, Lower Austria 7.7. It adds 0.3 to 0.7 to the score on the false days there, against 0.13 in Tyrol. This is the cause that section 22 found for level 4; for level 3 it is the smaller part.

### Elevation bands and aspects

The level of the model is one value over the release terrain of a region above 1,000 m, all bands and aspects weighted by area. The bulletins give a height above which the highest level holds. "Treeline" is taken as 1,800 m (an assumption; it is the most frequent entry, so the medians depend on it).

| | Bulletin 2, model 3: Tyrol; others | Bulletin 2, model 2 | Bulletin 3, model 3 |
|---|---|---|---|
| Bulletin gives a lower bound | 74; 79 % | 57; 70 % | 87; 94 % |
| Median of the bound | 2,000; 1,800 m | 2,200; 1,800 m | 1,800; 1,800 m |
| Release terrain above the bound | 58; 43 % | 63; 47 % | 54; 34 % |
| Band named by the model lies below the bound | 31; 48 % | 28; 44 % | 41; 58 % |
| Aspect named by the model is listed; share expected for a random aspect | 74; 76 % (71; 75 %) | 74; 75 % (71; 73 %) | 82; 78 % (81; 78 %) |

- Outside Tyrol more than half of the terrain from which the level is taken lies below the range of the bulletin. But that is so on right days as well, and on days at level 3 in both even more. It does not tell false from right days.
- **Taking only the terrain above the bound makes it worse.** The present law on the cells above the bound of the day gives level 3 or 4 on 36.6 % instead of 28.0 % of the region days (bulletins 18.5 %), and on 42 instead of 27 % of the days at level 2; the same level falls from 56.3 to 51.8 %. More snow and wind lie higher up. The law was fitted on whole regions, so this says only that the bands below the bound do not cause the excess; they hide a part of it.
- The aspect says nothing: the named aspect is listed about as often as a random one.

### Weather nodes and border

By region (140), rank correlation with the excess; in brackets within states.

| | Excess | Bulletin 2, model 3 or 4 |
|---|---|---|
| Distance of the units to the nearest node of ERA5-Land (6 to 10 km) | 0.06 (0.09) | 0.08 (0.08) |
| Nodes within 30 km | 0.06 (0.02) | 0.10 (0.07) |
| Distance to the border of the country | 0.30 (0.18) | 0.01 (0.09) |
| Mean new snow of the model | 0.48 (0.60) | 0.68 (0.65) |
| Mean drift feature of the model | 0.35 (0.39) | 0.32 (0.43) |

- **Nodes: no.** The nodes lie on a regular grid, so their density hardly differs, and neither measure follows the excess (90 % of the samples of regions between -0.10 and 0.22).
- **Border: no, rather the reverse.** The excess is smaller near the border (6.9 points in the quarter of the regions nearest to it, 12.1 in the farthest), because the bulletins give level 3 there more often (22 against 12 %); the false days at level 2 are the same (27 and 26 %).
- Precipitation and temperature come from the grid of SPARTACUS and not from the nodes. The density of its stations was not checked, and an error of the snowfall in single regions cannot be excluded here: section 22 has too few stations for it.

### What this does not show

- All of it is description after the fact on winters that were looked at before. The shares by snowfall mix causes: at the same snowfall the days differ in drift, layers and season.
- Region days are not independent; one snowfall counts in many regions. The 90 % ranges use blocks of five days for that.
- The snowfall is that of the model. A bulletin is a forecast from the evening before and rates what was expected.

### Proposals for the winter 2025/26

Winter 2025/26 stays the unseen test. Each proposal needs its own frozen protocol before any rating of it is downloaded, and one download serves all. The winter can be used once: if two proposals go to the test, both are frozen before. Tyrol until April 2025 is spent and may enter a fit (CC BY 4.0).

1. **A law for level 3 in which small snowfalls count less and level 3 without new snow has terms of its own**, fitted on Tyrol only. The false days fall only if the missed days fall with them, or the limits balance the one with the other again.
   - *Evidence needed first*, Tyrol with winters left out, 2021/22 to 2024/25: at least 1 point more of the same level, missed days with less than 5 mm at least a fifth fewer, false days at 5 to 20 mm at least a fifth fewer. Without all three there is no test. Limits set on the newest winters alone removed the excess in Tyrol but cost 2 points of the same level (A1 in section 25), so moving limits is not enough.
   - *Protocol sketch:* few variants, named beforehand: a snowfall term that starts above a threshold instead of the roots; wetting and weak layer as terms that count only on days without new snow; weights from 2006 on. Test with A1 to A5 of section 25 on all states, and A1 also outside Tyrol alone.
2. **Ask the other six services for permission to use their ratings for a fit** (decision and letter of the owner; nothing was sent). The snow climate of the inner Alps does not hold what is needed for the northern rim.
   - *Evidence needed first:* the written permission with its terms for a shipped law. Then, with states left out in turn, a common law with the drift of section 22 bounded has to beat the present law in every state left out.
   - *Protocol sketch:* fit on all states to April 2025, no term by state; the same criteria A1 to A5, and the distance of the share at level 3 or 4 smaller in each state with 1,000 region days.
3. **Show the uncertainty instead of changing the law:** a day whose score lies within 0.5 of the limit between 2 and 3 is shown as "2 to 3". On the spent winters in Tyrol these are 22 % of the days; they hold 38 % of the false and 36 % of the missed days, and the bulletin has 2 or 3 on 91 % of them. Outside Tyrol: 15 % of the days, 38 and 31 %, 82 %.
   - *Evidence needed first:* that players read the double level rightly in the panel and on the map; the width is set on Tyrol only.
   - *Protocol sketch:* pass if on the winter 2025/26, all states, the marked days are at most a quarter, hold at least a third of the false days, and the bulletin has 2 or 3 on at least 80 % of them. It takes no excess away and may go with 1 or 2.

Recommended order: 3 and 1 side by side, 2 only if the evidence for 1 is missing.

## 27. A law for level 3 with less weight on small snowfalls, and the display "2 to 3": protocol, fixed before any fit

Status: done on 2026-12-27. **Step A was given up at the choice, so the law does not change. Step D passed all six criteria: the display "2 to 3" goes into the game.** Protocol committed before any fit (6c3c5472), freeze before the ratings were downloaded (e88cd3c2). The coordinator decided on the proposals of section 26: 1 and 3 together, 2 is not pursued and nothing is sent.

### What was looked at before this protocol

Winters 2021/22 to 2024/25 only, all spent: the tables of section 26, and for the display the present law with two widths of the band. Region days November to April; "in the band" means a level 2 or 3 of the model whose score lies nearer to the limit between 2 and 3 than the half-width.

| Present law, half-width 0.50 | Days in the band | Share of the false days in it | Bulletin 2 or 3 in the band | Bulletin 3 in the band | Same level, all days | Bulletin inside the shown range, all days |
|---|---|---|---|---|---|---|
| Tyrol | 22.2 % | 38 % | 91 % | 28 % | 55.3 % | 64.3 % |
| Other states | 15.2 % | 38 % | 82 % | 15 % | 56.8 % | 62.2 % |
| All, winter 2024/25 | 13.8 % | 36 % | 81 % | 14 % | 57.8 % | 62.8 % |

So the thresholds for the display below are not blind to these winters. They are those of the sketch in section 26 where it gives one. The new law has not been fitted or tried in any form. A range of two levels always contains the bulletin more often than one level; this alone is no merit, and D4 and D5 are there for it.

### Data

- **Fit and choice: Tyrol only** (CC BY 4.0), 1994 to 2020 and November 2021 to April 2025. Tyrol has no record for 2020/21 in the fit, as before.
- **The other services until April 2025:** for the check of the snowfall below and for the table above. They choose no variant, no limit and no width.
- **Test: winter 2025/26**, 1 November 2025 to 30 April 2026, all services, used once. Its weather is in main (`nodes-2026` to May 2026; `austria-2026`: SPARTACUS 2026 has all days to 25 December 2026, none empty until April) and in the features of section 25, made by the same code of the model. Before the freeze commit no rating after April 2025 is downloaded, printed, plotted or compared, and no level of the model after April 2025 is printed. The ratings are downloaded after the freeze commit; the hash of the files (rule of section 25) is recorded at the download and before the comparison.

### Step 0. Is it an error of the snowfall in single regions? (before the fit)

The rival explanation left open in section 26: the snowfall of the model could be wrong where SPARTACUS has few stations, and the excess would follow it. Spent winters 2021/22 to 2024/25, all states.

*Station snowfall.* All stations of GeoSphere Austria from 1,000 to 2,700 m with daily data in these winters: measured new snow (`shneu_manu`, cm) and, where it is missing, the daily rise of the snow depth (`sh_manu`, else `sh`), 1 cm counted as 1 mm. Model: snowfall of the cell of the station (unit, nearest height band). Sums of three days. The label of the day of the station is moved by 0 or 1 day, whichever gives the higher correlation over all stations together. Stations with fewer than 200 common winter days are left out; stations at the same place count once.

*Station density.* SPARTACUS does not publish its list of stations by day. As a stand-in: distance from the units of a region (weighted with release terrain) to the nearest station of GeoSphere Austria that was active in the four winters, and the number within 20 km. The stations of the hydrographic service, which SPARTACUS also uses, are missing in it; that is a limit of the check.

**Proposal 1 stops without a fit** if one of these holds:

- **S1.** On the false days (model 3 or 4, bulletin 1 or 2) with 5 to 20 mm of model snowfall in three days the stations have, for each mm of the model, less than half of what they have on the days with level 3 or 4 in both and the same 5 to 20 mm. Then the bulletins saw less snow, and a law cannot cure it. Judged with at least 300 station days in both groups.
- **S2.** The bias of the snowfall (sum of the model over sum of the station, November to April) has a rank correlation of at least 0.5 with the excess of level 3 or 4 of the region of the station, and the lower end of its 90 % range (2,000 samples of stations) lies above zero. Judged with at least 20 stations.
- **S3.** The distance to the nearest station has a rank correlation of at least 0.5 with the excess over the 140 regions, with the same condition on its 90 % range.

Reported besides: the quarter of the regions with the largest excess against the others in S2 and S3. A value between 0.3 and 0.5 does not stop the step and is reported as a limit. The display is not touched by step 0.

### Step A. The law

Levels 1 to 3 only; the law of level 4 stays as it is and still decides first. All terms come from the 21 features the model already has, so no state of the game changes. Let `s0`, `s1`, `s2` be the snowfall of the day and of the two days before in mm, `S` their sum, and `q = max(0, 1 - S / 5 mm)`, which is 1 without new snow and 0 from 5 mm.

- *Threshold:* the root of the three-day sum becomes `sqrt(max(0, S - 5) / 40)`, the roots of the three days become `sqrt(max(0, s - 2) / 20)`. The two linear terms stay.
- *Dry terms:* `q`, and `q` times the standardised value of each of `persistent`, `skier_worst`, `natural_mean`, `wet`, `wetting`, `season_sin`, `season_cos`: eight more terms.

The thresholds of 5 and 2 mm are set here by the table of section 26 and are not varied. New terms get mean and deviation from the winters of the fit; the others keep those of the present law. Ordered logistic law with ridge penalty 1, as before. Limits: shares of the bulletin in Tyrol in the winters of the fit from 2006 on.

| Variant | Terms | Winters of the fit |
|---|---|---|
| L1 | threshold | all |
| L2 | threshold, dry terms | all |
| L3 | as L2 | from 2005/06 |
| L4 | as L2 | from 2011/12 |

**Choice.** Each of the winters 2021/22, 2022/23, 2023/24 and 2024/25 is left out in turn, Tyrol only; weights, means and limits come from the other data. The four winters are counted together. A variant may go to the test when it has, against the present law,

1. at least 1 point more of the same level,
2. at least a fifth fewer missed days (bulletin 3 or 4, model 1 or 2) with less than 5 mm in three days,
3. at least a fifth fewer false days with 5 to 20 mm in three days.

These are the conditions named in section 26. Of the variants that meet all three the one with the most region days at the same level is frozen, fitted on all data; with equal counts the first in the table. **If none meets them, step A is given up without a test.**

### Step D. The display "2 to 3"

- **Rule of the band.** A region day of level 2 or 3 is shown as "2 to 3" when its score lies nearer to the limit between 2 and 3 than the half-width `h`. `h` is the value at which **22 %** of the region days of Tyrol, November to April 2021/22 to 2024/25, are marked. This share is that of the half-width 0.5 proposed in section 26. No rating enters the rule. Levels 1 and 4 are never marked.
- Two widths are frozen: for the present law, and for the law of step A if there is one. The band is judged on the law that is valid after step A.
- The level itself stays one number everywhere else; the band is a second piece of information of the display.

### Test, once

**Count without the model.** The script first reads the ratings alone and counts the region days with a rating, those at level 3 or 4, and those at level 4, with the number of days they lie on. A and D are judged only with at least 5,000 rated region days and at least 500 at level 3 or 4 on at least 20 days. With at least 60 region days at level 4 on at least 4 days the share found and the false alarms at level 4 may be quoted as shares, otherwise only as counts; no criterion rests on level 4, because its law does not change. There is no further winter in reserve.

*Step A against the present law.* It passes when all hold:

| | Criterion | Judged with at least |
|---|---|---|
| A1 | Level 3 or 4: distance of the share from that of the bulletins falls by at least a third | an excess of 2 points with the present law |
| A2 | The distance falls in at least 90 % of 2,000 samples of five-day blocks | the same |
| A3 | Same level, all regions: at least 1 point more | 5,000 region days |
| A4 | Days at level 3 or 4 in the bulletins that the model has at 3 or 4: at most 5 points fewer | 500 such days |
| A5 | Same level in no state more than 1 point lower | states with 1,000 region days |
| A6 | A1 for the states besides Tyrol together | an excess of 2 points there with the present law |

*Step D on the law after step A.* The display is honest when all hold, all states together:

| | Criterion | Judged with at least |
|---|---|---|
| D1 | Between 5 and 25 % of the region days are marked | 5,000 region days |
| D2 | The marked days hold at least a third of the false days | 300 false days |
| D3 | The bulletin has 2 or 3 on at least 80 % of the marked days | 500 marked days |
| D4 | The bulletin lies inside the shown range at least 4 points more often than it has the single level, over all region days, and at least 3 points more often in 90 % of the samples of five-day blocks | 5,000 region days |
| D5 | The single level is right on the marked days at least 5 points less often than on the days not marked | 500 marked days |
| D6 | On the marked days the bulletin has 2 on at least 10 % and 3 on at least 10 % | 500 marked days |

A failed criterion fails the step; without a failure, one that could not be judged leaves the step open, and the state before it stays. The steps are judged apart: D can enter the game on the present law when A fails or was given up. Reported besides, no criterion: all figures by state and month, missed days in the band, the figures of the present law on the winter.

**What to expect.** A has to gain a point in Tyrol where four earlier attempts gained next to nothing; it is likely to end at the choice. D3 and D4 are close: on the winter 2024/25 the band has 81 % and 5.0 points. D6 is a low bar, because outside Tyrol the bulletins have 2 far more often than 3 in the band. If D passes, the text of the display has to say which of the two came more often, with the figures of the test.

### After the test

If a step passes, it goes into the game: the law into the region table, the band into the danger view, both for display only, with the proof that campaigns stay identical. If not, the present law and the single level stay, the result is documented as it is, and only the sentence of the panel on level 4 is corrected to what the winter 2024/25 found.

### Result of step 0: the snowfall is not the cause

Run on 2026-12-27 after the protocol was committed (6c3c5472). 108 stations of GeoSphere Austria have a cell of the model, 49 places are left after joining stations at the same place; 725 winter days for most. The day of the station is moved by one day (correlation of the daily values 0.60 against 0.49).

| | Result | Stops at | |
|---|---|---|---|
| S1 Station snowfall for each mm of the model, 5 to 20 mm in three days: false days; right days at level 3 or 4 | 0.98 (1,549 station days); 1.01 (1,582); ratio 0.97 | below 0.5 | does not stop |
| S2 Bias of the snowfall and excess, 49 stations | rank correlation 0.17 (90 % range -0.06 to 0.39) | 0.5 | does not stop |
| S3 Distance to the nearest station and excess, 140 regions | 0.07 (-0.08 to 0.21) | 0.5 | does not stop |

- In the quarter with the largest excess the bias is 1.30 against 1.16 at the other stations, the nearest station lies 7.9 against 7.7 km away, and 7.1 against 7.6 stations lie within 20 km. None comes near the 0.3 from which a limit would have to be named.
- The false days at small snowfalls are real snowfalls: the stations measured as much as the model gives, and as much as on the right days.
- Measured snowfall separates the levels no better: the bulletin has level 3 or 4 on 32 % of the station days with 5 to 10 mm measured and 42 % with 10 to 20 mm, against 34 and 50 % by the snowfall of the model.
- *Limits.* Stations in valleys and above are set against a cell of 500 m of height, so the bias of a single station says little (0.5 to 2.9). The stations of the hydrographic service are missing. Lower Austria has one station, Upper Austria two.

### Result of the choice: step A is given up without a test

Tyrol, winters 2021/22 to 2024/25 left out in turn, 21,600 region days:

| | Same level | Level 3 or 4 (bulletin 27.3 %) | Missed days below 5 mm | False days at 5 to 20 mm |
|---|---|---|---|---|
| Present law | **55.26 %** | 34.7 % | 1,762 | 2,346 |
| L1, threshold | 54.46 % | 33.4 % | 1,768 (+0 %) | 2,090 (-11 %) |
| L2, and dry terms | 54.40 % | 33.6 % | 1,829 (+4 %) | 2,266 (-3 %) |
| L3, from 2005/06 | 54.14 % | 33.1 % | 1,842 (+5 %) | 2,150 (-8 %) |
| L4, from 2011/12 | 54.14 % | 32.9 % | 1,869 (+6 %) | 2,191 (-7 %) |
| Asked for | 56.26 % | | at most 1,410 | at most 1,877 |

**No variant gains; every one loses 0.8 to 1.1 points of the same level, and none meets a single condition.** L1 and L2 are better than the present law in one winter each (2021/22 by 2.3 and 2.1 points; L2 in 2024/25 by 0.1), and worse in the others. The dry terms do not find the days at level 3 without new snow: the missed days rise.

Checked after the choice, without effect on it: the present terms fitted again by the same code reach 55.22 %, so the loss comes from the terms and not from the fit. Inside the fit, too, the variants agree less often than the present law (59.2 to 59.7 against 60.7 %), also on the days below 5 mm. So the first millimetres carry information in the fit years that a threshold throws away. With the roots of the present law the step is steep, without them the order of the days gets worse.

**Reading.** Proposal 1 of section 26 is answered: a law of this kind on these 21 features does not cure the excess. What tells a day at level 2 from one at level 3 after 10 mm of snow is not in the features in this form.

### Freeze for step D, before any rating of 2025/26

`docs/research/avalanche-2026/laws.json`, SHA-256 `a74d0f33aa9e365ad868038f566f0d4dc808213c9f00526c8618805592bfbd76`: the present law and its half-width **0.495516** (22 % of the region days of Tyrol, 2021/22 to 2024/25). Features of the model, SHA-256 `c677d68ef610654da5df6f8d0cda8267fa4ad4f7025f0c615c5747605266840a`. The script with the criteria is `pipeline/avalanche_band.py`; it stops when a hash differs. Only the hash of the ratings is entered after the download. A rehearsal of the script on the spent winter 2024/25 passes, with D3 at 81.2 % and D4 at 4.9 points (3.9 in 90 % of the samples); it is no test, because the thresholds were set with that winter known. Besides Tyrol D3 would fail there (76.6 %).

### Result of step D: passed

Run once, on 2026-12-27. The ratings of the winter 2025/26 were downloaded after the freeze commit e88cd3c2: 181 of 181 files, hash `ed24b010c2971ec38e0285ae7197fbe08d6036736cc818e310ecf5c546beab3c`, committed (873b652b) before the comparison.

*Count without the model:* 18,890 region days with a rating on 157 days, 4,721 of them at level 3 or 4 on 90 days (5,000, 500 and 20 required), 529 at level 4 on 20 days. So the step is judged, and level 4 may be quoted as shares. The present law gives the levels of the model on all 25,340 region days.

| Step D, half-width 0.495516 | Result | Asked for | |
|---|---|---|---|
| D1 Region days marked | 16.3 % (3,078) | 5 to 25 % | met |
| D2 False days among the marked | 43.1 % (705 of 1,636) | at least a third | met |
| D3 Bulletin 2 or 3 on the marked days | 86.2 % (2,653) | at least 80 % | met |
| D4 Bulletin inside the shown range against the single level | 64.4 against 58.2 %, **6.2 points more**; 4.9 in 90 % of the samples | 4; 3 points | met |
| D5 Single level right: marked; other days | 48.3; 60.1 % | at least 5 points less | met |
| D6 Bulletin 2; 3 on the marked days | 53.9; 32.3 % | at least 10 % each | met |

**What it says, and what not**

- The mark finds days on which the single level is less certain, and there the bulletin has 2 more often than 3 (54 and 32 %). On 14 % of them it has neither, nearly always level 1.
- The marked days hold 31.6 % of the missed days (595 of 1,883). **More than half of the wrong days between 2 and 3 are not marked.** The band says "near the limit", not "all other days are certain".
- *By state, no criterion:* the bulletin has 2 or 3 on 91 % of the marked days in Tyrol, 98 % in Vorarlberg, 89 % in Carinthia, 80 % in Salzburg, 77 % in Styria, 69 % in Upper Austria (104 days) and 52 % in Lower Austria (33 days). All states besides Tyrol together have 83 %. So the display is weaker in the north and east. By month it is weakest in December (63 %).

*The present law on this winter, no criterion*

| | Model | Bulletins |
|---|---|---|
| Same level | 58.2 % (10,989) | |
| At most one level apart | 98.1 % | |
| Level 3 or 4 | 23.7 % | 25.0 % |
| Level 4 | 1.5 % (287) | 2.8 % (529) |
| Days at level 4 found; false alarms | 158 of 529 (30 %); 45 % | |

- **There was no excess of level 3 in this winter**: 22.1 against 19.7 % besides Tyrol, and in Tyrol less than in the bulletins (27.0 against 36.1 %). The errors behind it are the same as before: with 5 to 10 mm in three days the model has level 3 or 4 on 58 % and the bulletins on 31 %, below 5 mm 6 against 16 %. In a winter with many days at level 3 without new snow the two errors cancel. The excess is thus a matter of the winter, the errors are not.
- **Level 4 was too rare, and in one storm it ended too early.** From 17 to 25 February 2026 the bulletins kept 27 to 62 regions at level 4 day after day; the model has 76 on 21 February and 8, 10 and 1 on the last three days. The law of section 22 lets level 4 end with the snowfall; that this is the cause was not examined.
- Step A was given up before this winter was opened, so nothing is known of its variants here, and nothing is to be computed: the winter is spent.

**Decision.** By the protocol the display "2 to 3" enters the game on the present law. The levels themselves do not change. All ratings to April 2026 are spent now; the next unseen winter is 2026/27.

## 28. Diagnosis: what limits the model, and what agreement can be reached (2026-12-27, no unseen data opened)

### What others reach

| Chain | Input | Compared with | Agreement |
|---|---|---|---|
| Swiss random forest (Pérez-Guillén et al. 2022, NHESS 22, 2031, read) | measured weather of 124 stations, SNOWPACK, 20 winters | bulletin; checked levels | 0.72 to 0.74; 0.76 to 0.78. Stations between 0.5 and 0.87, below 0.7 in the east. Level 2 is raised to 3 on 20 to 24 % of its days; F1 of level 4 at most 0.64 |
| Troms, Norway (Eiselt and Graversen 2025, TC 19, 1849, abstract) | reanalysis of 3 km, no observations | regional bulletin, four levels | **0.57**; level 4 often given as 3 |
| Ski area (Fromm and Schönberger 2022, search summary) | weather and snow of one area | local level | precision 0.52 on test data |
| Crocus and MEPRA with a random forest (Viallon-Galinier et al. 2023, TC 17, 2245, search summary) | SAFRAN reanalysis | observed avalanches 1960 to 2018 | no figure read |
| **This model** | daily grids, wind of a reanalysis | bulletins of three unseen winters | **0.55 to 0.58** |
| People: observers in the same region (Techel et al. 2016, ISSW, search summary) | the day in the field | each other | 0.79 |
| People: bulletin against local observers (Pérez-Guillén et al. 2022) | | 5,099 cases | 0.75 |
| Services on both sides of a border (Techel et al. 2018, section 3) | | each other | about 0.60 |

**A realistic target.** Nobody reaches more than 0.75 to 0.80, because people do not agree more often. A model without measurements in the snow reaches 0.57 in Norway and here. Between them lies what stations at the height of the release areas give. A goal of 0.60 to 0.65 is ambitious for a game that
has daily weather; 0.75 is out of reach. At level 4 even the best chain has an F1 of 0.64.

### Which input is the limit

| Input | What is known | Verdict |
|---|---|---|
| Amount and place of new snow | agrees with stations, also on the false days (sections 15, 27); too weak before 1961 only | not the limit since 1961 |
| Wind and drift | daily mean of a reanalysis, rank correlation with stations about 0.4 (section 5); drift gives 1.6 to 1.9 points | a limit that the data of the game cannot remove |
| Weak layers and structure | two boundaries matter to the law (worst and mean ratio); no slab stiffness, no depth of the weak layer, no share of terrain in a bad state. 38 % of the missed days at level 3 are old weak layers | **limit, can be improved** |
| Warmth, rain on snow | one mean liquid share; 36 % of the missed days at level 3 are wet snow | **limit, can be improved** |
| Storms that follow each other | the law of level 4 sees three days; in February 2026 level 4 ended nine days too early (section 27) | **limit, can be improved** |
| Shape of the law | one straight line in the features, the same at 10 mm of snow on a weak and on a firm base. Section 27 ended with "what tells the days apart is not in the features in this form" | **limit, can be improved** |
| Bands, aspects, size of the regions | tested in sections 20, 26 | not the limit |
| The target | practice changed (level 3 at 5 to 10 mm: 52 % of the days before 2020, 25 % after) | limit of every fit |
| Release: the record | complete to 16 to 77 % by decade; 11 great winters, all seen; half of the avalanches of February 1999 without a day | **the main limit of the release law**: it needs another record |

### New sources, licences read at the source on 2026-12-27

| Source | Content | Licence | Use |
|---|---|---|---|
| Civil protection agency of South Tyrol, event register of avalanches LAKA (`geoservices2.civis.bz.it`, WFS `pczs-Hazards`) | 1,400 mapped avalanches since the winter 2007/08, the day in the code of the event, with outlines | CC0 1.0 (metadata of the geocatalogue) | **test of the release and of the damages** |
| Avalanche.report, South Tyrol, from December 2018 | danger level by warning region | CC BY 4.0, the open data page of section 4 covers the Euregio | **test of the level** |
| Canton of Uri, annex 9 of a report of its building department (`ur.ch/_doc/57473`) | dated closures of the road Wassen to Meien (Sustenstrasse) for avalanche danger, 21 winters, begin and duration | official document, no licence stated; only dates read, nothing ships | **test of the closures** |
| Crespi et al. 2021, PANGAEA 924502 | daily precipitation and temperature of Trentino and South Tyrol, 250 m, 1980 to 2018 | CC BY 4.0 | weather of the tests |
| Weather service of South Tyrol, measurements | precipitation at 61 stations, 5 minutes, from 2014 | CC0 1.0 | weather of the tests from 2018 |
| SLF manual stations (envidat.408) | new snow by day | CC BY 4.0 | snow of the test of the closures |
| ERA5-Land, single nodes | hours, 35 nodes in South Tyrol, 2 at the Sustenstrasse | Copernicus licence, in use | the same |
| Not used: natural avalanches and simulations for them (Mayer et al. 2023, envidat) | | CC BY-SA 4.0 | share-alike |
| Weather, snowpack and danger ratings (Pérez-Guillén et al. 2022, envidat); wet-snow activity (Hendrick et al. 2023) | | "WSL data policy", no open licence | not used |
| LAWIS (incidents, profiles) | download without a login | no licence stated on the page | not used |
| Piedmont SIVA, Aosta Valley, France EPA | events | no licence found for the events | not used |
| Sentinel-1 detections for Austria; closure logs of Austrian roads | | none found | |
| Canton of Bern (section 18) | | one more try, no connection | still open |

## 29. Release, closures, damages and level: protocol, fixed before any fit

**What was seen of the test data when this was written.** *LAKA:* the number of outlines (1,400 and 1,968 without a day), the names of the columns and the form of their entries with every digit replaced by 9; names of some paths. No date, no number by winter. *South Tyrol, danger level:* the codes of the regions in two winters of files; no level.
*Sustenstrasse:* the page with every digit masked, so the number of lines a winter in part, and the sentence that the road was closed for about a week a year. No date and no winter. The great winters of the Alps are general knowledge. The storms of South Tyrol are partly those of Tyrol, whose bulletins to 2026 are in the fit: the **records** are new, not all of the weather. The winter 2026/27 was not opened.

### Development data (all spent)

- Release, closures, damages: event cadastre of Austria, winters 1961/62 to 2022/23, all of them now; the eight closures of the Arlberg railway for the frequency.
- Level: Tyrol, 1994 to 2020 and November 2021 to April 2026. The other Austrian services are looked at and never fitted.

### Candidates

New quantities of the snow cover, from the layers that the model has: critical length of a crack in the worst layer (Gaume et al. 2017; Richter et al. 2019), load above it, share of the release terrain in a bad state, liquid water of the wettest slopes, snowfall over 5, 10, 15 and 30 days, snowfall against what the region is used to.
Forms of the law: log-linear or ordered as now; and small boosted trees, with a direction fixed where physics gives one (more new snow never lowers the danger). Choice by winters left out, never by the test.

- *Release:* the rate of recorded avalanches by unit and day. The completeness of the cadastre by decade and province is fitted beside it. Choice: likelihood of the winters left out in ten groups, with clustering.
- *Closures:* a line closes when its release rate passes a limit; the limit follows from the frequency.
- *Damages:* a unit is hit when its release rate passes a limit that gives in Austria, November to April, as many triggers as the present rule.
- *Level 1 to 3, and level 4 on its own.* Left out in turn: the five winters 2021/22 to 2025/26 of Tyrol. A candidate goes to the test only with at least 1 point more of the same level than the present law there; one for level 4 only when it finds more days with a share of false alarms that is not higher.

For the test of the level the frozen law is there in one version for each winter, fitted without that winter, because Tyrol has the same storms.

### Tests, each once, after a freeze by commit

*Weather in South Tyrol:* squares of 10 km inside the province, release terrain from the surface model, precipitation and temperature of Crespi et al. to 2018, after that precipitation of the stations and temperature of the reanalysis, both brought to the level of Crespi et al. in the common winters; snowfall correction, wind and laws as in Austria. It is checked against itself in the common winters before the freeze.

**Release** on LAKA, winters 2007/08 to 2025/26, squares and days with a dated avalanche, November to April. One scale for the number of records, from the winters that are not among the seven.

| | Criterion |
|---|---|
| R1 | the seven winters with the most recorded avalanche days: median of the draws within a factor of 2 in at least **5 of 7** |
| R2 | record in the 90 % spread of the draws in at least 16 of 19 winters (10 of 12 before) |
| R3 | days: area under the curve above that of the three-day snowfall, in at least 95 % of 2,000 samples of whole winters |
| R4 | winters: rank correlation of the totals above that of the largest three-day snowfall |

**Closures** on the Sustenstrasse, all winters of the document, November to April. Law and the present rule (snowfall of three days) both get the limit that gives as many closures as the record has; a pause of up to three days is one closure; found is a closure with an alarm on its first day or the day before or after.

| | Criterion |
|---|---|
| C1 | more closures found than by the snowfall, and more in at least 80 % of the samples of winters |
| C2 | not more alarms without a closure |
| C3 | rank correlation of the closures by winter not below that of the snowfall |

The closures of a line also need the release law: they are switched on only if **R1 to R4 and C1 to C3** hold.

**Damages** on LAKA, criteria of section 21 unchanged.

| | Criterion |
|---|---|
| S1 | a larger share of the recorded avalanches found than by the present rule, in at least 95 % of the samples of winters |
| S2 | at most 10 % more triggers (November to April), and not fewer found for each trigger |

**Level** on South Tyrol, December 2018 to April 2026, against the present law.

| | Criterion |
|---|---|
| L1 | the same level on at least 1 point more of the region days, and more in at least 90 % of 2,000 samples of five-day blocks |
| L2 | level 3 or 4: distance of the share from that of the bulletins smaller by a third if the present law is off by 2 points or more, else at most 1 point larger |
| L3 | days at level 3 or 4 found: at most 5 points fewer |
| L4 | level 4: at least 5 points more of its days found, more in at least 80 % of the samples, share of false alarms not higher; at least 60 region days on 4 days needed |

L1 to L3 decide about levels 1 to 3, L4 about level 4. If the levels pass, a second lock follows before the display changes: the ratings of the winter 2026/27 to the day of the test, all Austrian states, downloaded after that; the new law must not have the same level less often. If they fail, that winter stays closed.

A criterion that fails, fails the part; one that cannot be judged leaves the present state. Spent records are reported again and decide nothing. What passes is switched on by default; what fails stays off, as it is.

### Amendment of 2026-12-27, before the freeze and before any unseen record was compared

**Why.** R1 was tried on invented records: 500 records of the 19 winters, drawn from the law itself on the real weather of South Tyrol, 900 avalanche days each. Winters within a factor of 2, of 7:

| Law tried | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | R1 met |
|---|---|---|---|---|---|---|---|---|---|
| the law that drew the records | 9 % | 24 % | 26 % | 20 % | 14 % | 6 % | 1 % | 0 | **7 %** |
| three-day snowfall times release terrain | 84 % | 13 % | 4 % | 0 | 0 | 0 | 0 | 0 | 0 |

A right law fails R1 in 93 of 100 cases: the seven winters are chosen because their record is large, and the scale comes from the others, which are small for the same reason. **R1 stays as it is written, is reported, and does not decide.** This loosens the test at this point, and the tries of sections 10 to 17 failed a
criterion of the same kind, so those failures say less than they seemed to; their comparison with plain snowfall is not touched.

**R1b decides in its place.** All three parts must hold, with one scale for all winters together:

- **a.** The recorded number lies in the central 90 % interval of the law in at least 5 of the 7 winters with the most days.
- **b.** Upper over lower end of these intervals is at most a factor of **20** (geometric mean over the seven).
- **c.** The recorded numbers of the 19 winters are more likely under the law than under three-day snowfall times terrain, with its own scatter and with that of the law, and than under a rate without any weather.

The interval holds the clusters of the law and the incompleteness of the record. The *reported share* is a number from the literature and not fitted: a carefully kept inventory at Davos held 0.46 of the avalanches of size 2 and more in January 2018 and 0.82 in January 2019 (Hafner et al. 2021, The Cryosphere 15, 983, read
through a summary of the page). Any winter has a share between these ends, evenly spread; the scale carries their mean. For the register of South Tyrol itself no published share was found; its yearly reports were not opened, because they hold the numbers of the test.

Power of R1b, 500 invented records for each source (`avalanche_forest.py power`):

| Records drawn from | Law tried | a | b, median width | c | R1b met |
|---|---|---|---|---|---|
| the law | **the law** | 97 % | holds, 15 | 88 % | **87 %** |
| | snowfall times terrain, own scatter | 100 % | fails, 33 | 10 % | **0** |
| | snowfall times terrain, scatter of the law | 98 % | holds, 14 | 8 % | 8 % |
| | no weather | 81 % | holds, 13 | 0 | 0 |
| snowfall times terrain | the law | 34 % | holds, 15 | 2 % | **2 %** |

Part a alone tells nothing: snowfall and even a constant rate meet it, because intervals of a factor of 15 are wide. Part b stops the snowfall only through its larger scatter in Austria. The test lives from **part c**, which was added for this reason. The bound of 20 lies between the widths of the law (up to 16) and of the
snowfall (from 30). Other forms were tried on the invented records and dropped: the scale of the other winters (a right law passed in 49 %), and intervals for winters already chosen as great (snowfall passed in 89 %).

R2 to R4, C1 to C3, S1, S2 and L1 to L4 stay. The release passes with **R1b, R2, R3 and R4**. Two points are set more strictly before the freeze: in R3 the law must also beat three-day snowfall times terrain, and R2 is scaled if the register ends before 2025/26 (16 of 19 winters).

## 30. Release, closures, damages and level: laws, frozen before their tests

**Files:** `docs/research/avalanche-2026b/level.json` and `release.json`, SHA-256 in `pipeline/avalanche_forest.py`, which refuses other files and holds the tests. Fitted with scikit-learn 1.10.0 (offline only). New quantities of the snow cover: `column.rs`, `danger.rs` (`RegionMeans`).

**Level.** Three sets of 60 small trees (8 leaves) give the chance of level 2, 3 and 4 or more; a day has the level from 0.65, 0.45 and 0.35 on. Input: 30 quantities of the region (snowfall over 1 to 30 days, drift, stability, crack length, wetness, depth, temperature, day of the season) and four quantities averaged over the
regions around it (normal weight, 50 km), because a service rates regions together. Weights by winter: before 2006 0.3, to 2021 1, since 2022 4. Rising snowfall, drift and share of slopes near failure never lower the level.

Tyrol, winters 2021/22 to 2025/26 left out in turn, in the search among variants (corrected after the freeze: more than 60 combinations of law and limits, so these figures flatter the law):

| | Present law | New law |
|---|---|---|
| same level | 0.551 | 0.63 |
| level 4: found of 981 region days, false | 418, 167 | about 510, 175 |
| other Austrian services, never fitted: same level | 0.577 | about 0.62 |

**Release.** Geometric mean of a log-linear law (25 features, with the local return periods of the snowfall of 3, 15 and 30 days and means of the country) and of 80 trees. Recorded days by decade and province are fitted beside it.

| Austria, winters left out | New law | Law of section 14, refitted | Snowfall times terrain |
|---|---|---|---|
| area under the curve, unit days | 0.917 | 0.907 | 0.842 |
| rank correlation of the winters | 0.77 | 0.69 | 0.65 |
| loss | 12391 | 12861 | |

Great Austrian winters stay too low in the median (1998/99 0.2, 2018/19 0.2, 2008/09 0.3 of the record).

**Damages.** Trigger from a rate of 0.00346 on, three days without a second one. Austria, winters left out, equal number of triggers: 38.8 % of the recorded avalanches found against 35.4 %, more in 99 % of the samples.

**Details of the tests, fixed here.** *Weather of South Tyrol, checked in the common winters 2015/16 to 2017/18:* sum of three days from stations against Crespi et al. r 0.94, days above 40 mm in the ratio 0.99; the reanalysis alone has r 0.65 and a third of these days, so it only fills 0.3 % of the days. 93 squares, 2,462 km2 of release terrain,
29 regions. *Register:* place is the centre of the outline; codes without a day are left out. *Sustenstrasse:* one place of 36 km2 of release terrain around the road; snowfall of the stations Meien and Göscheneralp with 93 kg m-3; the means of the country are those of the place. A day counts as closed from the begin to the end of a closure.

## 31. Results of the tests of 2026-12-27: release passed, closures, damages and level failed

Freeze da519fe7; every test was run once (`pipeline/avalanche_forest.py test ...`, logs in `data/logs/avalanche/r13/test_*.log`).

**Release, register of South Tyrol:** 1,400 avalanches, 1,304 with a day, 734 days and squares, 19 winters. **Passed, under the amended protocol.**

| | Result | Asked for | |
|---|---|---|---|
| R1 (does not decide) | **1 of 7** great winters within a factor of 2 | 5 of 7 | **not met** |
| R1b, a | 6 of 7 inside the 90 % interval (2020/21 outside: 105 days, interval 7 to 99) | 5 of 7 | met |
| R1b, b | width 14.8 | at most 20 | met |
| R1b, c | logarithm of the chance -75.0 against -83.9 and -86.8 (snowfall), -98.9 (no weather) | largest | met |
| R2 | 16 of 19 winters in the spread | 16 | met, at the limit |
| R3 | area under the curve 0.898 against 0.812 (snowfall) and 0.817 (times terrain), larger in all samples | above, 95 % | met |
| R4 | rank correlation of the winters 0.913 against 0.817 | above | met |

With the protocol as first written the release would have **failed**, by R1. The amendment was made before the record was opened, but it decides the result. What is shown is the order of days, places and winters. The **size of great winters is too low**: the median is 0.19 to 0.47 of the record in six of the seven
(2008/09: 57 against 180 days), as in Austria. Any text on the number of avalanches has to say so.

**Closures, Sustenstrasse:** 50 closures (pauses of up to three days joined), 1993/94 to 2013/14. **Failed, by one alarm.**

| | Law | Snowfall | |
|---|---|---|---|
| C1 closures found | 32 of 50 | 28 of 50 | met (more in 90 % of the samples, 80 asked for) |
| C2 alarms without a closure | 19 | 18 | **not met** |
| C3 rank correlation of the winters | 0.867 | 0.825 | met |

Two things were done after the freeze and before this test was run, with the dates of the document in sight. The weather had been prepared to 2010 only and was extended to 2014 with the same script, because the protocol asks for all winters of the document. Two dates of April 2009 that the document gives as 4 March and 5 May were read as
4 and 5 April: the lines stand in a daily series and their ends are 5 and 6 April. No other choice was changed. The test was not repeated without them.

**Damages, register of South Tyrol: failed.** The new rule finds 19.9 % of the avalanches, the present one 21.9 % (more in 29 % of the samples, 95 asked for), with 723 against 1,178 triggers. Each trigger is worth more (0.20 against 0.14), but the limit from Austria is too high for the drier province.

**Level, South Tyrol,** 35,081 region days, winters 2018/19 to 2025/26. **Failed on all four criteria.**

| | New law | Present law | Bulletin | |
|---|---|---|---|---|
| L1 same level | 47.4 % | **50.5 %** | | not met |
| L2 share of level 3 or 4 | 9.6 % | 16.1 % | 29.4 % | not met |
| L3 days at level 3 or 4 found | 28.4 % | 40.4 % | | not met |
| L4 days at level 4 found; false alarms | 19.4; 34.9 % | 15.9; 33.3 % | 904 region days | not met |

The gain in Tyrol (0.63 against 0.55) did not carry over the main ridge. Looked at afterwards: it is not only a matter of the limits. The new law also orders the days no better (area under the curve for level 3 or more 0.788 against 0.800, for level 4 0.927 against 0.943), and with limits set on the test itself both give the same level on
about 55 %. The snow cover there is thinner (0.7 against 1.25 m on days at level 2), and the bulletins give level 3 at half the new snow. The trees learned the snow of Tyrol. The present law stays, and it too gives level 3 or 4 much too rarely in South Tyrol. The **winter 2026/27 stays closed** for a later round.

**Consequences.** The release law draws avalanches in the game, for information (switch `events`). Closures keep the snow rule, damages and level stay as they are. The records of the register, of the Sustenstrasse and of the levels of South Tyrol are spent. The older spent records (Swiss winters, Arlberg railway) were not run again with the new law.

## 32. Great winters, closures by day, damages: diagnosis and protocol, fixed before the tests (2026-12-28)

### What was seen when this was written

- **Norway, register of slides (NVE):** the file was downloaded and only its form was read: 15,219 snow avalanches without the observations of regObs, the number of rows by precision of the time, precision of the place, institution and kind of damage (buildings 999, railway 510, other 1,200, any year). **No year, no month, no place.**
- **British Columbia, closures (DriveBC):** the lines were split into two halves by map cell in an earlier work of another branch. Of the *fit half* everything was read. Of the *test half* only published totals are known: 1,658 closures in 20 years, more closures for blasting after 2015. No date and no count by winter or by line.
- **All other records are spent:** Austrian cadastre, register of South Tyrol, Sustenstrasse, Arlberg. The winter 2026/27 of the bulletins was not opened.

### Great winters: the cause is not the form of the law

| Checked on Austria, winters left out | Result |
|---|---|
| Slope of record on law, by unit and day; by storm and group; by storm of the country; **by winter** | 0.99; 0.95; 1.09; **1.30** (90 % 1.06 to 1.55) |
| Record over law by size of the storm | 0.81 to 0.96 for small storms, 1.10 to 1.28 for medium ones, 0.92 for the largest: no lack at the upper end |
| Median over record in the seven largest winters, if the law were **right** (drawn from the law itself, sorted) | 0.31, 0.40, 0.47, 0.54, 0.63, 0.71, 0.86 |
| The same, seen | 0.24, 0.28, 0.33, 0.34, 0.65, 0.98, 1.07 |
| Largest winters of 62 in the draws (90 %) against the record | 92 to 288 against 192; 76 to 175 against 143; 67 to 136 against 138; 60 to 115 against 78 |
| Winters inside the 90 % of their draws | 56 of 62; above it 1984, 1999, 2009 and 2019 |

Winters are called great because their record is large, so a right law has a median below their record. This explains most of the gap. The draws of the game hold great winters of the right number and size; what the law cannot do is to say **which** winter they fall on. A second part is the record: 2005/06 and 2008/09 have hardly any avalanche with a size (139 of 142 and 200 of 203 are
"unknown"), and since about 2012 some 40 % of the avalanches are rated extreme against 1 % before, so the practice of recording changed between the great winters. What remains is a spread between the winters that is too small by about 30 % (slope 1.30).

**Repairs tried, 15 forms:** a factor from the expected avalanches of the last 1 to 30 days in the country (seven windows), in the country and the group (six), or with a power of the rate (two). When fitted on all winters the best one (10 days in the country, exponent 0.10 to 0.12) lowers the loss by 16 to 25 of 12,391. With winters left out every form fitted on the country is **worse** than no factor (loss +65 to +83 against +57 for the same procedure without
a factor; the exponent lies between -0.02 and 0.24 in 90 % of the samples), and the four great winters that are far too low change by -0.01 to +0.03 of their record. Nothing is left to repair as a matter of form. **The law stays as it is**, and the texts say what it can do: number and size of great winters over decades, not the count of one winter.

### Closures: what the 19 false alarms and 18 misses are

- *False alarms:* all 19 are cold storms (27 to 66 mm in three days), most of them just above the limit; one had an avalanche on the road within a day. About nine lie within a week of a real closure.
- *Misses:* 8 to 10 are warm or sunny days without new snow, two lie just under the limit. The model has no wet snow at the road on these days.
- *Practice:* the road wardens were told to close earlier from about 2008 on, so one limit does not fit all winters.
- *The weather decides more than the law.* With the reanalysis in place of the two stations the same law finds 25 instead of 32 of the 50 closures, with 21 instead of 19 false alarms, and the snowfall finds 20 instead of 28.

**Laws of the decision, tried on the Sustenstrasse and the fit half of British Columbia:** 44 forms on the road alone, then 20 on both records (rate, snowfall of three days, warmth and sun, rain, drift, wetness, each with and without a lower limit to reopen) and 16 forms of persistence without a fitted coefficient. Three sources of weather were compared for Canada: reanalysis, snow stations, Daymet.

| | British Columbia, fit half, 256 closures | | | Sustenstrasse, 50 closures | | |
|---|---|---|---|---|---|---|
| | found | false | rank | found | false | rank |
| snowfall of three days | 0.36 | 0.63 | 0.60 | 0.56 | 0.36 | 0.83 |
| **release rate, reanalysis** | 0.49 | 0.52 | 0.87 | 0.64 | 0.38 | 0.87 |
| **release rate, Daymet** | 0.51 | 0.50 | 0.81 | | | |
| rate and snowfall by day, fitted, other highways left out | 0.43 | 0.55 | 0.83 | 0.58 | 0.30 | 0.83 |
| rate, reopens at half the limit | 0.61 | 0.48 | 0.82 | 0.72 | 0.34 | 0.83 |

The last line looks best and is not used: it keeps the roads of British Columbia closed on 2,070 days where the record has 490. It finds closures by being closed. No law of the decision that was fitted does better abroad than the plain rate. **The candidate stays the release rate with one limit.**

### Damages: why fewer were found

The limit came from Austria and was too high for the dry province: 723 against 1,178 triggers. With the same number of triggers the unchanged rate finds 25.6 % against 21.9 % in South Tyrol. A second cause is the pause of three days after a trigger, which hides a second avalanche day of the same storm. Tried: 5 powers of the usual rate of a place, 4 lengths of the pause, one weight by the size of the avalanche (area under the curve 0.955 with and without, dropped).

**Candidate:** the frozen release rate, a pause of **two** days, and a limit that gives **as many triggers as the present rule in the same region**. The limit follows from the weather alone and needs no record.

| Same number of triggers | Present rule | Rate, pause 3 | Rate, pause 2 |
|---|---|---|---|
| Austria, winters left out | 35.4 % | 38.8 % | 46.2 % (more in all samples) |
| South Tyrol (spent) | 21.9 % | 25.6 % | 27.9 % (more in 91 %) |

### Danger level: why the gain of Tyrol did not transfer

No new fit. (1) *Snow cover:* on days at level 2 it is 0.7 m deep south of the main ridge against 1.25 m in Tyrol, and the trees use depth and load as absolute numbers. (2) *Practice:* the bulletins of South Tyrol give level 3 at half the new snow; the same day has two levels on two sides of a border (section 28: services agree on about 60 % of the days). (3) *Fit:* more than 60 combinations of
law and limits were compared on five winters of one service, so part of the gain was chance. (4) The order of the days did not improve either (0.788 against 0.800), so new limits would not have cured it.
A law that transfers would need ratings of several services with their practice as a term of the law, features relative to what a region is used to, and stations at the height of the release areas. The present law and the display "2 to 3" stay.

### Sources

| Source | Content | Licence |
|---|---|---|
| NVE Skredhendelser (`gis3.nve.no`, SkredHendelser) | snow avalanches with day, place and damage | NLOD 2.0 |
| NVDB type 824, road sections under avalanche paths | places of the squares | NLOD 2.0 |
| MET Norway, seNorge_2018, 1 km, by day | precipitation and temperature 1993 to 2026 | NLOD 2.0 or CC BY 4.0 |
| DriveBC event archive | closures with begin and cause | OGL British Columbia |
| Daymet V4 R1 (ORNL DAAC, doi 10.3334/ORNLDAAC/2129), 1 km, by day | precipitation and temperature 1993 to 2024 | NASA open data |
| ERA5-Land, 70 nodes in each country | wind, humidity, radiation; the winter days that the grids miss | Copernicus licence, in use |
| Automated snow weather stations of British Columbia | compared only; three-day sums agree badly with the closures (found 0.40) | OGL British Columbia |
| Canton of Uri, annex 10: avalanches on the road | diagnosis only | official document, no licence stated |
| Not used: manual stations of the ministry in British Columbia (PCIC) | | terms not stated |
| Nothing usable found: Trentino, French EPA, roads of Austria, Switzerland, Washington, Utah | | |

Nothing of this ships; the repository holds no data of these sources.

### Weather and terrain abroad (`pipeline/avalanche_abroad.py`)

Norway: squares of 10 km (EPSG:25833) with an exposed road section, 901 of them, in three parts by northing (6,900 and 7,400 km), each with its own sun; squares with less than 2 km2 of release terrain are left out (602 stay). Precipitation of seNorge is corrected for the loss at the gauge (Lussana et al. 2019) and is divided by the snow factor of the model. British Columbia: lines of a highway in a cell of one
degree with at least 60 exposed points, release terrain within 3 km. The edges of the bands keep their distance to the tree line (Alps 2,000 m; Norway 1,100 m at 61 degrees, 78 m less a degree; British Columbia 2,200 m at 49 degrees, 110 m less a degree). The wind of a node is brought to the mean of the Austrian units, where the drift was fitted. The laws are the frozen ones, unchanged.

*Loss of quality:* wind and radiation are those of a reanalysis everywhere. The days of Daymet and the reanalysis agree with r 0.81 on the same day and 0.38 and 0.31 a day apart. The step from stations to the reanalysis cost 7 of 32 closures at the Sustenstrasse.

### Tests, each once (`pipeline/avalanche_abroad_judge.py`)

**Release, Norway,** winters 1993/94 to 2025/26, squares and days with an avalanche, November to April; entries whose time is given to the day or better. The reported share of every decade and part of the country is recorded over expected, as in Austria, and for every rival in the same way. Criteria R1b and R2 to R4 of section 29 as amended; R2 at the same share, 28 of 33 winters; R1 is reported and does not decide. The law was not changed, so this test decides about its reach and
not about a switch: if it fails, the documents and the validation index call the law tested for the Alps only, and the coordinator is asked about the display of the avalanches.

**Damages, Norway,** the same squares and winters; record: snow avalanches with damage to buildings, railway or other things (roads and forest left out, because the squares were chosen by roads and the rule of the game means works). The present rule has no limit of height there, because 1,200 m has no meaning; both rules are compared on the same squares and with the same number of triggers in each part of the country.

| | Criterion |
|---|---|
| S1 | a larger share of the recorded avalanches found than by the present rule, in at least 95 % of the samples of winters |
| S2 | at most 10 % more triggers, and not fewer found for each trigger |

The share of 21.9 % belongs to South Tyrol and its number of triggers. **The equivalent on a new record is S1 with S2**; the figure itself is reported. With fewer than 100 square days with damage the test cannot be judged and nothing changes.

**Closures, British Columbia, test half,** winters 2006/07 to 2017/18 (one format of the messages), closures for avalanches, blasting and avalanche danger; lines with at least ten closures; pauses of up to three days are one closure; Daymet; a limit for each line that gives its number of closures, for the rate and for the snowfall.

| | Criterion |
|---|---|
| C1 to C3 | those of section 29, against the snowfall |
| K1 | more than 56 % of the closures found |
| K2 | alarms without a closure: at most 36 % |
| K3 | rank correlation of the winters at least 0.825 |

**All six must hold to switch the closures on.** The fit half says beforehand that K1 to K3 will probably fail (0.51, 0.50, 0.81) while C1 to C3 hold (131 against 101 found, 129 against 151 false, 0.81 against 0.65). The test is run all the same, because it is the only unseen record that can tell whether the rate is a better rule than the snowfall, and that question is put to the coordinator with its result. No criterion is changed.

### Freeze

The release law is `docs/research/avalanche-2026b/release.json`, unchanged (SHA-256 checked by `avalanche_forest.py`). Pause two days. Limits of the damages, from the weather alone: Norway 0.00092 south, 0.00170 middle, 0.00221 north (25,137, 8,984 and 7,092 triggers, the numbers of the present rule); for the game in Austria 0.003876 (25,562 triggers, winters left out).
First 16 digits of the SHA-256 of the files behind the tests, all weather from 1993 to 2026 and from Daymet to 2024:

| File below `data/logs/avalanche` (not in the repository) | |
|---|---|
| `no/south/m.f32` | `581992cc172037ee` |
| `no/middle/m.f32` | `8147c105e0913e11` |
| `no/north/m.f32` | `af89fe7366141327` |
| `bc-day/m.f32` | `57a58721f8aca540` |
| `raw/nve/events.json` | `384f824665e94b2c` |

The dates of both records are taken as the sources give them, with no reading by hand. The test half of British Columbia is written by the script that wrote the fit half, with the half exchanged.

## 33. Results of the tests of 2026-12-28: release passed in Norway, closures and damages failed

Protocol 5da6a444, freeze 3bc15831. Every test was run once (logs in `data/logs/avalanche/r14/test_*.log`). One step was repaired after the freeze and before any outcome was seen: the script that writes the test half of British Columbia asked for the wrong half and stopped with an error; it now passes `test=True` to the reader. The file of the tests was called `avalanche_abroad_test.py` then; under this name the pipeline checks took it for unit tests and ran two of them again (same code, same files), so it was renamed afterwards.

**Release, Norway:** 15,219 avalanches, 12,796 with a day, 4,275 days and squares from November to April, 33 winters. **Passed.**

| | Result | Asked for | |
|---|---|---|---|
| R1 (does not decide) | 5 of 7 great winters within a factor of 2: 0.55, 0.42, 0.82, 0.67, 1.26, 0.33, 1.14 | 5 of 7 | met |
| R1b | 6 of 7 inside the interval; width 12.5; logarithm of the chance -177.2 against -179.3 and -178.9 (snowfall), -180.7 (no weather) | 5; 20; largest | met |
| R2 | 28 of 33 winters in the spread | 28 | met, at the limit |
| R3 | area under the curve 0.866 against 0.805 (snowfall, with and without terrain), larger in all samples | above, 95 % | met |
| R4 | rank correlation of the winters 0.664 against 0.612 | above | met |

Two limits. R1 is easier here than in section 31, because the reported share of a decade is taken from all its winters, the great ones included. And the register nearly stops in 2018: 160 avalanche days in 2017/18, 8 in 2018/19 and in 2019/20. The share of the decade 2012 to 2021 cannot follow this, so these two winters lie outside the spread.

**Closures, British Columbia, test half:** 7 lines, 247 closures, 12 winters. **Better than the snowfall, but failed.**

| | Rate | Snowfall | Asked for | |
|---|---|---|---|---|
| C1 closures found | **131** | 88 | more, in 80 % of the samples (100 %) | met |
| C2 alarms without a closure | **128** | 157 | not more | met |
| C3 rank correlation of the winters | **0.714** | 0.394 | not below | met |
| K1 share found | 53.0 % | 35.6 % | above 56 % | not met |
| K2 share without a closure | 51.8 % | 63.6 % | at most 36 % | not met |
| K3 rank correlation | 0.714 | 0.394 | 0.825 | not met |

The rate finds more on five of the seven lines and the same number on two (7 of 25 and 2 of 11). The figures K1 to K3 come from a road with two snow stations beside it. With the weather of a reanalysis the same law reaches 50 and 42 % there, so the test abroad could hardly meet them. This was written down before the test and does not change the verdict: **the switch `release` stays off.**

**Damages, Norway:** 99 days and squares with damage to buildings, railway or other things. **Failed.** One fewer than the 100 that a verdict needs, and the result points the wrong way: 15.2 % found against 20.2 % by the present rule (more in 8 % of the samples), with 41,213 triggers each.

*Looked at afterwards, decides nothing:* over all 4,275 avalanche days the new trigger finds more (32.6 against 24.0 %, in all samples), as in Austria. The avalanches with damage are of another kind: a quarter of them fell with less than 4 mm of snowfall in three days, half with less than 17 mm (30 mm for all avalanches), and the rate orders their days hardly better than the snowfall (area 0.732 against 0.711). Slush and wet snow without new snow are likely, and the law was
fitted to a cadastre that holds few of them. A trigger of damages needs a law for the avalanches that reach works, not the rate of all avalanches.

**Consequences.** Nothing is switched on or off. The text on the avalanches in the panel names both registers. Spent now: the Norwegian register with its damages, both halves of the closures of British Columbia from 2006/07 to 2017/18. Still unseen: the closures there before 2006/07 (another format), the bulletins of the winter 2026/27, the cadastre of the canton of Bern (no connection).

## 34. Why closures, damages and the level failed: power of the criteria, and new records (2026-12-28)

No unseen record was opened for this section. The scripts of the diagnosis lie in `data/logs/avalanche-15/scripts` (not in the repository).

### Power: how often does the true law pass?

Records were invented from the frozen release law itself, with its clusters, on the real weather of the tests. The law that drew the record then took the test.

| Test | C1, C2, C3 | all three | K1, K2, K3 | what the true law reaches |
|---|---|---|---|---|
| Sustenstrasse, 50 closures (sections 29, 31) | 94, 86, 72 % | 64 % | **0, 0, 0 %** | found 40 %, alarms without a closure 61 %, rank 0.53 |
| British Columbia, 247 closures (sections 32, 33) | 100, 100, 90 % | 90 % | **0, 0, 0 %** | found 38 %, alarms without a closure 63 %, rank 0.46 |

| Damages, Norway | S1 | S2 | at least 100 days | found, new and present |
|---|---|---|---|---|
| 99 days | 98 % | 100 % | 54 % | 57 and 38 % |
| 300 days | 100 % | 100 % | 100 % | 59 and 39 % |

- **Closures: the criterion was wrong.** K1 to K3 ask for a single day to be foreseen better than chance allows: the law gives a rate, and even the true rate leaves six of ten alarms without a closure. No law could pass. The criteria with power, C1 to C3, were met in British Columbia.
- **Damages: the law was wrong.** S1 and S2 have power, so the failure is real. The law was fitted to all recorded avalanches, mostly of dry snow in Austria. Damage falls on warmer days with rain and wet snow (below).
- **Level: the practice of the services was missing.** The law was fitted to Tyrol and tested on South Tyrol, where the service gives other levels to the same snow: with a column that names the service the same trees reach 0.59 to 0.60 of the same level in left-out winters of South Tyrol, against 0.49 of the present law and 0.47 of the law of section 30. In Tyrol they reach 0.63 to 0.64 against 0.56.

### New records

| Record | Licence | Use |
|---|---|---|
| **Slides on Norwegian roads**, NVDB type 445, Statens vegvesen, API Les v4 (nvdbapiles.atlas.vegvesen.no): day, stretch, kind, closure of the road, damage. 12,927 snow avalanches and slush flows with a day | NLOD, open for any use with attribution; no robots.txt | closures, damages |
| **Norwegian avalanche warning**, NVE, API (api01.nve.no): level by region and day since 2012/13 | NLOD, attribution "Varsler fra Snøskredvarslingen i Norge og www.varsom.no" | level |
| ERA5-Land and SPARTACUS to 22 December 2026 | in use | level, winter 2026/27 |

Not used, with the reason:

| Source | Reason |
|---|---|
| EnviDat, re-analysed danger levels of Switzerland | CC BY-SA |
| EnviDat 330 and other sets of WSL/SLF under the WSL data policy; older bulletins of the SLF | not open, or on request only |
| French EPA (avalanches.fr) | no licence for the events found |
| Colorado: closures of CDOT, events of CAIC | sign-in, or request for public records |
| Tyrol, Salzburg, Styria, Carinthia, Lower Austria: open data portals | no archive of closures or avalanches |
| Aosta Valley, Trentino: cadastre and bulletins | licence for the events not stated |
| Iceland: road administration, IMO | no archive of closures; no licence |
| Canton of Uri, further roads | official documents, no licence stated |

The 12,927 slides were split by day while they were read. Before 1 July 2018 (10,530, development) and from then on (2,397, **sealed**). Of the sealed part only sums over the whole country are known: 1,975 snow avalanches and 422 slush flows; over both periods, snow avalanches alone: 549 full closures in the sealed part, 201 with great damage of which 84 before July 2018.

### What the development part says

In the 602 squares of section 32, winters 1993/94 to 2017/18, November to April: 3,924 days and squares with a slide, 2,359 with a full closure, 449 with damage to the road or its works. Area under the curve of the frozen law of section 30, against three-day snowfall: closures 0.872 against 0.802, damage 0.861 against 0.828. Damage days are warmer and have more rain.

Laws of the same form, fitted on all spent records together (Austria, South Tyrol, Sustenstrasse, British Columbia, Norway to 2018; winters left out of every record at once):

| Law | closures in Norway | Austria | South Tyrol | Susten | British Columbia |
|---|---|---|---|---|---|
| three-day snowfall | 0.802 | 0.820 | 0.811 | 0.683 | 0.803 |
| section 30 (fitted on Austria) | 0.872 | 0.930 (0.917 left out) | 0.898 | 0.872 | 0.841 |
| all records together | **0.884** | 0.916 | **0.908** | 0.858 | **0.859** |

Damage in Norway, as many triggers as the present rule: 31.4 % found by the present rule, 34.7 % by the law of section 30, 42.8 % by the joint law for closures, **47.2 %** by a joint law with the damage days of Norway. For the 78 damages to buildings and railways in the register of NVE (spent) no law beats the present rule (16.7 against 20.5 %, more in 15 % of the samples): these laws describe damage on and beside roads.

## 35. Closures and damages: protocol, fixed before the sealed slides are opened

**Said plainly:** the development part and the laws fitted on it were seen before this protocol was written, as in section 29. The sealed file has not been read since the script wrote it; its hash is in `pipeline/avalanche_roads.py`. The register of NVE used in section 33 covers the same winters but nearly ends in 2018 (8 avalanche days a winter after that), so it says nothing about them.

**Laws.** Form, features and settings of section 30: the geometric mean of a log-linear law and 80 trees, which the game already runs.
- *Closures:* all five records, equal weight; in Norway the full closures, elsewhere the recorded avalanches or closures.
- *Damages:* Norway's damage days with three times the weight, Austria, South Tyrol.
- Variances of the clusters and one scale for every part of Norway (winters since 2008/09) from the development part.

**Test:** the 602 squares, winters 2018/19 to 2025/26, November to April. Closures: days and squares with a slide that closed the road fully. Damages: with damage to the road, a bridge, a railing or drains. Present rules of the game without their limit of height: 95 mm in three days for closures, 50 mm for damages; both rules get the same number of alarms in every part of the country; an alarm counts for its day, the day before and the day after.

| | Criterion | Why the player needs it |
|---|---|---|
| order | area under the curve larger than that of the three-day snowfall, alone and times release terrain, each in at least 95 % of 2,000 samples of winters | right days and places together |
| timing | larger than that of the mean rate of every square, in 95 % of the samples | closures come with the weather |
| found | more days found than by the present rule with the same number of alarms | the change is worth making |
| valleys | rank correlation of the law's and the recorded days over blocks of 50 km at least 0.80 for closures, 0.55 for damages | right valleys |
| winters | the counts of winters and parts are more probable under the law with its clusters than without weather | right winters |
| size | at least 6 of 8 winters in the 90 % spread, one scale for all winters | right spread between winters |

**All must hold**, but for damages *winters* is reported only, because the days are too few for it. The ratio of record to law is reported and does not decide: the game takes its scale from the Arlberg (0.7 closures a winter), and the Norwegian register changed its practice. Fewer than 60 days give no verdict and change nothing.

**Power**, 100 invented records each on the real weather of the test (share that passes everything that decides):

| World | closures | damages |
|---|---|---|
| the law is right | **88 %** | **99 %** |
| right, but half as many days recorded | 88 % | 92 % |
| the snowfall is the law | 0 | 0 |
| places right, no weather | 0 (timing never met) | 0 |
| weather right, all squares alike | 0 | 24 % |

**If closures pass:** the switch `release` goes on with the new law, `closures_per_release` set so that the Arlberg keeps 0.7 closures a winter. **If damages pass:** the switch `damage` goes on with the new law and the limit that gives as many triggers in Austria as the present rule. **What fails stays off.** Every test is run once; no criterion changes after this commit.

### Freeze

`docs/research/avalanche-2026c/closed.json` (SHA-256 `607d5d31e8bc5f87…`) and `damage.json` (`f74ddc33a546f140…`), whole hashes in `pipeline/avalanche_roads.py`, which refuses other files. Variances of the clusters (winter, storm, group): closures 0.22, 1.10, 1.03; damages 1.11, 1.90, 1.91. Expected in the test at the scale of the winters since 2008/09: 657 days with a closure, 233 with damage.

## 36. Results of the tests on Norwegian roads: damages passed, closures failed one criterion (2026-12-28)

Protocol 5f8e09c8, freeze 1a1d151b. Each test was run once (`data/logs/avalanche-15/test_closed.log`, `test_damage.log`).

| | Closures, 377 days and squares | | Damages, 227 days and squares | |
|---|---|---|---|---|
| order | area 0.877 against 0.804 and 0.799; larger in all samples | met | 0.876 against 0.822 and 0.830; in 100 and 99.4 % | met |
| timing | larger than without weather (0.696) in all samples | met | (0.660) in all samples | met |
| found | 5.8 against 2.7 %, 719 alarms each | met | **37.0 against 27.8 %**, 8,755 alarms each | met |
| valleys | rank correlation 0.653, asked for 0.80 | **not met** | 0.571, asked for 0.55 | met |
| winters | -72.8 against -78.8 | met | -80.5 against -79.6 | (reported) not met |
| size | 8 of 8 winters in the spread | met | 8 of 8 | met |
| record over law | 0.57 | reported | 0.98 | reported |

**Damages: passed.** The switch `damage` goes on with this law. Two limits: the winters are told apart no better than without weather, and for buildings and railways (78 spent days) the law found no more than the present rule. The rank of the valleys passes, but snowfall times terrain alone orders them better (0.653).

**Closures: failed**, the switch `release` stays off with this law. Days, winters and the spread are right; the valleys are not. The rate knows the release terrain of a square of 10 km, not how much road lies under it.

## 37. Closures again, and the level: protocol, fixed before the next unseen records are opened

### Closures: what section 35 got wrong, and a second test in British Columbia

The bar for the valleys was set from invented records whose places the law knows exactly. The real register moves: the recorded closures of Norway before July 2018 order the valleys of the time after it with a rank of only 0.753, so even the perfect memory of the old record fails 0.80. The verdict stands all the same, and the sealed slides are spent. (Looked at afterwards: the length of exposed road of NVDB type 824 lifts the rank from 0.63 to 0.66 and is no way out.)

**Law:** as in section 35, with the Norwegian slides to April 2026 as further development rows (`closures.json`). A law that never saw British Columbia orders its days and lines of 2006/07 to 2017/18 with an area of 0.890 against 0.795 for the snowfall, and its lines with a rank of 0.54.

**Unseen:** closures of the highways of British Columbia, winters **2019/20 to 2023/24**, November to April, all lines with at least 2 km2 of release terrain (DriveBC, Open Government Licence, read for the durations of closures by another round of this project; the new file was written by a script that prints its number of rows, 722, and its hash). November and December 2018 were in the development file, so 2018/19 is left out. The messages have another format from 2019 on. The weather is Daymet, as before.

Criteria as in section 35 with two changes, both from invented records that also hold a **lasting factor of every line that no law here can know** (blasting, sheds, the practice of the district; variance 2.1, from 2006/07 to 2017/18): *valleys* asks for a rank of at least **0.35** over the lines, and *winters* is reported only (five winters: power 72 %). *Size* asks for 4 of 5 winters. All of order, timing, found, valleys and size must hold.

| World (100 records each) | passes |
|---|---|
| the law is right, lines have their own factor | **91 %** |
| half as many closures recorded | 74 % |
| the snowfall is the law; no weather; all lines alike | 0; 0; 0 |

If it passes, `release` goes on with this law. If it fails, closures stay off and no further record is at hand.

### Level: one law for several services

**Law:** boosted trees for level 2, 3 and 4 or more on 27 quantities of the region and 4 of its surroundings, the same as in section 28 but only such as the game already computes, and a column that names the service. Fitted on Tyrol (all winters from 1993/94, the last five with four times the weight), South Tyrol (weight 0.5 of Tyrol) and Norway 2012/13 to 2019/20 (weight 0.2). The game uses the column of Austria. Settings were chosen on left-out winters:

| Winters left out | present law | Tyrol only | with South Tyrol and Norway |
|---|---|---|---|
| Tyrol, same level | 55.5 % | 64.4 % | **63.6 %** |
| other Austrian services | 57.5 % | 61.1 % | **61.9 %** |
| South Tyrol | 49.3 % | 45.5 % | **59.2 %** |
| level 3 or 4 shown, Tyrol (bulletins 30.5 %) | 34.1 % | 29.4 % | 30.3 % |
| level 4 found; false, Tyrol | 43; 29 % | 50; 26 % | 56; 29 % |

**Why section 31 failed:** a law without the column was judged on another service. This time the services of the test are those of the fit, in winters that nobody has looked at.

**Test 1, Austria, winter 2026/27, 1 November to 22 December 2026** (last whole day of the reanalysis today): this section names that winter as the test. The levels of both laws are committed before the ratings are downloaded. All Austrian services.

| | Criterion | in the early winters 2021/22 to 2025/26, left out |
|---|---|---|
| A1 | the same level on at least 1 point more of the region days than the present law | 5 of 5 |
| A2 | share of level 3 or 4 at most 2 points further from the bulletins than the present law | 5 of 5 |
| A3 | days at level 3 or 4 given and shown, of those given or shown: at most 2 points lower | 5 of 5 |

**Test 2, Norway, winters 2020/21 to 2025/26**, 23 regions, whole winters: what an early winter cannot show.

| | Criterion | 2017/18 to 2019/20 left out, together (and by winter) |
|---|---|---|
| N1 | the same level on at least 5 points more than the most frequent level of the region and month | 65 against 50 % (3 of 3) |
| N2 | share of level 3 or more within 10 points of the bulletins | 36.6 against 35.4 % (1 of 3) |
| N3 | at least 55 % of the days at level 3 or more found | 71 % (3 of 3) |
| N4 | level 4: right at least five times as often as its share of all days, and at least 10 % of its days found | met (2 of 3) |

Six winters together are asked for, so the single winters are the hard case. **Both tests must pass**, else the present law stays. The display "2 to 3" then gets a band around the chance of level 3 that marks the same share of days as today (22 %).

### Freeze of 2026-12-28

In `docs/research/avalanche-2026c/`: `closures.json` (SHA-256 `a408420c0087e20b…`), `level.json` (`1e5407dc1cb2f56b…`) and the levels of both laws in Austria from 1 November to 22 December 2026, `levels-2026-27.json` (`e67de72cc7ac46bb…`), computed from the weather alone. The ratings of that winter are downloaded after this commit.

## 38. Results of 2026-12-28: level passed in Austria and Norway, closures failed by the spread of the winters

Protocol c0621484, freeze 94d67919. Each test was run once (`data/logs/avalanche-15/test_columbia.log`, `test_level_no.log`, `test_level_at.log`). The 52 rating files of Austria were downloaded after the freeze (SHA-256 of all `3ae430a6ae7b26c5…`); they are compared only and not in the repository.

**Closures, British Columbia, 2019/20 to 2023/24:** 306 closures, 59 lines, 5 winters. **Failed.**

| | Result | |
|---|---|---|
| order | area 0.829 against 0.656 (snowfall) and 0.725 (times terrain), larger in all samples | met |
| timing | larger than without weather (0.694) in all samples | met |
| found | 4.6 against 2.6 % with 230 alarms each, more in 99.5 % | met |
| valleys | rank of the lines 0.473, asked for 0.35 | met |
| winters | -41.8 against -39.6 without weather | (reported) not met |
| size | 3 of 5 winters in the spread, asked for 4; record 58, 51, 101, 64, 32, law 66, 46, 51, 82, 62; ratio of the sums 0.99 | **not met** |

The law puts closures on the right days and lines, better than the snow rule in two countries, but it is too sure of whole winters: it expects 51 closures in 2021/22 and 101 came. The variance between winters was estimated from twelve winters at its lower limit (0.02). A wider one would have to be tested again, and no unseen record with several winters is left. **The switch `release` stays off.**

**Level, Austria, 1 November to 22 December 2026:** 2,975 region days. **Passed.**

| | New law | Present law | Bulletins | |
|---|---|---|---|---|
| A1 same level | **62.5 %** | 58.6 % | | met |
| A2 level 3 or 4 | 37.8 % | 42.0 % | 33.3 % | met |
| A3 given and shown, of given or shown | **0.657** | 0.604 | | met |
| level 4, region days (reported) | 91 | 257 | 106 | |

**Level, Norway, 2020/21 to 2025/26:** 20,672 region days. **Passed.**

| | Result | |
|---|---|---|
| N1 same level | 61.8 against 50.3 %; by winter 59.1 to 63.1 % | met |
| N2 level 3 or more | 29.6 %, bulletins 28.2 % | met |
| N3 days at level 3 or more found | 64.6 % | met |
| N4 level 4 | right on 42.6 % of the 258 days shown, given on 2.0 %; 27.0 % found | met |

**Consequences.** The new level law and the new trigger of the damages go into the game. Spent now: all slides on Norwegian roads, the closures of British Columbia to 2023/24, the Norwegian warnings to April 2026, and the Austrian ratings of the winter 2026/27 to 22 December.

## 39. The laws in the game (2026-12-28)

**Damages.** The frozen law gives a rate; the game needs a limit. It is 0.004459, the value with as many trigger days in Austria, November to April 1961/62 to 2022/23, as the snowfall rule of `hazards.toml` (25,562; the Rust model gives 25,565 with the rounded limit), each followed by two quiet days. No damage in Austria entered the choice.

| | Snowfall rule | Law |
|---|---|---|
| trigger days November; December; January; February; March; April | 4,322; 4,977; 5,489; 4,204; 4,146; 2,424 | 697; 2,867; 6,776; 7,042; 6,078; 2,102 |
| units with any | 295 | 422 |
| trigger days a winter, least; median; most | 75; 379; 1,109 | 23; 318; 1,522 |
| days of the Austrian cadastre with a trigger (**used in the fit**, so no test) | 35.4 % | 47.9 % |

**Level.** The Rust model gives the levels of the frozen file on all 7,280 region days from 1 November to 22 December 2026, for the forests and for the ordered law. The display "2 to 3" marks a level 2 or 3 whose chance of level 3 or more lies within 0.150427 of the limit 0.45: 22 % of the region days of Tyrol in the winters 2021/22 to 2024/25, each left out of the fit. On all region days of 2021/22 to 2025/26 it marks 18.4 %, the bulletins have level 2 on 61.6 %, level 3 on 28.7 % and another level on 9.7 % of them, and the bulletin lies in the shown range on 69.1 % of all region days. This display was not tested on unseen days.

**What the closures need.** The laws put closures on the right days and lines. Not settled are the number by valley (Norway) and the spread of the winters (British Columbia: twelve winters gave a variance between winters at its lower limit, and one of five test winters had twice the closures expected). A wider spread can be fitted at once but needs a test on winters not used here, at least five with a dated cause "avalanche". No open archive with these was found. Sources that only the owner can ask for or register with:

| Source | What it has | What is needed |
|---|---|---|
| ASFINAG, provinces, ÖBB-Infrastruktur | closures of Austrian roads and railways by avalanche danger | request; no archive is open |
| DriveBC, British Columbia | closures from 2024/25 on, open licence | only time: the weather of Daymet for 2025 and 2026 |
| Colorado, CDOT and CAIC | closures and avalanches at roads by day, decades | records request or account |
| Trafikverket, Sweden | road closures | key for the interface |
| Vegagerðin and the Icelandic Meteorological Office | closures and avalanches at roads | request; no archive and no licence stated |
| Cantons of Uri and Bern | closures and event cadastre | request (Bern: the server has not answered since 2026-12-26) |
| France, EPA (INRAE) | avalanche events since 1900 | licence for commercial use |
| Trentino, Valle d'Aosta | event registers | licence unclear |
| SLF | older bulletins as data, for the level | request |
