# 2026-12-23: Hydropower sizing and the merged energy balance: reference campaigns measured again

The plants are now sized against the simulated mean flows (entry 2026-12-23-01), and the hourly electricity balance with the parks of the
player (entries 2026-12-22-07 and 2026-12-23-05) is merged and off. Both touch the code of every campaign, so the references of the grades
and the scenarios were measured again: campaigns to 2100 and every scenario of the three packages, passive and scripted, seeds 1 to 3,
elections held (96 runs, merge commit f0cc732). "Before" is entry 2026-12-22-05 for the Ybbs and 2026-12-22-06 for Austria.

**The energy merge moves nothing while the balance is off**: a passive campaign of Austria to 2100 (seed 1) on the commit before the
merge (36b9c52) and on the merge agree in every season and in the scores. Only this one run was compared; the scripted play was not.

**Austria**, points, means of the seeds:

| To | Passive: before | now | Scripted: before | now |
|---|---:|---:|---:|---:|
| 2000 | 47.7 | 47.8 | 51.7 | 51.7 |
| 2050 | 49.5 | 49.5 | 57.3 | 57.4 |
| 2100 | 49.0 | 49.1 | 58.6 | 58.5 |

Single seeds move by up to 0.5 points in the scripted run. The differences of the means are smaller than the spread of the seeds (up to 2.2 points passive,
1.4 scripted). **Ybbs at Opponitz and at Greimpersdorf**: all campaigns and scenarios as before.

**Every scenario target holds** and none was changed: with each seed the scripted run meets all targets and the passive run misses at least one,
and no single objective changed between met and missed. On Austria the ecology index of the scenarios moves by at most 0.0014, the standing
abroad by 0.2, and the debt of the scripted seed 2 by up to 0.03 % of the GDP. Margins of
the scripted runs under 1 % of the target:

| Scenario | Objective | Target | Scripted, seeds 1 / 2 / 3 |
|---|---|---:|---|
| The rivers come back, Austria | ecology index | 0.548 | 0.5699 / 0.5488 / 0.5652 |
| The floods of 2002 to 2013, Austria | damage, million EUR, at most | 5,300 | 5,281 / 5,234 / 5,285 |
| Water for the recovery, Greimpersdorf | safe water | 0.958 | 0.9636 (all) |
| Water for the recovery, Opponitz | safe water | 0.960 | 0.9635 (all) |

The thinnest one, "The rivers come back" with seed 2, passes by 0.0008 (before 0.0001).

**Hydropower** of the merged code (`example hydro_years`, Austria, seed 1, no action, from 2000): 37.60 TWh a year in 2005-2023 against 38.87 of the
record (-3.2 %, r 0.89, RMSE 1.70 TWh), as in entry 2026-12-23-01.

Logs: `data/logs/integ-1223/` (`meas/`, `base-water/`, `base-merged/`, `hydro/`, `summary.py`, `summary.txt`).
