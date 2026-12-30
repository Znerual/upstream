# 2026-12-30: Late-spilling store of the high units: better almost everywhere, flood of 2005 on the Inn lost, not adopted

Branch `game/flood-peaks-5` off main 82d84f7d. Physical basis, protocol, all numbers and diagnosis: `docs/research/flood-peaks.md`, sections 28 to 34; scripts and scores in `docs/research/flood-peaks-5/`. Protocol commit 62f14d2b, before the code (1f3c4bba) and any fit.
**Negative result: no form met all criteria on the known gauges. Nothing was frozen, the 70 unseen gauges stay closed and unspent, and nothing changes in the game.**

### Form

The share of a unit above a height gets an upper zone that runs off by the share of filled ground, (store / capacity)^n, drains slowly and spills above its capacity (`land::LateGround`; three parameters and the height; melt factor of the donor Tumpen or as before). Off by default; without it the flow of all units is the same bit for bit.

### Criteria on the known gauges, left out by river system (27 of 40 allowed forms, best form: above 1,600 m, 100 mm, n 2, 20 days)

| No. | Criterion | Limit | Now | Best form | |
|---|---|---|---|---|---|
| K1 | fourteen criteria of round 3 | all | all | A3 0.743 (limit 0.75), the others hold | **missed** |
| K2 | gauges above 30 years in 1975, 2009, 2023, model over record; 2023 alone | 1.35; 24 | 1.54; 33 | 1.29; 22 | met |
| K3 | August 2005 in record and model above ten years | 48 gauges | 50 | 44 | **missed** |
| K3b | 2002, 2013, 2021 | 139, 87, 9 | 141, 89, 11 | 139, 90, 11 | met |
| K4 | runoff share above 1,800 m, storms of 30 to 80 mm (record 0.076) | 0.152 | 0.228 | 0.134 | met |
| K5 | storms of 80 mm and more (record 0.210); over the share at 30 to 50 mm (record 3.8) | 0.294; 2.5 | 0.348; 1.7 | 0.294; 2.70 | met |
| K6 | share of May and June in the high floods (record 0.31) | 0.19 to 0.43 | 0.07 | 0.29 | met |
| K7 | hit rate, false alarm ratio above 1,800 m | not worse | 0.387, 0.545 | 0.397, 0.532 | met |
| K8 | mean KGE above 1,800 m | 0.671 | 0.681 | 0.735 | met |
| H1 to H7, P | 70 unseen gauges; play time | | | not run | unspent |

### What was learned

- The recorded runoff grows with the square of the storm, as filled ground gives; there is no sharp step.
- August 2005 on the upper Inn had an ordinary runoff share (0.24 to 0.34) and a sharp peak. Its five gauges are nested and stood just above the line (10.8 to 11.8 years). The same gauges rise 1.5 to 2.5 times too much in 1985 and 2020 with rain of the same size, so a stronger answer of the store that mends 2005 makes those worse. The rain of those days is the next thing to examine.

### Limits

All gauges of K are known data. The precipitation factors were not fitted again, by protocol; 13 allowed forms were not run. The sources on storage were read as abstracts, except Müller et al. (2022), read in part. No reference and no scenario was played again, because no rule and no package changed.
