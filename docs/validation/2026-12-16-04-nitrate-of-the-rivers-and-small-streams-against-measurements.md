# 2026-12-16: Nitrate of the rivers and small streams against measurements

Question: the small streams of the 5 km map showed up to 26 mg/L nitrate-N and had never been compared with measurements.

**Data.** Means 2015-2019 of the Austrian stations (BML Nitratbericht 2024) and nitrate 2023-2025 of 96 stations in Upper
Austria (CC BY 4.0; divided by 1.1, the median ratio at shared stations). Stations are placed by the catchment of their water
body: about 30 of 98 had stood on a ditch or on the main river, also in the nitrate comparison of 2026-11-24-09. "Resolved"
means a catchment within 50 % of the unit's. Two halves by river name; changes decided on half 0. Passive runs from 2013, means
2015-2019; mean absolute logarithm of simulated over measured, and the share within a factor 2.

| 10 km map, one change after the other | Half 0 (56) | within x2 | Half 1 (40) | within x2 |
|---|---:|---:|---:|---:|
| before | 0.37 | 0.84 | 0.39 | 0.85 |
| boundary water carries its measured nitrate and phosphorus | 0.33 | 0.88 | 0.39 | 0.88 |
| lakes remove nitrogen at 6.8 m a year, not 0.1 m a day | 0.30 | 0.89 | 0.37 | 0.88 |
| lakes start at their steady state | 0.30 | 0.89 | 0.35 | 0.88 |

Danube at Wildungsmauer 1.05 to 1.56 mg/L N (measured 1.96), Traun at Gmunden 0.31 to 0.44 (0.50). Median ratio over all 96 now 0.86.
Halving the removal velocity of the streams gives 0.29 and 0.35: no clear gain, not adopted.

**5 km map**, after all changes (123 resolved rivers): half 0 0.32, half 1 0.44; median ratio 0.82 below 50 km2 (12 rivers), 0.61 at
50 to 150 km2 (19), 0.79 at 150 to 1000 km2, 0.88 above. The small streams are too low, not too high. The 26 mg/L was one unit:
the plant of Jaromerice (9,900 persons) stood on a 30 km2 brook. With the runoff limit of the nearest gauges it stands on the
Rokytna; the unit falls from 18.1 to 4.4 mg/L.

**Open.** The 5 km map before the changes was not run on this comparison, nor was a doubled removal velocity. Too low
remain the Muehlviertel (Feldaist 3.8 measured, 1.6 simulated; one national surplus per hectare) and the lower Traun and Krems.
Krems at Ansfelden is placed on the Traun and Gailitz on a ditch; both still count. Three boundary values are means of Austrian
stations, of which Mils is also in the comparison. The number of Harrison et al. 2009 is quoted from memory. Boundary water has no
dissolved solids yet. The effect on scores and scenarios is not measured.

Reproduce: `river_quality PACKAGE 2013 2015 2019 OUT.csv` (example of upstream-godot), then `pipeline/quality_compare.py`.
