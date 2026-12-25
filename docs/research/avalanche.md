# Avalanches from a layered snowpack and wind drift: research, data, design and prototype

State: phase 0 finished 2026-12-25 (research, data, prototype, design). Nothing in the game has changed. Section 1 was
committed before any model result was compared with a record (commit e080d1f).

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
| Threshold wind, transport rate, shear strength, skier stress, wet snow | Li and Pomeroy 1997; Tabler; Jamieson and Johnston 2001; Foehn 1987; Yamanoi and Endo 2002 | **not read** | Constants taken from memory. They must be checked in the papers before they enter Rust |

SNOWPACK and Alpine3D (LGPL), RAMMS (commercial) are references only. No code was copied.

## 4. Data and licences

Every folder under `data/logs/avalanche/raw/` has a `SOURCE.txt`.

| Source | Content | Licence | Verdict |
|---|---|---|---|
| Avalanche.report, Tyrol | Danger levels 1993 to 2006, 2010 to 2018 (CAAML), 2018 on (JSON); PDF from 1960 | CC BY 4.0, open data page read | May ship with attribution; used offline. `transport.md` says that no licence was found; that is out of date |
| Avalanche.report, ratings of other services | Danger levels in Europe from 2021 | Excluded from the CC BY licence | Offline only |
| EnviDat 53 (Techel 2018) | Highest level in the Alps, 2011/12 to 2014/15 | ODbL | Offline only |
| EAWS micro regions | Region polygons | CC0 | Ships |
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

1. **Phase 1, core.** `avalanche/` in Rust: columns, drift, stability, danger level; offline step for terrain classes and wind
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
