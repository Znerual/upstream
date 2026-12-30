# 2026-12-30: False floods of 1975, 2009 and 2023: causes found, no correction passed

Branch `game/flood-peaks-4` off main 7a238290. Causes, protocol, all numbers: `docs/research/flood-peaks.md`, sections 22 to 27; scripts and scores in `docs/research/flood-peaks-4/`. Protocol commit 5753fdde, before any fit.
**Negative result: no form met the criteria on the known gauges. Nothing was frozen, the unseen gauges stay closed, and nothing changes in the game.**

### Causes

Gauges above the 30-year flood, record / model, one statistic for both, 360 known gauges:

| Event | Count | Cause |
|---|---|---|
| 1975 | 15 / 25 | The peaks have the recorded size (1.06 times). The flood curve of the model is too flat; read on the curve of the record the count is 15 |
| 2009 | 21 / 19 | No excess with one statistic (the recount had 6 / 14 with two). Peaks 0.99 times the record, some at other gauges |
| 2023 | 16 / 34 | Real: peaks 1.4 times too high. Above 1,800 m the model lets 0.23 of the rain of an ordinary storm run off, the record 0.06, and melts its snow too late |

Not the cause: the rain of the days, the snow line of the storm, reservoirs. The rule of round 3 took the store of the upper zone from the high units (runoff share 0.13 before it, 0.23 since).

### Correction tried: own parameter version for high units (25 of 40 allowed forms; gauges left out by river system)

| No. | Criterion | Limit | Best form for the 14 criteria | Best form for the response | |
|---|---|---|---|---|---|
| K1 | fourteen criteria of round 3 | all | all hold | A1 missed (0.528, limit 0.530) | |
| K2 | gauges above 30 years in the three events, model over record | below 1.54 | 1.35 | 1.33 | met |
| K3 | great flood of 2005 in record and model | 48 gauges | 45 | 42 | **missed** |
| K4 | runoff share of storms of 30 to 80 mm above 1,800 m | 0.152 | 0.178 | 0.135 | **missed by the first** |
| H1 to H6 | 70 gauges never used | | not run | not run | unspent |

2023 falls from 33 to 27 and 24 gauges, and the share of May and June in the high floods rises from 0.07 to about 0.3 (record 0.31). But the flood of 2005 on the upper Inn is lost: it needs the same quick answer that makes the false floods of 2023.

### Limits

All gauges of K are known data. The power of H1 and H2 was computed beforehand (error 0.034 for a limit of 0.04). 15 allowed forms and a new fit of the precipitation factors were not tried. No reference and no scenario was played again, because no rule and no package changed.
