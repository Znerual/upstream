# 2026-12-26: The corrected unit temperatures: what they move in the Austria package

Question: the package of 2026-12-26 holds the weather of entry 2026-12-26-11. Which validated figures move, and what must be fitted again?

Before: the package of 2026-12-23; after: the package of 2026-12-26. Its weather is bit-identical to the one used for entry 2026-12-26-11, so the figures for runoff, snow and sediment gauges there hold for the package.

| Figure | Before | After | Decision |
|---|---:|---:|---|
| Runoff, median KGE 1963-1992 (187 gauges) | 0.776 | 0.775 | none |
| Runoff, median KGE 1993-2023 (235 gauges) | 0.747 | 0.746 | Bavarian zone: own entry |
| Sediment gauges within a factor of 2; score | 21 of 30; 0.553 | 21 of 30; 0.552 | none |
| Heat days at 18 stations by railways, held out (record 6.5 a year) | 8.6 | 8.4 | limits stay |
| Cold days to -15 °C, the same (record 1.5) | 1.5 | 1.5 | limits stay |
| **Glacier area 2015, km² (survey 310)** | 365 | 374 | **fit the factors again** |
| Region days of the avalanche model with the same level, 1961-2023 | | 99.4 % | table to be computed again |

**Snow.** No snow record of the whole country is in the repository, so only the change is known: in the units of the table of entry 2026-12-26-11 up to 43 days more or 42 days fewer with snow a year. This is a change of the model, not a check of it, and a limit of this entry. Two free records would fill the gap: the daily snow depth of the GeoSphere stations (CC BY 4.0), and SNOWGRID-CL of GeoSphere (snow depth and water on 1 km from 1961, CC BY 4.0), which is a model run on gridded weather itself. Neither was fetched.

**Heat and cold on the lines.** The limits of entry 2026-12-26-02 (24.1 °C for heat) were fitted on 1961-1992. A new fit gives 24.0 °C and would raise the held-out days from 8.4 to 8.9, further from the record of 6.5. The mean error by station falls with the old limit from 2.8 to 2.7 days. Nothing was refitted.

**Glaciers.** The precipitation factor of every glacier is fitted so that the modelled area of 1998 meets the survey. `country glaciers`, ice inside the outlines of 1969:

| | 1998 | 2006 | 2015 | 2022 |
|---|---:|---:|---:|---:|
| Survey, km² | 450 | 399 | 310 | 278 |
| Factors in use, old weather | 466 | 422 | 365 | 310 |
| Factors in use, new weather | 471 | 430 | 374 | 320 |
| Fitted again, old weather | 449 | 400 | 338 | 283 |
| **Fitted again, new weather** | 449 | 400 | 339 | 284 |

- 1998 is the target of the fit; 2006, 2015 and 2022 are held out.
- **The factors were out of date before this correction.** They are from 2026-12-16, older than the rain day (12-18) and the present parameters of the glacier donor. That cost 16 km² in 1998 and 27 km² in 2015; the new weather adds 5 and 9.
- Mean balance of the four calibration glaciers, observed -654 mm a year: -575 before, -559 with the new weather, -655 fitted again. Seven other glaciers, observed -893: -796, -783, -845. Their error of a single year stays (338, 342 and 339 mm), and the change after 1999 becomes slightly weaker (-440, -443, -394; observed -506).
- Mean factor by area 1.35 in use, 1.26 fitted again; 6 of 134 groups at a bound (9 before).
- Cost: half a minute with one thread. The step `glacier_balance` skips an existing table, so it needs `--force`; the package then needs the step `display`. The table is not in the repository.

**Avalanche level**, model against model, November to April (`avalanche_hindcast --from 1960`); no ratings of the warning services were read:

| | Before | After |
|---|---:|---:|
| Region days at level 4, 1961-2023 | 3.34 % | 3.35 % |
| the same, winters 2018/19 to 2022/23 | 3.08 % | 3.10 % |
| the same, Vorarlberg | 4.30 % | 4.49 % |
| Regions at level 4 on 4 February 2023 | 108 | 109 |
| Regions that reach level 4 in the winter 2022/23 | 122 | 124 |

No level moves by more than one step. Most changes are in Vorarlberg (2.7 % of its region days), none in Lower and Upper Austria. The return values of the snowfall change in 148 of 505 units, by up to 29 mm in 15 days (unit 1191). The table "Figures the views may quote" (`docs/modules/avalanche.md`) was computed on the old weather. Its shares of agreement need the ratings, which are not in the repository, so they are not renewed here; by the changes above they can move by some tenths of a per cent.
