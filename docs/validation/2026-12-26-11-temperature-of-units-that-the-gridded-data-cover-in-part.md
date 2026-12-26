# 2026-12-26: Temperature of units that the gridded data cover in part

Question: unit 976, on the railway Bludenz to Feldkirch, is 2 K too warm in summer against its neighbours at the same height. Why, and where else?

**Cause.** SPARTACUS ends at the border. A unit across it had the mean of its covered cells. Of unit 976 (mean height 1,289 m) 53 % are covered, and that part is the valley (954 m on average); the mountains lie in Liechtenstein. Three things follow from the same mistake:

1. Units covered in part have the temperature of the covered part.
2. **All 288 units on German data.** HYRAS is matched to SPARTACUS by the means of 33 border units, each source over its own side of the border. Where one side lies higher, the difference in height went into the matching. The daily maximum was shifted by -0.49 K on average; without the mistake it is +0.04 K. 64 units were more than 1 K too cold, some 1.7 K.
3. The 153 units abroad on reanalysis take the shift of the nearest unit with gridded data, which holds that unit's height above its reanalysis nodes, not their own.

**Repair** (`upstream-cli forcing --elevation-raster`, `climate::elevation_gradient`). Temperatures are moved from the height of the covered cells to that of the unit, with the monthly gradient of the complete units within 75 km (least squares on height and position; 6.5 K/km where fewer than 8 units or no relief). The same holds for the border units of the matching, and for the shift of the units on reanalysis, whose nodes get their height from the mean surface pressure. Precipitation is not touched: it is identical in every unit and day.

**Choice of the gradient**, on complete units with known answer, monthly means 1961-1990, root mean square error in K:

| | None (before) | 6.5 K/km | Units within 75 km (adopted) | Cells of the unit itself |
|---|---:|---:|---:|---:|
| Unit cut by a line, 60 % kept: SPARTACUS, 290 units | 0.68 | 0.38 | 0.12 | 0.09 |
| The same, HYRAS, 25 units | 0.39 | 0.24 | 0.07 | 0.07 |
| Shift from the nearest unit, SPARTACUS: minimum / maximum | 0.70 / 1.08 | 0.62 / 0.37 | 0.36 / 0.25 | |
| The same from a unit at least 60 km away | 1.23 / 1.56 | 1.28 / 0.84 | 1.00 / 0.70 | |

The cells of the unit are slightly better for the first case, but give nothing for the third; one method serves all.

**Outliers.** Summer mean 1991-2020 against the median of the touching units, moved to the same height by 6.5 K/km, 1,200 units:

| Difference | Before | After |
|---|---:|---:|
| above 0.5 K | 68 | 15 |
| above 1 K | 14 | 0 |
| above 1.5 K | 8 | 0 |
| root mean square, summer; winter | 0.28; 0.48 | 0.15; 0.44 |

Before, above 1 K: with three neighbours or more 393 (+2.1), 877 (+2.0), 976 (+2.0), 272 (+1.7), 490 (+1.6), 747 (-1.4), 444 (+1.1), 307 (+1.1) and 926 (-1.0); with two neighbours, at the rim of the map, 1205, 1170, 1213, 1137 and 1141. Units 272, 490 and 444 were right and their neighbours too cold. Highest now: 829 (-0.8), 136 (-0.7), 1161 (+0.7). The winter differences that stay are inversions, which 6.5 K/km does not describe.

**Checks that were not used for the choice**

- Stations: summer bias at Feldkirch (unit 926) from +0.65 to +0.25 K, winter +0.85 to +0.57. Of the 18 stations five more lie in changed units; their bias moves by at most 0.08 K, two of them for the better in summer (Kufstein, Bludenz), three for the worse (Bregenz, Villach, Salzburg).
- Gauges, runoff 1963-1992 and 1993-2023, 422 scores: 34 better by more than 0.01 KGE, 11 worse; median 0.775 and 0.746 (before 0.776 and 0.747). Better: Drau at Arnbach (-0.35 to 0.04), Gailitz, Danube from Donauwoerth to Hofkirchen (+0.02 to +0.04). Worse: Wertach (-0.05), Isar at Munich (-0.04, -0.02), Thaya (-0.03). The parameters of the Bavarian zone were calibrated on the weather that was too cold.
- Sediment gauges: 21 of 30 within a factor of 2, as before.

**Effect, 1991-2023**

| Unit | Mean temperature | Evapotranspiration, mm a year | Snow, mean mm | Days with snow | Days of 30 C and more |
|---|---:|---:|---:|---:|---:|
| 976 | -1.9 K | 667 to 612 | 9 to 25 | 69 to 112 | 2.5 to 0.1 |
| 877 (Rhine) | -2.2 K | 747 to 669 | 1 to 2 | 13 to 36 | 12.5 to 3.0 |
| 926 | -0.4 K | 711 to 700 | 1 to 2 | 21 to 25 | 8.4 to 6.8 |
| 806 | -0.5 K | 562 to 549 | 127 to 145 | 192 to 203 | 0 |
| 668 | -0.7 K | 687 to 658 | 4 to 5 | 46 to 58 | 7.9 to 3.8 |
| 1170 (upper Drau) | +2.0 K | 542 to 595 | 104 to 53 | 215 to 173 | 0 |
| 530 (Isar, Munich) | +1.7 K | 544 to 609 | 4 to 2 | 52 to 31 | 3.3 to 10.5 |

- Units that change by more than 0.25 K in the yearly mean: 258, of them 178 German, 44 Czech and 21 Austrian. Evapotranspiration of the 74 units above 1 K: -55 mm a year in the 10 colder, +44 mm in the 64 warmer ones. Mean of the Austrian units -0.02 K and -0.7 mm.
- **Railway Bludenz to Feldkirch**, days with a daily mean of 24.1 C at the height of the line: unit 976 from 29.8 to 10.9 a year, beside 7.1 (926; before 8.9) and 10.7 (977). The heat excess of the entry 2026-12-26-02 was this fault.
- Units with glaciers move by at most 0.24 K (but for unit 1136, which has next to no ice).

**Not done.** The packages hold the old weather until they are built again. The catchment packages (`build_region.py`) do not pass the option: their units lie inside Austria but for the rim of the upper Oetztal. Vapour pressure, radiation and precipitation of the units covered in part are still those of the nodes or of the covered part.
