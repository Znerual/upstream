# 2026-12-27: Irrigation: unserved share was the same refill counted several times, area by district

Record, trace and criteria, written before the change: `docs/research/irrigation-record.md` (commit 9a4d6f6e). Passive campaign from 2002, seed 1, `irrigation_trace`.

**Finding.** 49 to 70 % of the irrigation demand of every summer from 2002 to 2023 was unserved. Most of it was no missing water. A field asked for its whole refill, got a part, and asked for the whole refill again some days later; the report adds the requests up.
Against a run with unlimited farm wells the fields lacked 13 % of the year's water. The larger fault lay behind it: the game irrigated 17,843 ha spread evenly over Austria instead of about 65,000 ha in the dry east.

**Rules changed.** Daily depth of the equipment (`max_net_mm_day = 7.5`); no pipe loss on the farms' own wells; irrigated area by district (`irrigation_districts.csv`, BMLFUW study of 2011) with a growth from 8 % in 1960 to all of it in 1995; normal yields of the food system from the new areas.

**Criteria, checked once.**

| No. | Criterion | Bound | Before | After | |
|---|---|---|---:|---:|---|
| 1 | Withdrawn, mean 2002 to 2023, million m3 | 46 to 104 | 20.2 | 70.2 | passes |
| 2 | Withdrawn in 2022 | 36 to 82 | 25.2 | 77.3 | passes |
| 3 | Marchfeld, mean | 14 to 39 | 2.4 | 21.7 | passes |
| 4 | Seewinkel, Parndorfer Platte, Heideboden, 2022 | 8 to 18 | 1.4 | 18.1 | **fails**, by 0.1 |
| 5 | Weinviertel, mean | 1.7 to 6.8 | 4.0 | 11.2 | **fails** |
| 6 | Unserved in summer, Austria | 10 %, drought years 20 % | 49 to 70 % | 0 % | passes |
| 7 | The same in the Marchfeld, Seewinkel, Weinviertel | 15 % | mean of the year 14, 49, 52 % | 0 % | passes |
| 8 | Groundwater level against eHYD, error of the yearly anomalies 2003 to 2019, m | at most +0.10 | 0.246, 0.187, 0.338 | 0.246, 0.217, 0.342 | passes |
| 9 | Groundwater nitrate, mean absolute log ratio, halves 0 and 1 | at most +0.01 | 0.47, 0.41 | 0.47, 0.41 | passes |

Order of the regions in 7 and 8: Marchfeld (131 wells), Seewinkel (75), Weinviertel (41).

- **Criterion 5 is a real error of place.** Of the 10,000 ha in the box 3,000 lie in the north of the district Gänserndorf, whose area belongs almost wholly to the Marchfeld. The table spreads the area of a district evenly over its crops. Another part is no error: 1,900 ha belong to the district Tulln, which the source counts elsewhere. Before the change the region passed with an area that was right by accident.
- **Criterion 4** exceeds its bound by half a percent. The survey of 2022 has 12.0 for the whole Burgenland. The box also holds 2,300 ha of the district Bruck in Lower Austria. The estimates for the Seewinkel alone are 6 to 17.
- **Criteria 6 and 7 pass partly by construction.** The farm wells are sized for the daily depth of the fields, so capacity never binds. They show that the false shortage is gone. They do not show that the wells of real farms suffice.
- **Not reproduced: the restriction of 2022 in the Seewinkel** (4 of 18 sub-regions). The game has no such rule. The swing between years stays too small: 53 to 80 million m3, in the record 18 to 144.

**What else moved.**

| | Before | After |
|---|---|---|
| Groundwater level, mean change 2002 to 2023, m | | Marchfeld -0.23, Seewinkel -0.45, Parndorfer Platte and Heideboden -0.50, Weinviertel -0.08 |
| Correlation of the yearly level with the wells, Seewinkel | 0.70 | 0.63 (Marchfeld 0.56 and Weinviertel 0.62 stay) |
| Lowest 7-day flow of summer, mean 2002 to 2023, m3/s | March at its mouth 70.8, a small river north of the Seewinkel 0.71, streams of the Marchfeld 0.65 and 0.54 | 70.4, 0.46, 0.44, 0.45 |
| Groundwater nitrate, mg N/L (measured) | Marchfeld 14.34 (10.97), Seewinkel 19.16 (7.50), Heideboden 16.74 (4.83) | 14.20, 19.12, 16.72 |
| Gap of the rule on lasting losses, mean of the summers 2002 to 2023, % of GDP | 0.19 | 0.00 |
| Losses of the solver, mean 2002 to 2023, million EUR a year | 45 | 6 |
| Yield of the food system against normal, 1950 to 1979, 2002 to 2023 | 1.015, 0.999 | 0.994, 0.998 |
| Consumer price index of food, 2002 to 2023 | 1.0041 | 1.0041 |
| Household water not delivered, passive campaign 1950 to 2050 | 0.5 % | 0 |
| Score to 2050, passive, seed 1 | 50.2 | 50.9 |
| Score to 2050, steady, seed 1 | 57.6 (poor) | 55.8 (good) |

- **The towns are no longer short, and this changes the game.** The repeated requests also emptied the wells that a unit's town and farms share. Without them the steady strategy built 3 wells instead of 10,187 (1.1 billion EUR) and no reservoir up to 2050. The household shortage of the old version fell almost only into spring and summer, which fits this cause; how much of it the
  larger spare capacity of the farm wells now hides (open point 2) was not separated.
- **Scores** differ through elections and laws as well as through water; one seed cannot tell them apart. No target or grade was changed. The references have to be measured again.
- **The nitrate of the Seewinkel and the Heideboden stays 2.6 and 3.5 times too high.** Irrigation is not the cause.
- **Yields before 1995** are 2 % lower, because less is irrigated than in the normal years 1991 to 2020. The production trend of the record contains the same growth, so a small part is counted twice.

**Growth of the area**: campaign from 1950: 5 to 6 million m3 a year on 4,900 ha up to 1960, 23 in 1970, 42 in 1980, 58 in 1986. The record has 53 in 1995.

**Package.** Rebuilt with `build_country.py --steps irrigation,display --out` in 760 s with other work running. Against main's package it differs in `irrigation.toml`, `unit_scale.csv`, `water_use.toml` (a comment), the paths in `basin.json`, the manifest, and 22 zone files of earlier fits that main's folder still holds and the exporter no longer writes.

**Open.** (1) A finer map of the irrigated area inside the districts. (2) Farm wells and town wells of a unit are one source, so a town can use the spare capacity of the farms; that capacity is now larger. (3) A pumping quota caps irrigation at the permit of the small public demand of agriculture. (4) The irrigation programme of the player still adds up to twice the area, now 131,000 ha on 65,000, more than the 155,000 ha that can be irrigated in all. (5) `austria-5km` has not been rebuilt and keeps the even spread.

**Merge gate** (`scripts/gate.sh merge --changed-results`, commit da990855 on main 6f535006): all stages pass. Resumed and uninterrupted runs are equal in each of the three campaigns. All three (ybbs, austria, austria-2023) differ from main, as intended: the daily depth, the growth of the area and the wells outside the public network act in the catchment packages too.
