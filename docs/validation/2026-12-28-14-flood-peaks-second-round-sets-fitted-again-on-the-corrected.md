# 2026-12-28: Flood peaks, second round: sets fitted again on the corrected rain, hit rate 0.38 to 0.48 on unseen gauges, limit 0.50 missed, off

Branch `game/flood-peaks-2` off main 41dd2d90. Protocol, diagnosis, all 60 forms of the round and the test: `docs/research/flood-peaks.md`, sections 9 to 14.
Protocol commit 694b3ea9, freeze 937db859, then one test. **Negative result: two of nine criteria fail; nothing changes in the game.**

### Form (number 63)

Rain corrected by gauges and local stores whose velocity follows the flow, as in round 1; one countrywide rule for the parameter sets (faster and sooner quick flow, a wider change from snow to rain, a larger
share of saturation runoff); the choice of sets and the precipitation factors fitted again on 1963 to 1992. At development gauges left out of the fit by river system the hit rate rose from 0.41 to
0.55 and the median KGE from 0.72 / 0.68 to 0.76 / 0.73.

### Test (93 gauges never used before, 591 floods above HQ10; KGE with 87 gauges of 50 to 100 km2 more)

| Criterion | Limit | Main | New | Result |
|---|---|---|---|---|
| hit rate at HQ10, 3 days | >= 0.50 | 0.379 | 0.475 | **fails** |
| false alarm ratio | <= 0.50 | 0.611 | 0.483 | holds |
| mean annual maximum, median (quartiles) | 0.90-1.10 (0.75-1.25) | 0.90 (0.72, 1.04) | 0.94 (0.78, 1.15) | both hold |
| factor of the return period 2002 / 2005 / 2013 | <= 3 | 1.9 / 7.1 / 2.2 | 1.7 / 2.9 / 1.7 | holds |
| median KGE 1963-1992 / 1993-2023 | main - 0.019 | 0.602 / 0.608 | 0.632 / 0.647 | holds |
| median KGE of logarithms | main - 0.02 | 0.624 / 0.628 | 0.685 / 0.651 | holds |
| median error of Q95 | main + 0.02 | 0.301 / 0.270 | 0.298 / 0.360 | holds / **fails** |
| better than main in hits and false alarms | | | both | holds |

The set is harder than that of round 1: 59 of the 93 gauges are smaller than 200 km2. A regression on the same rain reaches 0.48 there, with the flows of the model added 0.50, so the
rain between the stations is probably the limit and not the fit of the model. The Q95 limit is a third of its own resampling error (0.059); this was not computed beforehand. Next steps: section 14 of the note.
