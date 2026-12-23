# 2026-12-23: Economy prototype: backtest of the quarterly model, input-output core and shock test

Offline prototype of branch `game/economy-2`; nothing is wired into the game. Method, all tables and limits: `docs/research/economy-model.md`; data: `docs/research/economy-data.md`.
Scripts (git-ignored): `data/logs/economy/`.

**Input-output core.** Austrian table with 64 products (Eurostat `naio_10_cp1700`). Rows and columns balance to 0.08 million EUR (2018, 2022, 2023). Domestic output multipliers of 2018 differ from the published ones of
Statistik Austria by 0.48 % on average (50 products, largest 0.024 in G47).

**Backtest of the quarterly model.** Root mean square error of cumulated GDP growth, percentage points; coefficients estimated again at every origin on data up to the origin; revised data; pandemic quarters left out of the estimation.

| Origins | Quarters | Model | AR(1) | Past mean growth | Zero growth | Outcome inside the 80 % band |
|---|---|---|---|---|---|---|
| 2006-Q1 to 2017-Q4 (48) | 1 | 0.73 | 0.71 | 0.75 | 0.78 | 0.79 |
| | 4 | 2.61 | 2.18 | 2.22 | 2.38 | 0.83 |
| | 8 | 5.81 | 3.53 | 3.50 | 3.67 | 0.79 |
| 2010-Q1 to 2017-Q4 (32) | 1 | 0.42 | 0.43 | 0.43 | 0.59 | 0.91 |
| | 4 | 0.88 | 1.16 | 1.20 | 1.91 | 0.97 |
| | 8 | 1.74 | 2.03 | 2.03 | 3.42 | 1.00 |
| 2022-Q1 to 2024-Q3 (11) | 1 | 0.84 | 0.86 | 0.92 | 0.86 | 0.55 |
| | 4 | 1.96 | 2.29 | 2.34 | 1.26 | 0.64 |
| | 8 | 3.11 | 3.68 | 3.69 | 1.35 | 0.82 |

No difference from the AR(1) is significant (Diebold-Mariano). The model does not beat simple benchmarks: it is worse through 2008-09, and after 2022 zero growth is best. The simulated future is a fan of plausible paths, not a forecast.

**80 years, 200 seeds.** No explosion: GDP ends within 0.91 to 1.11 times the trend (5 to 95 %). Standard deviation of yearly growth 1.71 (record 1996-2019: 1.50; 1961-2024: 2.27); 4.0 years between peaks (record 6.0 and 4.1).
This holds with a correction of 4 % of the output gap per quarter, which is a design value.

**Shock.** A flood that closes 20 % of manufacturing in Upper Austria for a season costs 852 million EUR directly; with the effects along the supply chain the loss over a year is 0.96 times that in the standard variant and 1.33 to 1.45 times in the pessimistic ones.

**Regional check, negative.** Passing national demand through the table explains the growth differences of the states only in 2009 (correlation 0.79; all years 0.22).
