# 2026-12-25: Avalanches from a layered snowpack and wind drift, prototype against bulletin, events and closures


Command: Python prototype in the working copy (`data/logs/avalanche/scripts/`: `prep.py`, `wind.py`, `snowpack.py`, `levels.py`, `evaluate.py`, `exposure.py`; not versioned, no code of the game changed). Method, sources and all results: `docs/research/avalanche.md`.

**Question.** Does a reduced layered snowpack with wind drift, driven by the weather of the game, match danger levels, recorded avalanches and closures better than the three-day snowfall used today?

**Set-up.** 5,276 slopes (unit, band, aspect), 1950 to 2023. The snowpack is not fitted; only the last step to the danger level and to a recorded avalanche is, with the same method for every model. Fit: winters 1993/94 to 2010/11 without 1998/99 (13 winters with data). Test: 1998/99 and 2011/12 to 2022/23. The split was committed before the comparison (e080d1f); deviations are listed in the research page.

**Results on the test winters.**

| Test | Three-day snowfall of the unit | Snowfall at the release bands, season | The same with ten-day memory | Layers and drift | Outcome |
|---|---|---|---|---|---|
| Same danger level, Tyrol, 22,340 region days | 48.5 % | 53.3 % | 53.4 % | 57.0 % | better by 3.9 points (1.7 to 5.3) over the second column |
| Same danger level, other services, 15,467 region days, never fitted | 44.4 % | 45.6 % | 49.8 % | 55.9 % | better |
| Level 4 or 5: hit rate, false alarms | 0.60, 0.56 | 0.60, 0.57 | 0.63, 0.60 | 0.61, 0.55 | **no gain**; the 50 mm rule of the game has 0.51, 0.52 |
| Days at level 4 or 5 per winter (bulletin 6.7) | 9.3 | 9.1 | 10.4 | 9.1 | too many |
| Recorded avalanches, area under the curve | 0.920 | 0.945 | 0.957 | 0.960 | **no gain** over the memory |
| Hits on the 1 % most dangerous unit days | 47 % | 54 % | 59 % | 56 % | **no gain** |
| Unit days with avalanches 1998/99 and 2018/19 (record 138 and 192) | 29, 35 | 43, 40 | 64, 56 | 51, 37 | **failed**, 3 to 5 times too few |
| Arlberg railway closures found at 5 alarm days a winter (of 8) | 5 | 6 | 6 | 8 | better, few events |
| The same at 2 alarm days | 2 | 4 | 5 | 4 | no gain |

The first column of the closures is the plain three-day sum of the wettest unit. Drift adds 1.9 points of agreement (0.7 to 3.3); a wind direction from another year does as well. Six layers with two steps a day score the same as ten layers with four, for 0.17 s instead of 0.36 s per winter season on three threads.

**Reading.** The layers improve the everyday danger level, mostly between levels 2 and 3. The dangerous days are found by snowfall alone. The great avalanche winters need a release law in which avalanches cluster.

**Decision.** Phase 1 (layers, drift and danger level beside the present snow store) is worth building in the small variant. The release law of phase 2 must keep snowfall as an input and be fitted with regional clustering. Nothing is switched on by this entry.
