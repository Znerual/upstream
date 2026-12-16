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
| lakes and reservoirs remove nitrogen at 6.8 m a year, not 0.1 m a day | 0.30 | 0.89 | 0.37 | 0.88 |
| lakes start at their steady state, outfalls placed by the gauges | 0.30 | 0.89 | 0.35 | 0.88 |
| lakes 4.6, reservoirs 9.1 m a year (medians of the paper) | 0.30 | 0.89 | 0.35 | 0.90 |

Danube at Wildungsmauer 1.05 to 1.56 mg/L N (measured 1.96), Traun at Gmunden 0.31 to 0.46 (0.50). Median ratio over all 96 now 0.87.
Halving the removal velocity of the streams gives 0.29 and 0.35: no clear gain, not adopted.

The removal velocity was first quoted from memory as 6.8 m a year. Harrison et al. 2009 (Biogeochemistry 93, 143-157, read) give it as
the mean of 80 lakes; their model takes the medians, 4.6 m for lakes and 9.1 m for 35 reservoirs, and so does the game now. The
choice follows the paper, not this comparison, which hardly tells the two apart.

| 5 km map, resolved rivers | Number | Before: mean abs. log | within x2 | ratio | After | within x2 | ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| half 0 | 69 | 0.38 | 0.81 | 0.86 | 0.31 | 0.88 | 0.88 |
| half 1 | 54 | 0.51 | 0.72 | 0.72 | 0.42 | 0.78 | 0.77 |
| all, below 50 km2 | 12 | 0.30 | 0.83 | 0.82 | 0.30 | 0.83 | 0.82 |
| all, 50 to 150 km2 | 19 | 0.52 | 0.58 | 0.59 | 0.48 | 0.63 | 0.70 |
| all, 150 to 1000 km2 | 42 | 0.41 | 0.86 | 0.79 | 0.32 | 0.90 | 0.81 |
| all, above 1000 km2 | 50 | 0.46 | 0.76 | 0.79 | 0.36 | 0.86 | 0.88 |

The gain is in the rivers below lakes and cuts; the small streams hardly change, and they are too low, not too high. The 26 mg/L was one
unit: the plant of Jaromerice (9,900 persons) stood on a 30 km2 brook. With the runoff limit of the nearest gauges it stands on the
Rokytna; the unit falls from 18.1 to 4.4 mg/L.

**Open.** A doubled removal velocity of the streams was not run. Too low remain the Muehlviertel (Feldaist 3.8 measured, 1.6
simulated; one national surplus per hectare) and the lower Traun and Krems. Krems at Ansfelden is placed on the Traun and Gailitz
on a ditch; both still count. Three boundary values are means of Austrian stations, of which Mils is also in the comparison.
Boundary water has no dissolved solids yet.

Reproduce: `river_quality PACKAGE 2013 2015 2019 OUT.csv` (example of upstream-godot), then `pipeline/quality_compare.py`.
