# 2026-11-23: combined objective for low flows

Same set-up as below (5 km, aquifer, karst, Penman-Monteith from 1950), calibrated on the
mean of KGE(Q) and KGE(log Q) instead of KGE(Q):

| Objective | Val. KGE | Val. NSE | Val. NSE(log) | Springs KGE |
|---|---|---|---|---|
| KGE | 0.836 | 0.72 | 0.52 | 0.65 / 0.71 |
| KGE + KGE(log) | 0.839 | 0.72 | 0.71 | 0.71 / 0.67 |

Low flows improve strongly without losing the flood fit. Use `--objective kge-logkge`.
