# 2026-12-28: Flood peaks: rain gauges and faster stores raise the hit rate from 0.43 to 0.53 on held-out gauges, one of nine criteria missed, off

Branch `game/flood-peaks-1` off main e4f93f00. Record, protocol, diagnosis, all 56 forms and the test: `docs/research/flood-peaks.md`.
Protocol commit d861cbab, freeze 93f537c3, then one test. **Negative result: eight of nine criteria hold, one fails by 0.0015; nothing
changes in the game.**

### Diagnosis (77 development gauges, 468 floods above HQ10)

| Floods | Hit rate | Peak, sim/obs | Missed: near / input / generation / routing |
|---|---|---|---|
| long rain (352) | 0.47 | 0.66 | 29 / 96 / 62 / 0 |
| short storm (51) | 0.25 | 0.56 | 3 / 12 / 21 / 2 |
| rain on snow, melt (65) | 0.34 | 0.77 | 8 / 31 / 4 / 0 |

The gridded rain is the first cause: a regression on it finds no more floods than the model (0.41), on the rain corrected by 873 gauges 0.51.
The second is damped runoff: 0.24 of the water of a flood runs off in the model, 0.34 in the record, because upper zones hardly open
their fast outlet and karst conduits take weeks. Channel routing explains 2 of 268 misses.

### Test (103 held-out gauges, 655 floods)

| Criterion | Limit | Main | New | Result |
|---|---|---|---|---|
| hit rate at HQ10, 3 days | >= 0.50 | 0.431 | 0.533 | holds |
| false alarm ratio | <= 0.50 | 0.546 | 0.441 | holds |
| mean annual maximum, median (quartiles) | 0.90-1.10 (0.75-1.25) | 0.92 (0.80, 1.08) | 1.03 (0.88, 1.16) | both hold |
| factor of the return period 2002 / 2005 / 2013 | <= 3 | 2.0 / 1.2 / 2.1 | 1.5 / 1.1 / 1.7 | holds |
| median KGE 1963-1992 / 1993-2023 | main - 0.01 | 0.8033 / 0.7733 | 0.7917 / 0.7717 | **fails** (-0.0115) / holds |
| median KGE of logarithms | main - 0.02 | 0.824 / 0.805 | 0.838 / 0.835 | holds |
| median error of Q95 | main + 0.02 | 0.151 / 0.164 | 0.150 / 0.163 | holds |
| better than main in hits and false alarms | | | both | holds |

2005 (0.35 of 20 floods) and 2021 (0.20 of 5) stay largely missed at the held-out gauges. The error of the failed criterion by resampling is 0.011, as
large as its limit; it was set too narrow, but it is not moved after the test. What would decide: section 8 of the note.
